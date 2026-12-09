#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;
mod worker;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--ssh-worker") {
        if let Some(id) = args.get(2) {
            if let Err(error) = worker::run(id) { eprintln!("\r\nOpenTermX: {error}\r"); std::process::exit(1); }
            return;
        }
        std::process::exit(2);
    }
    if let Err(error) = ui::run() { eprintln!("OpenTermX: {error}"); std::process::exit(1); }
}
