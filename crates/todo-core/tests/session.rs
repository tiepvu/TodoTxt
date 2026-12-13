//! Session-API für die Desktop-App: Rückfragen in zwei Schritten, Abfragen (SPEC 11).

use std::fs;

use chrono::NaiveDate;
use tempfile::TempDir;
use todo_core::app::State;
use todo_core::commands::{Change, Output, TagKind};
use todo_core::config::Config;
use todo_core::session::{Answers, Question, Reply, Session};
use todo_core::store::Store;

fn session(content: &str) -> (TempDir, Session) {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("todo.txt"), content).unwrap();
    let mut state = State::open(Store::new(dir.path().join("todo.txt")), Config::default()).unwrap();
    state.today_override = NaiveDate::from_ymd_opt(2026, 12, 12);
    (dir, Session::new(state))
}

fn read(dir: &TempDir) -> String {
    fs::read_to_string(dir.path().join("todo.txt")).unwrap()
}

#[test]
fn del_asks_first_and_changes_nothing() {
    let (dir, mut s) = session("a\nb\n");
    let reply = s.run("/del 2", &Answers::default()).unwrap();
    assert_eq!(
        reply,
        Reply::Ask(Question::Confirm { preview: vec![(2, "b".into())], question: "Löschen? [j/N]".into() })
    );
    assert_eq!(read(&dir), "a\nb\n");
    assert!(s.state.undo.is_empty());

    let yes = Answers { confirm: Some(true), ..Answers::default() };
    assert_eq!(s.run("/del 2", &yes).unwrap(), Reply::Done(Output::Changed(Change::Deleted(vec![2]))));
    assert_eq!(read(&dir), "a\n\n");
}

#[test]
fn edit_asks_with_full_line_then_saves_answer() {
    let (dir, mut s) = session("(B) 2026-12-01 Login due:2026-12-18\n");
    let reply = s.run("/edit 1", &Answers::default()).unwrap();
    assert_eq!(reply, Reply::Ask(Question::Edit { initial: "(B) 2026-12-01 Login due:2026-12-18".into() }));

    let answer = Answers { edit: Some(Some("(B) 2026-12-01 Login due:mo".into())), ..Answers::default() };
    let reply = s.run("/edit 1", &answer).unwrap();
    assert_eq!(
        reply,
        Reply::Done(Output::Changed(Change::Edited { num: 1, raw: "(B) 2026-12-01 Login due:2026-12-14".into() }))
    );
    assert_eq!(read(&dir), "(B) 2026-12-01 Login due:2026-12-14\n");

    let cancel = Answers { edit: Some(None), ..Answers::default() };
    assert_eq!(s.run("/edit 1", &cancel).unwrap(), Reply::Done(Output::Info("Abgebrochen".into())));
}

#[test]
fn external_change_between_question_and_answer_is_rejected() {
    let (dir, mut s) = session("a\nb\n");
    assert!(matches!(s.run("/del 2", &Answers::default()).unwrap(), Reply::Ask(_)));
    fs::write(dir.path().join("todo.txt"), "neu\na\nb\n").unwrap();
    let yes = Answers { confirm: Some(true), ..Answers::default() };
    let err = s.run("/del 2", &yes).unwrap_err().to_string();
    assert!(err.contains("extern geändert"), "{err}");
    assert_eq!(read(&dir), "neu\na\nb\n");
}

#[test]
fn archive_asks_with_question() {
    let (_dir, mut s) = session("x 2026-12-01 fertig\noffen\n\n");
    match s.run("/archive", &Answers::default()).unwrap() {
        Reply::Ask(Question::Confirm { question, .. }) => assert!(question.contains("1 erledigte Aufgabe archivieren")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn queries_for_the_views() {
    let (dir, mut s) = session(
        "(A) Release +todo due:2026-12-08\nLogin +digra @rechner due:2026-12-12\nSteuer +privat due:2026-12-18\nx 2026-12-01 fertig due:2026-12-18\nOhne +digra\n",
    );
    let agenda = s.agenda("").unwrap();
    assert_eq!((agenda.overdue.len(), agenda.due_count(), agenda.open_total), (1, 2, 4));
    assert_eq!(s.list("+digra").unwrap().entries.len(), 2);
    assert!(s.agenda("status:all").is_err());
    assert_eq!(s.tags(TagKind::Projects)[0], ("+digra".to_string(), 2));

    let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    assert_eq!(s.month(2026, 12), vec![(d("2026-12-08"), 1), (d("2026-12-12"), 1), (d("2026-12-18"), 1)]);

    let p = s.preview("x 2026-12-12 Text due:fr");
    assert!(p.task.done && p.error.is_none());
    assert_eq!(p.task.due, Some(d("2026-12-18")));
    assert!(s.preview("Text due:bald").error.unwrap().contains("Ungültige Fälligkeit"));

    let help = s.help();
    let pri = help.iter().find(|h| h.name == "pri").unwrap();
    assert_eq!(pri.examples, vec!["/pri 3 A", "/pri 3 -"]);
    assert!(!pri.text.contains("Beispiele"));
    assert!(help.iter().any(|h| h.name == "agenda"));

    assert!(!s.refresh().unwrap());
    fs::write(dir.path().join("todo.txt"), "nur noch eine\n").unwrap();
    assert!(s.refresh().unwrap());
    assert_eq!(s.list("").unwrap().total, 1);
}

#[test]
fn preview_for_capture_and_edit_behave_alike() {
    let (_dir, mut s) = session("a\n");
    // Erfassen: Datum, Priorität vorn, relative Fälligkeit, aktives Projekt
    let p = s.preview_add("(A) Steuer due:fr");
    assert_eq!(p.raw, "(A) 2026-12-12 Steuer due:2026-12-18");
    assert!(p.error.is_none() && !p.due_invalid && p.project_added.is_none());
    s.run("/use privat", &Answers::default()).unwrap();
    let p = s.preview_add("Steuer");
    assert_eq!((p.raw.as_str(), p.project_added.as_deref()), ("2026-12-12 Steuer +privat", Some("+privat")));
    assert_eq!(s.preview_add("Steuer +digra").project_added, None);

    // Unvollständige Fälligkeit: übrige Felder bleiben, Fehler erst beim Speichern
    let p = s.preview_add("(B) Text +x due:2026-12-1");
    assert!(p.due_invalid && p.error.is_some());
    // +x steht im Text, also wird das aktive Projekt nicht angehängt
    assert_eq!((p.task.priority, p.task.projects.len(), p.project_added), (Some('B'), 1, None));
    let p = s.preview("(B) 2026-12-01 Login due:");
    assert!(p.due_invalid && p.error.unwrap().contains("Ungültige Fälligkeit"));
    assert_eq!(p.task.priority, Some('B'));

    // Unterschiede laut Spec bleiben: x vorne beim Erfassen abgelehnt, beim Bearbeiten erlaubt
    assert!(s.preview_add("x Achse").error.is_some());
    assert!(s.preview("x 2026-12-12 Achse").task.done);
    assert!(s.preview("   ").error.unwrap().contains("Leerer Text"));
}
