// Keeps a release build from opening a console window on Windows; harmless here.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    eax_restore_gui::run();
}
