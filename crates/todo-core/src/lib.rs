//! Kern von todo (SPEC 11): todo.txt verlustfrei lesen und schreiben, Filter,
//! Fälligkeit, Agenda, Undo und alle Befehle. Ohne Terminal – genutzt von der
//! REPL (`todo`) und der Desktop-App.

pub mod app;
pub mod commands;
pub mod config;
pub mod due;
pub mod filter;
pub mod parser;
pub mod session;
pub mod store;
pub mod task;
pub mod undo;
pub mod view;
