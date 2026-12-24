// Datumshilfen; Daten als JJJJ-MM-TT ohne Zeitzone.
import type { ISODate } from "./api";

const WD = ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"];
export const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
const WD_LONG = ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"];

export function parse(d: ISODate): Date {
  const [y, m, day] = d.split("-").map(Number);
  return new Date(Date.UTC(y, m - 1, day));
}

export function iso(d: Date): ISODate {
  return d.toISOString().slice(0, 10);
}

export function addDays(d: ISODate, n: number): ISODate {
  const x = parse(d);
  x.setUTCDate(x.getUTCDate() + n);
  return iso(x);
}

export function addMonths(d: ISODate, n: number): ISODate {
  const x = parse(d);
  const day = x.getUTCDate();
  x.setUTCDate(1);
  x.setUTCMonth(x.getUTCMonth() + n);
  const last = new Date(Date.UTC(x.getUTCFullYear(), x.getUTCMonth() + 1, 0)).getUTCDate();
  x.setUTCDate(Math.min(day, last));
  return iso(x);
}

/** `Fr 18.12.` */
export function label(d: ISODate): string {
  const x = parse(d);
  return `${WD[x.getUTCDay()]} ${String(x.getUTCDate()).padStart(2, "0")}.${String(x.getUTCMonth() + 1).padStart(2, "0")}.`;
}

/** `18.12.2026` */
export function numeric(d: ISODate): string {
  return `${d.slice(8, 10)}.${d.slice(5, 7)}.${d.slice(0, 4)}`;
}

/** `Freitag, 18. Dezember` */
export function longLabel(d: ISODate, withYear = false): string {
  const x = parse(d);
  const s = `${WD_LONG[x.getUTCDay()]}, ${x.getUTCDate()}. ${MONTHS[x.getUTCMonth()]}`;
  return withYear ? `${s} ${x.getUTCFullYear()}` : s;
}

export function diffDays(a: ISODate, b: ISODate): number {
  return Math.round((parse(a).getTime() - parse(b).getTime()) / 86400000);
}

/** Fälligkeit relativ zu heute: „heute“, „Mo 14.12.“, „08.12. · überfällig“. */
export function dueText(due: ISODate, today: ISODate): string {
  const n = diffDays(due, today);
  if (n === 0) return "heute";
  if (n < 0) return `${label(due).slice(3)} · überfällig`;
  return label(due);
}

/** Wochen eines Monats ab Montag, je 7 Tage (auch aus Nachbarmonaten). */
export function monthGrid(year: number, month: number): ISODate[] {
  const first = new Date(Date.UTC(year, month - 1, 1));
  const offset = (first.getUTCDay() + 6) % 7;
  const start = iso(new Date(Date.UTC(year, month - 1, 1 - offset)));
  const last = new Date(Date.UTC(year, month, 0)).getUTCDate();
  const cells = Math.ceil((offset + last) / 7) * 7;
  return Array.from({ length: cells }, (_, i) => addDays(start, i));
}
