//! Downloads and builds that are under way. Files are only looked at from outside, and nothing is written.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::agents::file_name;
use smooth_core::progress::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::core::PWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;

/// What is of interest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ask {
    pub downloads: bool,
    pub builds: bool,
}

/// Shorter work is over before anyone has read what it is.
const WORTH: Duration = Duration::from_secs(4);
/// So long it stays when it is done.
const AFTER: Duration = Duration::from_secs(6);

pub fn folder() -> Option<PathBuf> {
    crate::apps::known_dir(&windows::Win32::UI::Shell::FOLDERID_Downloads)
}
/// Changes when a file comes or goes there, and costs next to nothing to ask for.
pub fn stamp(folder: &Path) -> Option<SystemTime> {
    std::fs::metadata(folder).ok()?.modified().ok()
}

struct Load {
    work: Work,
    since: Instant,
    speed: Speed,
    total: u64,
    /// How often its size was looked for.
    asked: u32,
    over: Option<Instant>,
}
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
struct Build {
    work: Work,
    since: Instant,
    process: Handle,
    over: Option<Instant>,
}

#[derive(Default)]
struct Look {
    loads: Vec<Load>,
    builds: Vec<Build>,
    /// What a process builds, if anything, so that it is only asked once.
    known: HashMap<u32, (String, Option<String>)>,
    start: Option<Instant>,
}
impl Look {
    fn downloads(&mut self, folder: &Path, browsers: &[PathBuf]) {
        let now = Instant::now();
        let at = now.duration_since(*self.start.get_or_insert(now)).as_secs_f64() + 1.0;
        let there: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter(|e| e.file_name().to_str().is_some_and(|n| partial(n).is_some())).map(|e| e.path()).collect();
        for path in &there {
            // The folder is told the size late, an open file is not.
            let Ok(m) = File::open(path).and_then(|f| f.metadata()).or_else(|_| std::fs::metadata(path)) else { continue };
            let id = path.to_string_lossy().into_owned();
            // One that has been left lying about is no download that goes on.
            let fresh = m.modified().ok().and_then(|t| t.elapsed().ok()).is_none_or(|t| t < Duration::from_secs(60));
            if !self.loads.iter().any(|l| l.work.id == id) {
                if !fresh {
                    continue;
                }
                let title = partial(&file_name(&id)).unwrap_or_default();
                let work = Work { id: id.clone(), kind: Kind::Download, title, done: None, size: 0, speed: 0, seconds: 0, over: None, path: String::new(), window: 0, pid: 0 };
                self.loads.push(Load { work, since: now, speed: Speed::default(), total: 0, asked: 0, over: None });
            }
            let Some(l) = self.loads.iter_mut().find(|l| l.work.id == id) else { continue };
            if l.total == 0 && l.asked < 12 {
                l.asked += 1;
                if let Some((total, target)) = browsers.iter().find_map(|b| expected(b, path)) {
                    l.total = total;
                    if l.work.title.is_empty() {
                        l.work.title = file_name(&target);
                    }
                }
            }
            l.work.size = m.len();
            l.work.speed = l.speed.look(m.len(), at);
            l.work.done = (l.total > 0).then(|| (m.len() as f64 / l.total as f64).min(1.0) as f32);
        }
        for l in self.loads.iter_mut().filter(|l| l.over.is_none() && !there.iter().any(|p| p.to_string_lossy() == l.work.id)) {
            // A browser gives a file its name as soon as it knows it, and its real one in the end.
            l.over = Some(now);
            let last = folder.join(&l.work.title);
            let done = !l.work.title.is_empty() && last.is_file();
            (l.work.over, l.work.path) = (Some(done), if done { last.to_string_lossy().into_owned() } else { String::new() });
            if done {
                l.work.done = Some(1.0);
            }
        }
        // The same download under its new name goes on where it was.
        for i in 0..self.loads.len() {
            if self.loads[i].over.is_some() && self.loads[i].work.over == Some(false) {
                if let Some(k) = self.loads.iter().position(|n| n.over.is_none() && n.since == now && n.work.size >= self.loads[i].work.size) {
                    (self.loads[k].since, self.loads[k].speed) = (self.loads[i].since, self.loads[i].speed);
                }
            }
        }
        // Cancelled, or renamed: nobody has to be told.
        self.loads.retain(|l| l.over.is_none_or(|t| l.work.over == Some(true) && t.elapsed() < AFTER && t - l.since >= WORTH));
    }

