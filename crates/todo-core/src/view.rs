//! Auswahl und Sortierung für `/ls` (SPEC 6.2, 8).

use std::cmp::Ordering;

use anyhow::Result;
use chrono::{Days, NaiveDate};

use crate::app::State;
use crate::config::SortKey;
use crate::filter::Filter;
use crate::parser;
use crate::task::Task;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Entry {
    /// Zeilennummer in todo.txt; `None` für Einträge aus done.txt
    pub num: Option<usize>,
    pub task: Task,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// Größe der Grundmenge ohne Filterbegriffe (`m` in „n von m“)
    pub total: usize,
    /// erledigte Aufgaben, die noch in todo.txt stehen
    pub done_in_todo: usize,
}

pub fn listing(state: &State, filter: &Filter) -> Result<Listing> {
    let mut pool: Vec<Entry> = state.tasks().map(|(n, task)| Entry { num: Some(n), task }).collect();
    let done_in_todo = pool.iter().filter(|e| e.task.done).count();
    if filter.status.includes_done_file() {
        pool.extend(state.store.read_done()?.iter().map(|raw| Entry { num: None, task: parser::parse(raw) }));
    }
    let base: Vec<Entry> = pool.into_iter().filter(|e| filter.status.accepts(&e.task)).collect();
    let total = base.len();
    let mut entries: Vec<Entry> = base.into_iter().filter(|e| in_scope(state, filter, &e.task)).collect();
    sort(&mut entries, &state.config.default_sort);
    Ok(Listing { entries, total, done_in_todo })
}

/// Filterbegriffe plus aktives Projekt, das wie ein zusätzlicher +projekt-Filter wirkt,
/// außer bei `*` (SPEC 6.2 /use).
fn in_scope(state: &State, filter: &Filter, t: &Task) -> bool {
    let in_active = match state.active_project.as_ref().filter(|_| !filter.ignore_active) {
        Some(p) => {
            let p = p.to_lowercase();
            t.projects.iter().any(|x| x.to_lowercase() == p)
        }
        None => true,
    };
    in_active && filter.matches_terms(t)
}

/// Ergebnis von `/agenda` (SPEC 6.2).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Agenda {
    /// Fälligkeit vor heute
    pub overdue: Vec<Entry>,
    /// heute und die folgenden Tage, je Tag (auch leere Tage)
    pub days: Vec<(NaiveDate, Vec<Entry>)>,
    /// offene Aufgaben in todo.txt ohne Filter (`12 offen`)
    pub open_total: usize,
    /// erledigte Aufgaben, die noch in todo.txt stehen
    pub done_in_todo: usize,
}

impl Agenda {
    pub fn due_count(&self) -> usize {
        self.overdue.len() + self.days.iter().map(|(_, e)| e.len()).sum::<usize>()
    }

    /// Letzter Tag der Agenda
    pub fn until(&self) -> Option<NaiveDate> {
        self.days.last().map(|(d, _)| *d)
    }
}

/// Offene Aufgaben aus todo.txt mit Fälligkeit bis `today + days - 1`, nach Tagen gruppiert.
pub fn agenda(state: &State, filter: &Filter, days: u8) -> Agenda {
    let today = state.today();
    let mut open_total = 0;
    let mut done_in_todo = 0;
    let mut overdue = Vec::new();
    let mut by_day: Vec<(NaiveDate, Vec<Entry>)> = (0..u64::from(days.max(1)))
        .filter_map(|i| today.checked_add_days(Days::new(i)))
        .map(|d| (d, Vec::new()))
        .collect();
    for (n, task) in state.tasks() {
        if task.done {
            done_in_todo += 1;
            continue;
        }
        open_total += 1;
        let Some(due) = task.due else { continue };
        if !in_scope(state, filter, &task) {
            continue;
        }
        let entry = Entry { num: Some(n), task };
        if due < today {
            overdue.push(entry);
        } else if let Some((_, list)) = by_day.iter_mut().find(|(d, _)| *d == due) {
            list.push(entry);
        }
    }
    let keys = [SortKey::Priority, SortKey::Due, SortKey::Created];
    sort(&mut overdue, &keys);
    for (_, list) in &mut by_day {
        sort(list, &keys);
    }
    Agenda { overdue, days: by_day, open_total, done_in_todo }
}

/// Stabil: bei Gleichstand bleibt die Reihenfolge der Datei (todo.txt vor done.txt).
pub fn sort(entries: &mut [Entry], keys: &[SortKey]) {
    entries.sort_by(|a, b| {
        keys.iter()
            .map(|k| compare(&a.task, &b.task, *k))
            .find(|o| *o != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    });
}

fn compare(a: &Task, b: &Task, key: SortKey) -> Ordering {
    match key {
        SortKey::Priority => none_last(sort_priority(a), sort_priority(b)),
        SortKey::Due => none_last(a.due, b.due),
        SortKey::Created => none_last(a.created, b.created),
    }
}

/// Erledigte Aufgaben zählen beim Sortieren als „ohne Priorität“.
fn sort_priority(t: &Task) -> Option<char> {
    if t.done { None } else { t.priority }
}

fn none_last<T: Ord>(a: Option<T>, b: Option<T>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}
