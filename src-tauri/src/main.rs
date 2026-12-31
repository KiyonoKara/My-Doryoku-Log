// prevent console window from showing behind the app on windows release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    my_doryoku_log_lib::run()
}
