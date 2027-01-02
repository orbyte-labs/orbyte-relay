#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod agent;
mod attachments;
mod catalog;
mod cli;
mod computer;
mod controls;
mod host;
mod live;
mod model;
mod net;
mod project;
mod remote;
mod schedule;
mod storage;
mod terminal;
mod vault;
mod windows_app;
mod worktree;
fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--schedule-worker")
    {
        if host::background().is_err() {
            std::process::exit(1)
        }
        return;
    }
    host::launch()
}

#[cfg(test)]
mod scenarios;