    fn builds(&mut self) {
        let now = Instant::now();
        let all = processes();
        self.known.retain(|pid, k| all.iter().any(|p| p.pid == *pid && p.exe == k.0));
        for p in all.iter().filter(|p| may_build(&p.exe)) {
            self.known.entry(p.pid).or_insert_with(|| (p.exe.clone(), command(p.pid).and_then(|c| build(&c))));
        }
        let builders: Vec<u32> = self.known.iter().filter(|k| k.1 .1.is_some()).map(|k| *k.0).collect();
        for pid in topmost(&all, &builders) {
            if self.builds.iter().any(|b| b.work.pid == pid) {
                continue;
            }
            let Ok(h) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid) }) else { continue };
            let title = self.known.get(&pid).and_then(|k| k.1.clone()).unwrap_or_default();
            let work = Work { id: format!("build:{pid}"), kind: Kind::Build, title, done: None, size: 0, speed: 0, seconds: 0, over: None, path: String::new(), window: 0, pid };
            self.builds.push(Build { work, since: now, process: Handle(h), over: None });
        }
        for b in self.builds.iter_mut().filter(|b| b.over.is_none()) {
            let mut code = 0u32;
            unsafe {
                if WaitForSingleObject(b.process.0, 0) == WAIT_OBJECT_0 {
                    let known = GetExitCodeProcess(b.process.0, &mut code).is_ok();
                    (b.over, b.work.over) = (Some(now), Some(known && code == 0));
                }
            }
        }
        self.builds.retain(|b| b.over.is_none_or(|t| t.elapsed() < AFTER && t - b.since >= WORTH));
    }

    fn all(&mut self) -> Vec<Work> {
        let secs = |since: Instant, over: Option<Instant>| (over.unwrap_or_else(Instant::now) - since).as_secs() as i64;
        let loads = self.loads.iter_mut().map(|l| (&mut l.work, l.since, l.over));
        let builds = self.builds.iter_mut().map(|b| (&mut b.work, b.since, b.over));
        let mut out = vec![];
        for (w, since, over) in loads.chain(builds) {
            w.seconds = secs(since, over);
            if w.seconds >= WORTH.as_secs() as i64 || w.kind == Kind::Download && w.seconds >= 1 {
                out.push(w.clone());
            }
        }
        out
    }
    fn busy(&self) -> bool {
        !self.loads.is_empty() || !self.builds.is_empty()
    }
}

/// Where browsers built on Chromium keep the list of downloads, with how large each is going to be.
fn browsers() -> Vec<PathBuf> {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return vec![] };
    let homes = ["BraveSoftware/Brave-Browser", "Google/Chrome", "Microsoft/Edge", "Vivaldi", "Chromium"].map(|b| local.join(b).join("User Data"));
    homes.iter().filter_map(|h| std::fs::read_dir(h).ok()).flatten().flatten().map(|e| e.path().join("History")).filter(|p| p.is_file()).collect()
}
/// How large a file is going to be, and what it is going to be called. Only the downloads that are under way are read.
fn expected(history: &Path, file: &Path) -> Option<(u64, String)> {
    let db = Db::snapshot(history)?;
    let rows = db.rows(c"SELECT total_bytes, current_path, target_path FROM downloads WHERE state = 0 ORDER BY id DESC LIMIT ?1", 20)?;
    let file = file.to_string_lossy();
    rows.into_iter().find(|r| r[1].eq_ignore_ascii_case(&file)).and_then(|r| Some((r[0].parse().ok().filter(|n| *n > 0)?, r[2].clone())))
}

fn processes() -> Vec<Proc> {
    let mut out = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            out.push(Proc { pid: e.th32ProcessID, parent: e.th32ParentProcessID, exe: String::from_utf16_lossy(&e.szExeFile[..n]) });
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}

#[link(name = "ntdll", kind = "raw-dylib")]
extern "system" {
    fn NtQueryInformationProcess(process: HANDLE, class: i32, out: *mut c_void, len: u32, used: *mut u32) -> i32;
}
/// What a process was started with.
fn command(pid: u32) -> Option<String> {
    const COMMAND_LINE: i32 = 60;
    unsafe {
        let p = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        // A `UNICODE_STRING` with the text right behind it; in units of 8 bytes, because it begins with a pointer.
        let mut b = vec![0u64; 8 * 1024 + 2];
        let mut used = 0;
        if NtQueryInformationProcess(p.0, COMMAND_LINE, b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut used) < 0 {
            return None;
        }
        let s = &*(b.as_ptr() as *const UNICODE_STRING);
        let PWSTR(text) = s.Buffer;
        (!text.is_null()).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(text, s.Length as usize / 2)))
    }
}

/// Costs a sleeping thread until somebody asks. It answers when there is something, and once more when there is not.
pub fn start(post: Post<Vec<Work>>) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    crate::util::thread("work", move || {
        let (mut look, mut told, folder) = (Look::default(), vec![], folder());
        let mut lists: Option<Vec<PathBuf>> = None;
        while let Ok(ask) = rx.recv() {
            match &folder {
                Some(f) if ask.downloads => look.downloads(f, lists.get_or_insert_with(browsers)),
                _ => look.loads.clear(),
            }
            if ask.builds {
                look.builds();
            } else {
                look.builds.clear();
                look.known.clear();
            }
            let now = look.all();
            if now != told || look.busy() {
                told.clone_from(&now);
                post(now);
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_process_tells_what_it_was_started_with() {
        assert!(command(std::process::id()).unwrap().contains("smooth"));
        assert!(processes().iter().any(|p| p.pid == std::process::id()));
    }
    #[test]
    fn a_download_from_begin_to_end() {
        let dir = std::env::temp_dir().join(format!("dynamicrefract-work-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (part, all) = (dir.join("a.zip.crdownload"), dir.join("a.zip"));
        std::fs::write(&part, [0; 100]).unwrap();
        let mut l = Look::default();
        l.downloads(&dir, &[]);
        assert_eq!((l.loads.len(), l.loads[0].work.title.as_str(), l.loads[0].work.size), (1, "a.zip", 100));
        assert!(l.all().is_empty(), "too short to be told");
        l.loads[0].since -= WORTH;
        assert_eq!(l.all().len(), 1);
        std::fs::rename(&part, &all).unwrap();
        l.downloads(&dir, &[]);
        assert_eq!((l.loads[0].work.over, l.loads[0].work.path.ends_with("a.zip")), (Some(true), true));
        l.loads[0].over = Some(Instant::now() - AFTER);
        l.loads[0].since -= AFTER * 2;
        l.downloads(&dir, &[]);
        assert!(!l.busy());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
