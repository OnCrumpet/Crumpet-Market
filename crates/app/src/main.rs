// On Windows, don't open a console window next to the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    // The sign-in window is this same program on Windows and macOS, started another way.
    #[cfg(any(windows, target_os = "macos"))]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().is_some_and(|a| a == "--signin") {
            crumpet_fetch_signin::main_with(&args[1..]);
        }
    }
    if std::env::args().skip(1).any(|a| a == "--version" || a == "-V") {
        println!("crumpet-market {}", env!("CARGO_PKG_VERSION"));
        return std::process::ExitCode::SUCCESS;
    }
    // A file it reads cut short by a full disk ends it at once: it starts again instead.
    #[cfg(target_os = "linux")]
    crumpet_market::sigbus::guard();
    // After an update, the older copy that started this one closes, and stops reading what it prints.
    #[cfg(target_os = "linux")]
    crumpet_market::stderr::guard();
    let options = match crumpet_market::Options::from_args(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return std::process::ExitCode::from(2);
        }
    };
    match crumpet_market::run(options) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
