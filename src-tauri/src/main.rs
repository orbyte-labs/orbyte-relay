#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod agent;
mod attachments;
mod catalog;
mod cli;
mod controls;
mod host;
mod model;
mod project;
mod storage;
mod terminal;
mod vault;
fn main() {
    host::launch()
}

#[cfg(test)]
mod scenarios;
