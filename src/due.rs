//! Relative Fälligkeit bei der Eingabe (SPEC 6.3) und gemeinsame Datumsrechnung.

use anyhow::{Result, bail};
use chrono::{Datelike, Days, Months, NaiveDate, Weekday};

use crate::parser::{format_date, parse_date};

pub const ERR_ALLOWED: &str = "erlaubt: JJJJ-MM-TT, heute, morgen, übermorgen, mo–so, 3d, 2w, 1m, 1–31";

/// `N` + Einheit (`d`, `w`, `m`) ab `today`, in die Zukunft oder Vergangenheit.
/// Monate kalendarisch; fehlt der Tag im Zielmonat, gilt der letzte (SPEC 7).
pub fn offset(value: &str, today: NaiveDate, future: bool) -> Option<NaiveDate> {
    let unit = value.chars().last()?;
    let n: u32 = value[..value.len() - unit.len_utf8()].parse().ok()?;
    match unit {
        'd' | 'w' => {
            let days = Days::new(u64::from(n) * if unit == 'w' { 7 } else { 1 });
            if future { today.checked_add_days(days) } else { today.checked_sub_days(days) }
        }
        'm' => {
            let months = Months::new(n);
            if future { today.checked_add_months(months) } else { today.checked_sub_months(months) }
        }
        _ => None,
    }
}

fn weekday(s: &str) -> Option<Weekday> {
    Some(match s {
        "mo" | "montag" => Weekday::Mon,
        "di" | "dienstag" => Weekday::Tue,
        "mi" | "mittwoch" => Weekday::Wed,
        "do" | "donnerstag" => Weekday::Thu,
        "fr" | "freitag" => Weekday::Fri,
        "sa" | "samstag" => Weekday::Sat,
        "so" | "sonntag" => Weekday::Sun,
        _ => return None,
    })
}

/// Nächster Tag mit Nummer `n` nach heute; Monate ohne diesen Tag werden übersprungen.
fn next_day_of_month(n: u32, today: NaiveDate) -> Option<NaiveDate> {
    if !(1..=31).contains(&n) {
        return None;
    }
    let (mut year, mut month) = (today.year(), today.month());
    for _ in 0..13 {
        if let Some(d) = NaiveDate::from_ymd_opt(year, month, n)
            && d > today
        {
            return Some(d);
        }
        (year, month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    }
    None
}

/// Wert eines `due:` – absolut oder relativ – als Datum; `None`, wenn ungültig.
pub fn resolve(value: &str, today: NaiveDate) -> Option<NaiveDate> {
    if let Some(d) = parse_date(value) {
        return Some(d);
    }
    let v = value.to_lowercase();
    match v.as_str() {
        "heute" | "today" => return Some(today),
        "morgen" => return today.checked_add_days(Days::new(1)),
        "übermorgen" | "uebermorgen" => return today.checked_add_days(Days::new(2)),
        _ => {}
    }
    if let Some(wd) = weekday(&v) {
        let ahead = (7 + wd.num_days_from_monday() - today.weekday().num_days_from_monday()) % 7;
        let ahead = if ahead == 0 { 7 } else { ahead };
        return today.checked_add_days(Days::new(u64::from(ahead)));
    }
    if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) {
        return v.parse().ok().and_then(|n| next_day_of_month(n, today));
    }
    offset(&v, today, true)
}

/// Ist der Wert relativ (also nicht schon ein Datum) und gültig? Für Hinweise beim Tippen.
pub fn resolve_relative(value: &str, today: NaiveDate) -> Option<NaiveDate> {
    if parse_date(value).is_some() {
        return None;
    }
    resolve(value, today)
}

/// Ersetzt jedes relative `due:` einer Zeile durch das absolute Datum.
/// Alles außerhalb dieser Tokens bleibt byte-genau erhalten.
pub fn normalize_line(raw: &str, today: NaiveDate) -> Result<String> {
    let mut out = String::with_capacity(raw.len());
    let mut last = 0;
    let mut pos = 0;
    for tok in raw.split_whitespace() {
        let start = pos + raw[pos..].find(tok).expect("Token stammt aus der Zeile");
        pos = start + tok.len();
        let Some(value) = tok.strip_prefix("due:") else { continue };
        if parse_date(value).is_some() {
            continue;
        }
        let Some(date) = resolve(value, today) else {
            bail!("Ungültige Fälligkeit „{tok}“ – {ERR_ALLOWED}");
        };
        out.push_str(&raw[last..start]);
        out.push_str("due:");
        out.push_str(&format_date(date));
        last = pos;
    }
    out.push_str(&raw[last..]);
    Ok(out)
}

