#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod agent;
mod cli;
mod host;
mod model;
mod project;
mod storage;
mod terminal;
fn main() {
    host::launch()
}

#[cfg(test)]
mod scenarios;
