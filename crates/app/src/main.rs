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
    // One picture is drawn by a copy of this program of its own, which can be stopped.
    #[cfg(target_os = "linux")]
    if std::env::args().nth(1).is_some_and(|a| a == crumpet_market::DRAW_SVG) {
        return crumpet_market::draw_svg_for_another();
    }
    // glibc raises, by itself, the size from which memory is given back to the system as
    // soon as it is freed, up to 32 MB: after the package lists and pictures of the first
    // page, a hundred megabytes nothing uses stayed with the store. Kept where it begins.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: plain calls, before there is any other thread.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 128 * 1024);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 256 * 1024);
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
