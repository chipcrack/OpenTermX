mod worker;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let session_id = match args.get(1).map(String::as_str) {
        Some("--ssh-worker") => args.get(2).map(String::as_str),
        other => other,
    };
    let Some(id) = session_id else {
        std::process::exit(2);
    };
    if let Err(error) = worker::run(id) {
        eprintln!("\r\nOpenTermX: {error}\r");
        std::process::exit(1);
    }
}
