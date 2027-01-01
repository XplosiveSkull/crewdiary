// No console window on Windows — double-click app, zero terminal.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    crewdiary_app_lib::run()
}
