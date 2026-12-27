//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::store::write_atomic;
use smooth_core::{APP, ORIGIN};
use smooth_platform::{apps, taskbar, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\DynamicRefract";

const FILE: &str = "DynamicRefract.exe";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
pub fn set_autostart(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        // Only one of the two can be there when Windows starts.
        util::reg_delete(HKEY_CURRENT_USER, RUN, ORIGIN);
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe().display()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

/// The first start: everything is as it was in the original, which keeps what it has.
pub fn move_in() {
    let to = util::data_dir();
    let Some(from) = util::origin_dir().filter(|d| d.join(SETTINGS).is_file() && !to.join(SETTINGS).exists()) else { return };
    // The settings come last: once they are there, all of it is.
    if copy_all(&from, &to).and_then(|_| std::fs::copy(from.join(SETTINGS), to.join(SETTINGS))).is_err() {
        return;
    }
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, ORIGIN).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    if !off && util::reg_text(HKEY_CURRENT_USER, RUN, ORIGIN).is_some() {
        let _ = set_autostart(true);
    }
}
const SETTINGS: &str = "config.toml";
fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let name = e.file_name();
        if e.file_type()?.is_dir() {
            copy_all(&e.path(), &to.join(&name))?;
        } else if ![SETTINGS, "taskbar.txt", "update.json", "crash.txt"].iter().any(|n| name == *n) {
            // What it is just writing may be gone again.
            let _ = std::fs::copy(e.path(), to.join(&name));
        }
    }
    Ok(())
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\DynamicRefract")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\DynamicRefract.lnk")
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("DynamicRefract is still running")))
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join(FILE));
    if from != to {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{path}\""))?;
        }
        Command::new(&to).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join(FILE);
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove DynamicRefract from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join(FILE);
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    if claude_undo().is_ok() {
        // Both were only there to give the status line back.
        for f in [earlier_line(), before_us(&claude_settings())] {
            let _ = std::fs::remove_file(f);
        }
    }
    set_autostart(false)?;
    let _ = std::fs::remove_file(shortcut());
    crate::update::clean_beside(&to);
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("SMOOTH_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        smooth_core::store::forget(&util::data_dir());
    }
    ask(tr("DynamicRefract has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), &HSTRING::from(APP), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// How the settings of Claude Code were before Smooth first changed them.
fn before_us(settings: &Path) -> PathBuf {
    settings.with_extension("json.before-smooth")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Connected, and to a copy of Smooth that is still there: whoever moves or deletes it can connect again.
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|l| l.contains(FLAG) && copy(l, FLAG).is_none_or(|p| p.is_file())))
}
/// Which copy of Smooth a status line runs. `None` if that is not plain to see: whoever has put a command of their own around it knows better.
fn copy<'a>(line: &'a str, flag: &str) -> Option<&'a Path> {
    let before = line.split_once(flag)?.0.trim();
    let p = before.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(before);
    (Path::new(p).is_absolute() && !p.contains('"') && p.matches(':').count() == 1).then_some(Path::new(p))
}
/// Put the settings aside as they were, once.
fn keep(p: &Path) -> Result<(), String> {
    let copy = before_us(p);
    if p.exists() && !copy.exists() {
        std::fs::copy(p, &copy).map_err(|e| e.to_string())?;
    }
    Ok(())
}
/// How Claude Code starts this copy. It runs in whatever shell that uses: forward slashes work in all of them.
fn line(flag: &str) -> String {
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    format!("{path} {flag}")
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    keep(&p)?;
    let mut it = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    it.insert("type".into(), "command".into());
    it.insert("command".into(), line(FLAG).into());
    m.insert("statusLine".into(), it.into());
    write_settings(m)
}
/// Give the user their own status line back, and forget what Claude Code told.
pub fn claude_undo() -> Result<(), String> {
    let _ = std::fs::remove_file(crate::jobs::claude_file());
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

// Before it uses a tool Claude Code asks its hooks, besides asking the user. Being one of them is the documented way to
// answer for the user. This one says nothing unless a button was pressed.

pub const ASKS: &str = "--claude-asks";
const EVENT: &str = "PermissionRequest";

fn is_ours(hook: &serde_json::Value) -> bool {
    hook["command"].as_str().is_some_and(|c| c.contains(ASKS))
}
/// The same settings with this command as a hook, or without any of ours. Other hooks stay as they are.
fn hooked(m: &mut serde_json::Map<String, serde_json::Value>, command: Option<&str>) -> bool {
    use serde_json::{json, Value};
    let hooks = m.entry("hooks").or_insert_with(|| json!({}));
    let Some(events) = hooks.as_object_mut() else { return false };
    let all = events.entry(EVENT).or_insert_with(|| json!([]));
    let Some(groups) = all.as_array_mut() else { return false };
    for g in groups.iter_mut() {
        if let Some(h) = g.get_mut("hooks").and_then(|h| h.as_array_mut()).filter(|h| h.iter().any(is_ours)) {
            h.retain(|h| !is_ours(h));
            if h.is_empty() {
                *g = Value::Null;
            }
        }
    }
    groups.retain(|g| !g.is_null());
    if let Some(c) = command {
        groups.push(json!({ "matcher": "*", "hooks": [{ "type": "command", "command": c, "timeout": smooth_platform::asks::PATIENCE }] }));
    }
    if groups.is_empty() {
        events.shift_remove(EVENT);
    }
    if events.is_empty() {
        m.shift_remove("hooks");
    }
    true
}
/// Connected, and to a copy that is still there.
pub fn claude_asks_us() -> bool {
    let Ok(m) = read_settings() else { return false };
    let groups = m.get("hooks").and_then(|h| h[EVENT].as_array()).into_iter().flatten();
    let hooks = groups.flat_map(|g| g["hooks"].as_array().into_iter().flatten());
    hooks.filter(|h| is_ours(h)).filter_map(|h| h["command"].as_str()).any(|c| copy(c, ASKS).is_none_or(|p| p.is_file()))
}
/// Called only when the user asks for it.
pub fn claude_asks(on: bool) -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    keep(&p)?;
    if !hooked(&mut m, on.then(|| line(ASKS)).as_deref()) {
        return Err(format!("{}: {}", tr("This file cannot be read"), p.display()));
    }
    write_settings(m)
}
/// The hook itself.
pub fn claude_ask() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    if let Some(out) = smooth_platform::asks::ask(&json, crate::guard::here) {
        println!("{out}");
    }
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = smooth_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = smooth_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == smooth_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::{copy, copy_all, hooked, ASKS, FLAG};
    use std::path::Path;

    #[test]
    fn moving_in_takes_all_but_the_state_of_the_taskbar() {
        let dir = std::env::temp_dir().join(format!("smooth-move-{}", std::process::id()));
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::create_dir_all(a.join("calendars")).unwrap();
        for f in ["config.toml", "stash.json", "taskbar.txt", "update.json", "calendars/1.ics"] {
            std::fs::write(a.join(f), f).unwrap();
        }
        copy_all(&a, &b).unwrap();
        for (f, there) in [("config.toml", false), ("stash.json", true), ("taskbar.txt", false), ("update.json", false), ("calendars/1.ics", true)] {
            assert_eq!((b.join(f).exists(), a.join(f).exists()), (there, true), "{f}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_hook_comes_and_goes_and_leaves_the_others_alone() {
        let read = |t: &str| serde_json::from_str::<serde_json::Map<_, _>>(t).unwrap();
        let line = format!("C:/a.exe {ASKS}");
        for own in [
            r#"{}"#,
            r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"x"}]}]}}"#,
            r#"{"hooks":{"PermissionRequest":[{"matcher":"Bash","hooks":[{"type":"command","command":"y"}]}]}}"#,
        ] {
            let (was, mut m) = (read(own), read(own));
            assert!(hooked(&mut m, Some(&line)) && hooked(&mut m, Some(&line)));
            assert_eq!(serde_json::to_string(&m).unwrap().matches(ASKS).count(), 1, "once, however often it is asked for");
            assert!(hooked(&mut m, None));
            assert_eq!(m, was);
        }
        assert!(!hooked(&mut read(r#"{"hooks":[]}"#), Some(&line)), "not what it should be");
    }
    #[test]
    fn knows_which_copy_a_status_line_runs() {
        assert_eq!(copy("C:/Apps/smooth.exe --claude-statusline", FLAG), Some(Path::new("C:/Apps/smooth.exe")));
        assert_eq!(copy("\"C:/My Apps/smooth.exe\" --claude-statusline", FLAG), Some(Path::new("C:/My Apps/smooth.exe")));
        for own in [
            "bash -c 'C:/Apps/smooth.exe --claude-statusline | head -1'",
            "& \"C:/Apps/smooth.exe\" --claude-statusline",
            "C:/wrap.exe C:/Apps/smooth.exe --claude-statusline",
            "~/smooth.exe --claude-statusline",
            "ccusage statusline",
        ] {
            assert_eq!(copy(own, FLAG), None, "{own}");
        }
    }
}
