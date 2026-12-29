#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = omasync_lib::cli_main(&args) {
        std::process::exit(code);
    }
    omasync_lib::run()
}
