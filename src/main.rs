#![cfg_attr(windows, windows_subsystem = "windows")]

mod args;
mod console;
mod log;
mod win;

fn main() {
    let silent = std::env::args_os()
        .skip(1)
        .any(|arg| arg.to_str() == Some("--silent"));

    if console::setup(silent) {
        log::enable_console();
    }

    match run() {
        Ok(()) => std::process::exit(0),
        Err(error) => {
            log::error(&error);
            std::process::exit(1);
        }
    }
}

fn run() -> Result<(), String> {
    let options = args::parse()?;
    let game = args::resolve_game(&options.game)?;
    let launcher = args::resolve_launcher(&options.launcher)?;
    let pid = win::launch(&game, &launcher, &options.passthrough)?;
    log::success(&format!("launched \"{}\" pid={pid}", game.display()));
    Ok(())
}
