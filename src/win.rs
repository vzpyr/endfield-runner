use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, InitializeProcThreadAttributeList,
    PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, PROCESS_INFORMATION, ResumeThread, STARTUPINFOEXW,
    STARTUPINFOW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

struct Process {
    process: OwnedHandle,
    thread: OwnedHandle,
    pid: u32,
}

enum WaitResult {
    WindowFound,
    Exited(u32),
    Timeout,
}

struct WindowSearch {
    pid: u32,
    found: bool,
}

pub fn launch(game: &Path, launcher: &Path, passthrough: &[OsString]) -> Result<u32, String> {
    let game_dir = game.parent().unwrap_or_else(|| Path::new("."));
    let launcher_process = create_process(
        launcher,
        &[],
        None,
        launcher.parent().unwrap_or_else(|| Path::new(".")),
    )?;
    drop(launcher_process.thread);

    let game_process = match create_process(
        game,
        passthrough,
        Some(launcher_process.process.0),
        game_dir,
    ) {
        Ok(process) => process,
        Err(error) => {
            terminate(launcher_process.process.0);
            return Err(error);
        }
    };

    if let Err(error) = resume(game_process.thread.0) {
        terminate(game_process.process.0);
        terminate(launcher_process.process.0);
        return Err(error);
    }
    drop(game_process.thread);

    let outcome = wait_for_window(
        game_process.process.0,
        game_process.pid,
        Duration::from_secs(60),
    );

    if let WaitResult::WindowFound = &outcome {
        std::thread::sleep(Duration::from_secs(3));
    }

    terminate(launcher_process.process.0);

    match outcome {
        WaitResult::WindowFound => Ok(game_process.pid),
        WaitResult::Exited(code) => Err(format!(
            "game process exited before creating a window: exit code {code}"
        )),
        WaitResult::Timeout => Err("game window did not appear within 60 seconds".to_string()),
    }
}

fn create_process(
    executable: &Path,
    arguments: &[OsString],
    parent: Option<HANDLE>,
    work_dir: &Path,
) -> Result<Process, String> {
    let executable_wide = wide_null(executable.as_os_str());
    let mut command = build_command_line(executable, arguments);
    let work_dir_wide = wide_null(work_dir.as_os_str());
    let mut process_info = PROCESS_INFORMATION::default();

    let success = unsafe {
        if let Some(parent_handle) = parent {
            let mut size = 0usize;
            InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut size);

            if size == 0 {
                return Err(format!(
                    "failed to size process attribute list: {}",
                    std::io::Error::last_os_error()
                ));
            }

            let mut storage = vec![0usize; size.div_ceil(std::mem::size_of::<usize>())];
            let attributes = storage.as_mut_ptr() as *mut c_void;

            if InitializeProcThreadAttributeList(attributes, 1, 0, &mut size) == 0 {
                return Err(format!(
                    "failed to initialize process attribute list: {}",
                    std::io::Error::last_os_error()
                ));
            }

            let parent_value = parent_handle;
            let updated = UpdateProcThreadAttribute(
                attributes,
                0,
                PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                &parent_value as *const HANDLE as *const c_void,
                std::mem::size_of::<HANDLE>(),
                ptr::null_mut(),
                ptr::null(),
            );

            if updated == 0 {
                let error = std::io::Error::last_os_error();
                DeleteProcThreadAttributeList(attributes);
                return Err(format!("failed to set parent process: {error}"));
            }

            let mut startup: STARTUPINFOEXW = std::mem::zeroed();
            startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
            startup.lpAttributeList = attributes;

            let result = CreateProcessW(
                executable_wide.as_ptr(),
                command.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                CREATE_SUSPENDED | CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT,
                ptr::null(),
                work_dir_wide.as_ptr(),
                &startup as *const STARTUPINFOEXW as *const STARTUPINFOW,
                &mut process_info,
            );

            DeleteProcThreadAttributeList(attributes);
            result
        } else {
            let mut startup: STARTUPINFOW = std::mem::zeroed();
            startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;

            CreateProcessW(
                executable_wide.as_ptr(),
                command.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                CREATE_SUSPENDED | CREATE_NO_WINDOW,
                ptr::null(),
                work_dir_wide.as_ptr(),
                &startup,
                &mut process_info,
            )
        }
    };

    if success == 0 {
        return Err(format!(
            "failed to start \"{}\": {}",
            executable.display(),
            std::io::Error::last_os_error()
        ));
    }

    Ok(Process {
        process: OwnedHandle(process_info.hProcess),
        thread: OwnedHandle(process_info.hThread),
        pid: process_info.dwProcessId,
    })
}

