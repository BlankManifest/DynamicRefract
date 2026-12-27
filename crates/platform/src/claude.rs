//! The sessions of Claude Code that are open, from its own folder. Nothing is written there.
use smooth_core::agents::{file_name, Agent, Maker, Phase};
use smooth_core::claude::{session, shelf, work, Session};
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The end of a record is enough for the last steps.
const TAIL: u64 = 384 * 1024;

pub fn root() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".claude")))
}
fn sessions(root: &Path) -> Vec<(Session, PathBuf)> {
    let dir = std::fs::read_dir(root.join("sessions")).into_iter().flatten().flatten().map(|e| e.path());
    let all = dir.filter(|p| p.extension().is_some_and(|e| e == "json")).filter_map(|p| session(&std::fs::read_to_string(p).ok()?));
    all.filter(|s| s.phase != Phase::Idle)
        .map(|s| {
            let record = root.join("projects").join(shelf(&s.folder)).join(format!("{}.jsonl", s.id));
            (s, record)
        })
        .collect()
}
/// Changes whenever a session has moved on. The files are few and small, so they are simply read.
pub fn stamp(root: &Path) -> Option<u64> {
    let all = sessions(root);
    let mut h = DefaultHasher::new();
    for (s, record) in &all {
        let m = std::fs::metadata(record).ok();
        (&s.id, s.phase as u8, s.since, &s.title, m.map(|m| (m.len(), m.modified().ok()))).hash(&mut h);
    }
    (!all.is_empty()).then(|| h.finish())
}
fn tail(p: &Path) -> Option<String> {
    let mut f = File::open(p).ok()?;
    let n = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(n.saturating_sub(TAIL))).ok()?;
    let mut b = vec![];
    f.take(TAIL).read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}
/// Those at work or waiting. A file can stay behind when a session is killed, so its process has to be there.
pub fn read(root: &Path) -> Vec<Agent> {
    let there = |s: &Session| s.pid != 0 && crate::util::process_path(s.pid).is_some_and(|p| file_name(&p).to_lowercase().contains("claude") || file_name(&p).to_lowercase().contains("node"));
    sessions(root)
        .into_iter()
        .filter(|(s, _)| there(s))
        .map(|(s, record)| Agent {
            maker: Maker::Claude(s.pid),
            work: work(&tail(&record).unwrap_or_default(), s.since),
            run: s.since.to_string(),
            project: file_name(&s.folder),
            id: s.id,
            title: s.title,
            phase: s.phase,
            session: String::new(),
            ask: None,
        })
        .collect()
}
