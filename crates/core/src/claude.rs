//! What Claude Code is doing, from the notes it keeps on this computer: a small file for every session that is open,
//! and a record of it that grows line by line.
use crate::agents::{brief, file_name, last, seconds, tool, tool_name, Doing, Phase, Step, Work};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub id: String,
    pub pid: u32,
    pub folder: String,
    pub title: String,
    pub phase: Phase,
    /// Since when, in seconds.
    pub since: i64,
}

/// `None` for what cannot be read, and for sessions T3 Code runs: those are told about there.
pub fn session(json: &str) -> Option<Session> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    if v["entrypoint"] == "t3-code" {
        return None;
    }
    let folder = text("cwd");
    let title = Some(text("name")).filter(|t| !t.is_empty()).unwrap_or_else(|| file_name(&folder));
    let phase = match v["status"].as_str()? {
        "busy" => Phase::Working,
        "waiting" => Phase::Question,
        _ => Phase::Idle,
    };
    let id = text("sessionId");
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    plain.then(|| Session { id, pid: v["pid"].as_u64().unwrap_or(0) as u32, title, folder, phase, since: v["statusUpdatedAt"].as_i64().unwrap_or(0) / 1000 })
}

/// The folder in which the record of a session lies, named after the one it works in.
pub fn shelf(folder: &str) -> String {
    folder.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// What was done since then, from the end of a record. Of what was said nothing is taken.
pub fn work(record: &str, since: i64) -> Work {
    let mut steps: Vec<(String, Step)> = vec![];
    let mut work = Work { since, ..Default::default() };
    let mut files = std::collections::HashSet::new();
    for v in record.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        let Some(at) = v["timestamp"].as_str().and_then(seconds).filter(|t| *t >= since) else { continue };
        if v["isSidechain"] == true {
            continue;
        }
        for part in v["message"]["content"].as_array().into_iter().flatten() {
            let text = |k: &str| part["input"][k].as_str().unwrap_or("");
            match part["type"].as_str() {
                Some("tool_use") => {
                    let name = part["name"].as_str().unwrap_or("");
                    let doing = tool(name);
                    let what = match doing {
                        Doing::Command => brief(text("command")),
                        Doing::Change | Doing::Read => file_name(if text("file_path").is_empty() { text("notebook_path") } else { text("file_path") }),
                        Doing::Tool => tool_name(name),
                        Doing::Search | Doing::Web => String::new(),
                    };
                    work.commands += (doing == Doing::Command) as u32;
                    if doing == Doing::Change {
                        files.insert(what.clone());
                    }
                    steps.push((part["id"].as_str().unwrap_or("").into(), Step { doing, what, from: at, to: None }));
                }
                Some("tool_result") => {
                    if let Some(s) = steps.iter_mut().rev().find(|s| part["tool_use_id"] == s.0.as_str()) {
                        s.1.to = Some(at);
                    }
                }
                _ => {}
            }
        }
    }
    work.files = files.len() as u32;
    work.steps = last(steps.into_iter().map(|s| s.1).collect());
    work
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sessions() {
        let s = session(r#"{"pid":7,"sessionId":"a-1","cwd":"C:\\code\\site","status":"busy","entrypoint":"claude-desktop","statusUpdatedAt":5000}"#).unwrap();
        assert_eq!((s.pid, s.title.as_str(), s.phase, s.since), (7, "site", Phase::Working, 5));
        assert_eq!(shelf(&s.folder), "C--code-site");
        assert_eq!(session(r#"{"sessionId":"a","status":"idle","name":"Fix it"}"#).map(|s| (s.title, s.phase)), Some(("Fix it".into(), Phase::Idle)));
        for no in ["", "{}", r#"{"sessionId":"a","status":"busy","entrypoint":"t3-code"}"#, r#"{"sessionId":"..\\x","status":"busy"}"#] {
            assert_eq!(session(no), None, "{no}");
        }
    }
    #[test]
    fn only_what_was_done_and_nothing_that_was_said() {
        let record = concat!(
            "half a line\"}\n",
            r#"{"timestamp":"1970-01-01T00:00:01Z","message":{"content":[{"type":"tool_use","id":"0","name":"Read","input":{"file_path":"old.rs"}}]}}"#,
            "\n",
            r#"{"timestamp":"1970-01-01T00:00:10Z","message":{"content":[{"type":"text","text":"secret"},{"type":"tool_use","id":"1","name":"Edit","input":{"file_path":"C:\\a\\b.rs"}}]}}"#,
            "\n",
            r#"{"timestamp":"1970-01-01T00:00:12Z","message":{"content":[{"type":"tool_result","tool_use_id":"1","content":"secret"}]}}"#,
            "\n",
            r#"{"timestamp":"1970-01-01T00:00:13Z","message":{"content":"secret"}}"#,
            "\n",
            r#"{"timestamp":"1970-01-01T00:00:14Z","message":{"content":[{"type":"tool_use","id":"2","name":"Bash","input":{"command":"cargo test"}}]}}"#
        );
        let w = work(record, 5);
        let step = |doing, what: &str, from, to| Step { doing, what: what.into(), from, to };
        assert_eq!(w, Work { since: 5, steps: vec![step(Doing::Change, "b.rs", 10, Some(12)), step(Doing::Command, "cargo test", 14, None)], commands: 1, files: 1 });
        assert!(!format!("{w:?}").contains("secret"));
    }
}