fn build_command_line(executable: &Path, arguments: &[OsString]) -> Vec<u16> {
    let mut command = Vec::new();
    append_argument(executable.as_os_str(), &mut command);

    for argument in arguments {
        command.push(b' ' as u16);
        append_argument(argument, &mut command);
    }

    command.push(0);
    command
}

fn append_argument(argument: &OsStr, output: &mut Vec<u16>) {
    let units: Vec<u16> = argument.encode_wide().collect();

    if units.is_empty() {
        output.extend_from_slice(&[b'"' as u16, b'"' as u16]);
        return;
    }

    let needs_quotes = units
        .iter()
        .any(|&unit| unit == b' ' as u16 || unit == b'\t' as u16 || unit == b'"' as u16);

    if !needs_quotes {
        output.extend_from_slice(&units);
        return;
    }

    output.push(b'"' as u16);
    let mut backslashes = 0usize;

    for &unit in &units {
        if unit == b'\\' as u16 {
            backslashes += 1;
        } else if unit == b'"' as u16 {
            for _ in 0..(backslashes * 2 + 1) {
                output.push(b'\\' as u16);
            }
            output.push(b'"' as u16);
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                output.push(b'\\' as u16);
            }
            output.push(unit);
            backslashes = 0;
        }
    }

    for _ in 0..(backslashes * 2) {
        output.push(b'\\' as u16);
    }
    output.push(b'"' as u16);
}

fn resume(thread: HANDLE) -> Result<(), String> {
    loop {
        let previous = unsafe { ResumeThread(thread) };

        if previous == u32::MAX {
            return Err(format!(
                "failed to resume game process: {}",
                std::io::Error::last_os_error()
            ));
        }

        if previous <= 1 {
            return Ok(());
        }
    }
}

fn terminate(process: HANDLE) {
    unsafe {
        TerminateProcess(process, 1);
        WaitForSingleObject(process, 5000);
    }
}

fn wait_for_window(process: HANDLE, pid: u32, timeout: Duration) -> WaitResult {
    let start = Instant::now();

    loop {
        let wait = unsafe { WaitForSingleObject(process, 0) };

        if wait == WAIT_OBJECT_0 {
            let mut exit_code = 0u32;
            unsafe {
                GetExitCodeProcess(process, &mut exit_code);
            }
            return WaitResult::Exited(exit_code);
        }

        if find_visible_window(pid) {
            return WaitResult::WindowFound;
        }

        if start.elapsed() >= timeout {
            return WaitResult::Timeout;
        }

        std::thread::sleep(Duration::from_millis(250));
    }
}

fn find_visible_window(pid: u32) -> bool {
    let mut search = WindowSearch { pid, found: false };

    unsafe {
        EnumWindows(
            Some(enum_window_callback),
            &mut search as *mut WindowSearch as isize,
        );
    }

    search.found
}

unsafe extern "system" fn enum_window_callback(window: HWND, parameter: isize) -> i32 {
    let search = unsafe { &mut *(parameter as *mut WindowSearch) };
    let mut window_pid = 0u32;

    unsafe {
        GetWindowThreadProcessId(window, &mut window_pid);
    }

    if window_pid == search.pid
        && unsafe { IsWindowVisible(window) } != 0
        && unsafe { IsIconic(window) } == 0
    {
        search.found = true;
        return 0;
    }

    1
}

fn wide_null(value: &OsStr) -> Vec<u16> {
    let mut wide: Vec<u16> = value.encode_wide().collect();
    wide.push(0);
    wide
}
