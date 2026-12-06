use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_EXECUTE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};

pub struct Options {
    pub game: PathBuf,
    pub launcher: PathBuf,
    pub passthrough: Vec<OsString>,
}

pub fn parse() -> Result<Options, String> {
    let mut game = None;
    let mut launcher = None;
    let mut passthrough = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--game") => game = Some(next_path(&mut args, "--game")?),
            Some("--launcher") => launcher = Some(next_path(&mut args, "--launcher")?),
            Some("--silent") => {}
            _ => passthrough.push(arg),
        }
    }

    let game = game.ok_or_else(|| "missing required argument: --game <path>".to_string())?;
    let launcher =
        launcher.ok_or_else(|| "missing required argument: --launcher <path>".to_string())?;

    Ok(Options {
        game,
        launcher,
        passthrough,
    })
}

fn next_path<I>(args: &mut I, name: &str) -> Result<PathBuf, String>
where
    I: Iterator<Item = OsString>,
{
    let value = args
        .next()
        .ok_or_else(|| format!("missing value for {name}"))?;

    if let Some(text) = value.to_str()
        && (text == "--game" || text == "--launcher" || text == "--silent")
    {
        return Err(format!("missing value for {name}"));
    }

    Ok(PathBuf::from(value))
}

pub fn resolve_game(path: &Path) -> Result<PathBuf, String> {
    let directory = validate_directory(path, "game")?;
    let executable = directory.join("Endfield.exe");
    validate_executable(&executable, "Endfield.exe")?;
    Ok(executable)
}

pub fn resolve_launcher(path: &Path) -> Result<PathBuf, String> {
    let directory = validate_directory(path, "launcher")?;
    let launcher = directory.join("Launcher.exe");

    if !launcher.is_file() {
        return Err(format!(
            "launcher path does not contain Launcher.exe: \"{}\"",
            directory.display()
        ));
    }

    let version = latest_version(&directory)?;
    let executable = version.join("Games.exe");
    validate_executable(&executable, "Games.exe")?;
    Ok(executable)
}

fn validate_directory(path: &Path, label: &str) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err(format!("{label} path is empty"));
    }

    let absolute =
        std::path::absolute(path).map_err(|error| format!("invalid {label} path: {error}"))?;
    let metadata = std::fs::metadata(&absolute)
        .map_err(|error| format!("{label} path not accessible: {error}"))?;

    if !metadata.is_dir() {
        return Err(format!(
            "{label} path is not a directory: \"{}\"",
            absolute.display()
        ));
    }

    Ok(absolute)
}

fn latest_version(launcher: &Path) -> Result<PathBuf, String> {
    let mut latest: Option<(Vec<u32>, PathBuf)> = None;
    let entries = std::fs::read_dir(launcher)
        .map_err(|error| format!("launcher path not readable: {error}"))?;

    for entry in entries {
        let entry = entry.map_err(|error| format!("launcher path not readable: {error}"))?;
        let path = entry.path();

        if !path.is_dir() || !path.join("Games.exe").is_file() {
            continue;
        }

        let file_name = entry.file_name();
        let name = match file_name.to_str() {
            Some(name) => name,
            None => continue,
        };

        let version = match parse_version(name) {
            Some(version) => version,
            None => continue,
        };

        if latest
            .as_ref()
            .is_none_or(|(current, _)| version.as_slice() > current.as_slice())
        {
            latest = Some((version, path));
        }
    }

    latest.map(|(_, path)| path).ok_or_else(|| {
        format!(
            "launcher path does not contain a versioned Games.exe folder: \"{}\"",
            launcher.display()
        )
    })
}

fn parse_version(name: &str) -> Option<Vec<u32>> {
    let mut version = Vec::new();

    for part in name.split('.') {
        version.push(part.parse::<u32>().ok()?);
    }

    if version.is_empty() {
        None
    } else {
        Some(version)
    }
}

fn validate_executable(path: &Path, label: &str) -> Result<(), String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("{label} not accessible: {error}"))?;

    if !metadata.is_file() {
        return Err(format!("{label} is not a file: \"{}\"", path.display()));
    }

    let mut file = File::open(path).map_err(|error| format!("{label} not readable: {error}"))?;
    let mut magic = [0u8; 2];
    file.read_exact(&mut magic)
        .map_err(|error| format!("{label} is not a valid executable: {error}"))?;

    if &magic != b"MZ" {
        return Err(format!(
            "{label} is not a valid Windows executable: \"{}\"",
            path.display()
        ));
    }

    check_execute_access(path).map_err(|error| format!("{label} not executable: {error}"))?;

    Ok(())
}

fn check_execute_access(path: &Path) -> std::io::Result<()> {
    let name = wide_null(path.as_os_str());
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_EXECUTE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        )
    };

    if handle == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::last_os_error());
    }

    unsafe {
        CloseHandle(handle);
    }

    Ok(())
}

fn wide_null(value: &OsStr) -> Vec<u16> {
    let mut wide: Vec<u16> = value.encode_wide().collect();
    wide.push(0);
    wide
}
