use std::env;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetSystemTime;

static CONSOLE: AtomicBool = AtomicBool::new(false);

pub fn enable_console() {
    CONSOLE.store(true, Ordering::Relaxed);
}

pub fn success(message: &str) {
    let line = format!("[{}] [INFO] {}", timestamp(), message);

    if CONSOLE.load(Ordering::Relaxed) {
        println!("{line}");
    }

    write(&line);
}

pub fn error(message: &str) {
    let line = format!("[{}] [ERROR] {}", timestamp(), message);

    if CONSOLE.load(Ordering::Relaxed) {
        eprintln!("{line}");
    }

    write(&line);
}

fn write(line: &str) {
    let Some(path) = log_path() else {
        return;
    };

    if let Ok(mut file) = File::create(path) {
        let _ = writeln!(file, "{line}");
    }
}

fn log_path() -> Option<PathBuf> {
    let directory = PathBuf::from(env::var_os("LOCALAPPDATA")?).join("endfield-runner");
    std::fs::create_dir_all(&directory).ok()?;
    Some(directory.join("endfield-runner.log"))
}

fn timestamp() -> String {
    unsafe {
        let mut time = SYSTEMTIME::default();
        GetSystemTime(&mut time);
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
        )
    }
}
