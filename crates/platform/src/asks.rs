//! Claude Code asks its hooks before it uses a tool. One of them can be us: that process writes down what is wanted, and
//! waits until the bar has written the answer beside it, or until it no longer matters.
use smooth_core::asks::{hook, parse, reply, write, Answer, Ask};
use smooth_core::store::write_atomic;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

/// Claude Code itself gives up on a hook after so many seconds, which is written in its settings.
pub const PATIENCE: u64 = 600;
/// It has to be this old before it can be taken for one that is over: Claude Code says late that it waits.
const SETTLED: Duration = Duration::from_secs(8);

fn folder() -> PathBuf {
    crate::util::data_dir().join("asks")
}
/// Changes whenever something is asked or answered.
pub fn stamp() -> Option<SystemTime> {
    std::fs::metadata(folder()).ok()?.modified().ok()
}
fn file(id: &str, kind: &str) -> Option<PathBuf> {
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_digit() || c == '-');
    plain.then(|| folder().join(format!("{id}.{kind}")))
}
fn pid(id: &str) -> u32 {
    id.rsplit_once('-').and_then(|(_, p)| p.parse().ok()).unwrap_or(0)
}
fn remove(id: &str) {
    for f in ["json", "answer"].into_iter().filter_map(|k| file(id, k)) {
        let _ = std::fs::remove_file(f);
    }
}

/// The hook itself: what Claude Code has told goes in, what it should hear comes out. `there`: is the bar running?
pub fn ask(told: &str, there: impl Fn() -> bool) -> Option<String> {
    let at = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).ok()?.as_millis();
    let id = format!("{at}-{}", std::process::id());
    let ask = hook(&id, told)?;
    if !there() {
        return None;
    }
    std::fs::create_dir_all(folder()).ok()?;
    let (asked, answer) = (file(&id, "json")?, file(&id, "answer")?);
    write_atomic(&asked, &write(&ask)).ok()?;
    let since = Instant::now();
    let mut said = None;
    for i in 1.. {
        std::thread::sleep(Duration::from_millis(150));
        said = std::fs::read_to_string(&answer).ok().and_then(|a| parse::<Answer>(&a)).filter(|a| ask.takes(a));
        // The bar takes the question away when it has been answered elsewhere.
        if said.is_some() || !asked.exists() || since.elapsed().as_secs() + 10 > PATIENCE || i % 7 == 0 && !there() {
            break;
        }
    }
    remove(&id);
    reply(told, &said?)
}

/// Everything that is being asked, the last one at the end. What has been left behind is cleared away.
pub fn read() -> Vec<Ask> {
    let mut all: Vec<Ask> = vec![];
    for p in std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|e| e.path()) {
        let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        if crate::util::process_path(pid(&id)).is_none() {
            remove(&id);
        } else if p.extension().is_some_and(|e| e == "json") {
            let ask = std::fs::read_to_string(&p).ok().and_then(|t| parse::<Ask>(&t));
            all.extend(ask.filter(|a| a.id == id && file(&id, "answer").is_some_and(|f| !f.exists())));
        }
    }
    all.sort_by(|a, b| a.id.cmp(&b.id));
    all
}
pub fn answer(ask: &Ask, a: &Answer) -> Result<(), String> {
    let there = file(&ask.id, "json").is_some_and(|f| f.exists()) && ask.takes(a);
    let to = file(&ask.id, "answer").filter(|_| there).ok_or_else(String::new)?;
    write_atomic(&to, &write(a)).map_err(|e| e.to_string())
}
/// Its session has gone on, so nobody waits for this any more.
pub fn over(ask: &Ask) {
    let old = file(&ask.id, "json").and_then(|f| f.metadata().ok()?.modified().ok()?.elapsed().ok()).is_some_and(|t| t > SETTLED);
    if old {
        remove(&ask.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_plain_names() {
        assert!(file("12-3", "json").is_some());
        assert!(file("..\\x", "json").is_none() && file("", "json").is_none());
        assert_eq!((pid("12-34"), pid("x")), (34, 0));
    }
}
