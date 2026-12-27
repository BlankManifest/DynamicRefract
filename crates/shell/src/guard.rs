//! A second, tiny process that waits for the first one to end. However that happens, the
//! Windows taskbar comes back.
use crate::win;
use smooth_platform::{taskbar, tray, util};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// What a program that has panicked ends with.
pub const PANIC: u32 = 101;

fn spawn(how: &str, pid: u32) {
    if let Ok(exe) = std::env::current_exe() {
        // Its own process group, so closing a console does not take it along.
        let _ = Command::new(exe).args([how, &pid.to_string()]).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
pub fn start() {
    spawn("--guard", std::process::id());
}
/// The guard is started by a process that ends at once. That way it belongs to nobody, and
/// "End process tree" in Task Manager does not reach it.
pub fn detach(pid: u32) {
    spawn("--watch", pid);
}

/// The guard itself.
pub fn watch(pid: u32) {
    let code = unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return taskbar::restore();
        };
        // Holds almost nothing in memory while it waits.
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let started = util::now();
        WaitForSingleObject(p, INFINITE);
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        (code, util::now() - started)
    };
    // The next copy may be there already. It looks after the taskbar itself.
    if !running() {
        tray::return_tasks();
        taskbar::restore();
    }
    let second = Duration::from_secs(1);
    std::thread::sleep(second * 2);
    taskbar::settle();
    // Come back after a crash, but not in circles, and not when somebody ended it on purpose.
    let (code, lived) = code;
    if (code == PANIC || code >= 0xC000_0000) && lived > 60 {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
        return;
    }
    // Explorer itself may be down, or just starting. Wait until there is a taskbar to give back,
    // unless another copy has taken over.
    for _ in 0..600 {
        if !taskbar::hidden() || running() {
            break;
        }
        std::thread::sleep(second);
        taskbar::restore();
        if !taskbar::hidden() {
            std::thread::sleep(second * 2);
            taskbar::settle();
        }
    }
}

/// Each data folder has its own instance. The original names them the same way.
fn name(dir: &Path) -> HSTRING {
    let id = dir.to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    HSTRING::from(format!("Local\\SmoothShell-{id:016x}"))
}
/// Is the bar running?
pub fn here() -> bool {
    runs(&util::data_dir())
}
fn runs(dir: &Path) -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name(dir)).map(|m| CloseHandle(m)).is_ok() }
}
/// Is there anybody to look after the taskbar?
fn running() -> bool {
    runs(&util::data_dir()) || util::origin_dir().is_some_and(|d| runs(&d))
}
/// Take the place of the original, if it is running.
pub fn replace_origin() {
    let Some(dir) = util::origin_dir().filter(|d| runs(d)) else { return };
    // Its guard gives the taskbar back unless another copy is there. So for a while it looks as if there was one.
    let held = unsafe { CreateMutexW(None, false, &name(&dir)) }.map(|m| m.0 as isize);
    let since = std::time::Instant::now();
    while since.elapsed() < Duration::from_secs(5) {
        if let Some(pid) = win::quit_origin() {
            if !ended(pid, Duration::from_secs(8)) {
                smooth_platform::wins::end(pid);
                ended(pid, Duration::from_secs(2));
            }
            break;
        }
        // It may just be starting.
        std::thread::sleep(Duration::from_millis(100));
    }
    if taskbar::hidden_by(&dir) {
        taskbar::pass_on(&dir, &util::data_dir());
    }
    if let Ok(m) = held {
        util::thread("original", move || {
            std::thread::sleep(Duration::from_secs(10));
            let _ = unsafe { CloseHandle(HANDLE(m as _)) };
        });
    }
}
/// `true` when this is the only instance using this data folder.
pub fn alone() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, &name(&util::data_dir())) else { return false };
        // Kept open until the process ends, but not if it belongs to somebody else: it would outlive them.
        let ours = GetLastError() != ERROR_ALREADY_EXISTS;
        if !ours {
            let _ = CloseHandle(m);
        }
        ours
    }
}
/// Wait for a process to end, but not for longer than that.
pub fn ended(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let gone = WaitForSingleObject(p, time.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        gone
    }
}