/// Kurzer deutscher Wochentag, z. B. `Fr`.
pub fn weekday_short(d: NaiveDate) -> &'static str {
    match d.weekday() {
        Weekday::Mon => "Mo",
        Weekday::Tue => "Di",
        Weekday::Wed => "Mi",
        Weekday::Thu => "Do",
        Weekday::Fri => "Fr",
        Weekday::Sat => "Sa",
        Weekday::Sun => "So",
    }
}

/// `Fr 18.12.`
pub fn day_label(d: NaiveDate) -> String {
    format!("{} {:02}.{:02}.", weekday_short(d), d.day(), d.month())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        parse_date(s).unwrap()
    }

    // Samstag
    fn today() -> NaiveDate {
        d("2026-12-12")
    }

    #[test]
    fn words_and_offsets() {
        let t = today();
        let cases = [
            ("heute", "2026-12-12"),
            ("TODAY", "2026-12-12"),
            ("morgen", "2026-12-13"),
            ("Übermorgen", "2026-12-14"),
            ("uebermorgen", "2026-12-14"),
            ("3d", "2026-12-15"),
            ("2w", "2026-12-26"),
            ("1m", "2027-01-12"),
            ("2026-12-24", "2026-12-24"),
        ];
        for (input, want) in cases {
            assert_eq!(resolve(input, t), Some(d(want)), "{input}");
        }
    }

    #[test]
    fn weekdays_are_after_today() {
        let t = today();
        assert_eq!(resolve("fr", t), Some(d("2026-12-18")));
        assert_eq!(resolve("mo", t), Some(d("2026-12-14")));
        assert_eq!(resolve("Sonntag", t), Some(d("2026-12-13")));
        // heute ist Samstag → nächster Samstag
        assert_eq!(resolve("sa", t), Some(d("2026-12-19")));
    }

    #[test]
    fn day_of_month() {
        let t = today();
        assert_eq!(resolve("24", t), Some(d("2026-12-24")));
        assert_eq!(resolve("12", t), Some(d("2027-01-12")));
        assert_eq!(resolve("5", t), Some(d("2027-01-05")));
        // 31. nach dem 31.01. → März (Februar hat keinen 31.)
        assert_eq!(resolve("31", d("2027-01-31")), Some(d("2027-03-31")));
        assert_eq!(resolve("30", d("2028-01-30")), Some(d("2028-03-30")));
        assert_eq!(resolve("29", d("2028-01-31")), Some(d("2028-02-29")));
        assert_eq!(resolve("0", t), None);
        assert_eq!(resolve("32", t), None);
    }

    #[test]
    fn month_end_and_year_change() {
        assert_eq!(resolve("1m", d("2027-01-31")), Some(d("2027-02-28")));
        assert_eq!(resolve("morgen", d("2026-12-31")), Some(d("2027-01-01")));
        assert_eq!(resolve("fr", d("2026-12-31")), Some(d("2027-01-01")));
    }

    #[test]
    fn invalid_values() {
        for v in ["bald", "", "3x", "mon", "2026-13-01"] {
            assert_eq!(resolve(v, today()), None, "{v}");
        }
    }

    #[test]
    fn normalize_keeps_rest_byte_exact() {
        let t = today();
        assert_eq!(
            normalize_line("(A) 2026-12-12 Steuer  abgeben +privat due:fr x:y", t).unwrap(),
            "(A) 2026-12-12 Steuer  abgeben +privat due:2026-12-18 x:y"
        );
        assert_eq!(normalize_line("A due:morgen B\tdue:3d", t).unwrap(), "A due:2026-12-13 B\tdue:2026-12-15");
        assert_eq!(normalize_line("schon due:2026-01-01 fertig", t).unwrap(), "schon due:2026-01-01 fertig");
        assert_eq!(normalize_line("ohne Fälligkeit overdue:fr", t).unwrap(), "ohne Fälligkeit overdue:fr");
    }

    #[test]
    fn normalize_rejects_invalid() {
        let err = normalize_line("Text due:bald", today()).unwrap_err().to_string();
        assert_eq!(err, format!("Ungültige Fälligkeit „due:bald“ – {ERR_ALLOWED}"));
        assert!(normalize_line("Text due:", today()).is_err());
    }

    #[test]
    fn labels() {
        assert_eq!(day_label(d("2026-12-18")), "Fr 18.12.");
        assert_eq!(resolve_relative("fr", today()), Some(d("2026-12-18")));
        assert_eq!(resolve_relative("2026-12-18", today()), None);
    }
}
