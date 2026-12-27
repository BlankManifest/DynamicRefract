//! What the agents of T3 Code and Claude are doing, worked out from their own records.
use crate::asks::Ask;
use crate::config::Agents;
use crate::date::Date;
use serde_json::Value;

/// One thread the way T3 Code keeps it. What does not apply is empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub project: String,
    /// The thread that started this one to do a part of its work.
    pub parent: String,
    /// The last run that has begun, and how it is going.
    pub run: String,
    pub status: String,
    /// Another message is waiting for its turn.
    pub queued: bool,
    /// What kind of answer it asks for.
    pub request: String,
    pub ask: Option<Ask>,
    /// The session of Claude Code behind it, if it is one.
    pub session: String,
    /// Work that goes on after the run, as JSON.
    pub background: String,
    pub work: Work,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// Stopped by the user, or never started.
    #[default]
    Idle,
    Working,
    /// It has asked something.
    Question,
    /// It wants to do something it may not do by itself.
    Approval,
    Done,
    Failed,
}
impl Phase {
    /// Nothing happens until the user does something.
    pub fn waits(self) -> bool {
        matches!(self, Phase::Question | Phase::Approval)
    }
    pub fn wanted(self, by: Agents) -> bool {
        match by {
            Agents::Off => false,
            Agents::Needed => self.waits() || self == Phase::Failed,
            Agents::All => self.waits() || matches!(self, Phase::Failed | Phase::Done),
        }
    }
}

/// What kind of thing a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Command,
    Change,
    Read,
    Search,
    Web,
    /// A helper, or whatever else has a name of its own.
    Tool,
}
/// One thing an agent did or is doing: never what was said or what came of it, only what it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub doing: Doing,
    /// The program, the file, the tool; may be empty.
    pub what: String,
    /// Seconds since 1970; `None`: not over yet.
    pub from: i64,
    pub to: Option<i64>,
}
/// The run that is under way.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Work {
    /// Seconds since 1970; 0 when nobody knows.
    pub since: i64,
    /// The last few, the newest at the end.
    pub steps: Vec<Step>,
    pub commands: u32,
    pub files: u32,
}
/// So many steps are kept.
pub const STEPS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Maker {
    #[default]
    T3,
    /// Claude Code, on its own or in the Claude app. The process it runs in.
    Claude(u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Agent {
    pub maker: Maker,
    pub id: String,
    pub title: String,
    pub project: String,
    pub run: String,
    pub phase: Phase,
    pub work: Work,
    pub session: String,
    /// What it waits for, as far as that is known.
    pub ask: Option<Ask>,
}
impl Agent {
    /// Is there more to say than that it is at work?
    pub fn tells(&self) -> bool {
        self.phase.waits() || !self.work.steps.is_empty()
    }
}

/// What a tool does, going by its name.
pub fn tool(name: &str) -> Doing {
    match name {
        "Bash" | "PowerShell" | "shell" => Doing::Command,
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "apply_patch" => Doing::Change,
        "Read" | "NotebookRead" => Doing::Read,
        "Grep" | "Glob" | "LS" => Doing::Search,
        "WebSearch" | "WebFetch" => Doing::Web,
        _ => Doing::Tool,
    }
}
/// `mcp__server__open_page` says no more than “open page”.
pub fn tool_name(name: &str) -> String {
    name.rsplit("__").next().unwrap_or(name).replace(['_', '-'], " ").trim().into()
}
pub fn file_name(path: &str) -> String {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").into()
}
/// The first command of a script that does something, without the way there.
pub fn brief(script: &str) -> String {
    let parts = script.split(['\n', ';', '|', '&', '{', '(']).map(str::trim);
    let dull = |p: &str| {
        let first = p.split_whitespace().next().unwrap_or("");
        first.is_empty()
            || first.contains('=')
            || first.starts_with(['#', '$', '-', '}', ')', '"', '\'', '<'])
            || matches!(first, "cd" | "export" | "set" | "echo" | "sleep" | "for" | "do" | "done" | "if" | "then" | "fi" | "while" | "true")
    };
    let Some(p) = parts.into_iter().find(|p| !dull(p)) else { return String::new() };
    let mut out = String::new();
    for (i, w) in p.split_whitespace().enumerate() {
        // Where input comes from and output goes says nothing. The program itself may be a whole path.
        if w.contains(['<', '>']) || i > 3 {
            break;
        }
        let w = if i == 0 { file_name(w) } else { w.into() };
        if i > 0 && (out.len() + w.len() > 32 || w.starts_with(['"', '\''])) {
            break;
        }
        out += if i > 0 { " " } else { "" };
        out += &w;
    }
    out.chars().take(40).collect()
}
/// `2026-12-27T17:14:18.810Z` in seconds since 1970.
pub fn seconds(iso: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| iso.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(Date::new(y as _, m as _, d as _).at(0) + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?)
}
/// Only the last steps matter. All but the last are over, even if nobody has written that down.
pub fn last(mut steps: Vec<Step>) -> Vec<Step> {
    steps.drain(..steps.len().saturating_sub(STEPS));
    for i in 1..steps.len() {
        let next = steps[i].from;
        steps[i - 1].to.get_or_insert(next);
    }
    steps
}

/// The same rules T3 Code itself goes by.
fn phase(r: &Row) -> Phase {
    match r.request.as_str() {
        "user_input" => return Phase::Question,
        "" | "auth_refresh" => {}
        _ => return Phase::Approval,
    }
    let tasks = serde_json::from_str::<Value>(&r.background).ok();
    let tasks = tasks.as_ref().and_then(Value::as_array).map_or(&[][..], |a| a);
    let is = |t: &Value, k: &str| t[k].as_bool() == Some(true);
    if tasks.iter().any(|t| is(t, "needsUserAction")) {
        return Phase::Question;
    }
    // A command left running does not keep a thread from being done, a helper does.
    let more = r.queued || tasks.iter().any(|t| is(t, "awaited") || matches!(t["kind"].as_str(), Some("subagent" | "background_task")));
    match r.status.as_str() {
        "preparing" | "starting" | "running" | "waiting" => Phase::Working,
        "completed" if more => Phase::Working,
        "completed" => Phase::Done,
        "failed" => Phase::Failed,
        _ => Phase::Idle,
    }
}

/// The threads the user has started. When a helper of one of them waits, the thread does.
pub fn agents(rows: &[Row]) -> Vec<Agent> {
    let mut out: Vec<Agent> = rows
        .iter()
        .filter(|r| r.parent.is_empty())
        .map(|r| Agent {
            maker: Maker::T3,
            work: r.work.clone(),
            id: r.id.clone(),
            title: r.title.trim().into(),
            project: r.project.clone(),
            run: r.run.clone(),
            phase: phase(r),
            session: r.session.clone(),
            ask: r.ask.clone().filter(|_| phase(r).waits()),
        })
        .collect();
    for r in rows.iter().filter(|r| !r.parent.is_empty()) {
        let asks = phase(r);
        if !asks.waits() {
            continue;
        }
        let mut top = r;
        // Helpers can have helpers. Not more often than there are rows, whatever is written there.
        for _ in 0..rows.len() {
            match rows.iter().find(|p| p.id == top.parent) {
                Some(p) => top = p,
                None => break,
            }
        }
        if let Some(a) = out.iter_mut().find(|a| a.id == top.id && a.phase == Phase::Working) {
            (a.phase, a.ask) = (asks, r.ask.clone());
        }
    }
    out
}

/// What the user may want to hear about since the last look. A thread seen for the first time is no news:
/// it has only been renamed or opened again.
pub fn news<'a>(was: &[Agent], now: &'a [Agent]) -> Vec<&'a Agent> {
    now.iter()
        .filter(|a| {
            let before = was.iter().find(|b| b.id == a.id);
            match a.phase {
                Phase::Idle | Phase::Working => false,
                Phase::Question | Phase::Approval => before.is_none_or(|b| b.phase != a.phase),
                Phase::Done | Phase::Failed => before.is_some_and(|b| b.run != a.run || b.phase == Phase::Working || b.phase.waits()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, status: &str) -> Row {
        Row { id: id.into(), title: format!("{id} "), run: "1".into(), status: status.into(), ..Default::default() }
    }
    fn one(r: Row) -> Phase {
        agents(&[r])[0].phase
    }
    #[test]
    fn each_state_has_its_meaning() {
        for (s, p) in [("running", Phase::Working), ("waiting", Phase::Working), ("completed", Phase::Done), ("failed", Phase::Failed), ("interrupted", Phase::Idle), ("", Phase::Idle)] {
            assert_eq!(one(row("a", s)), p, "{s}");
        }
        assert_eq!(one(Row { request: "user_input".into(), ..row("a", "running") }), Phase::Question);
        assert_eq!(one(Row { request: "command".into(), ..row("a", "running") }), Phase::Approval);
        assert_eq!(one(Row { request: "auth_refresh".into(), ..row("a", "running") }), Phase::Working);
    }
    #[test]
    fn scripts_are_cut_to_what_they_do() {
        for (s, b) in [
            ("cd ~/x; export PATH=\"$HOME\"\ncargo test --workspace 2>&1 | tail -3", "cargo test --workspace"),
            ("python -I - <<'E'\nimport os", "python -I -"),
            ("C:/tools/node.exe build.js", "node.exe build.js"),
            ("$x = 1; Get-Process smooth", "Get-Process smooth"),
            ("git commit -qm \"a secret\"", "git commit -qm"),
            ("cd ~/x", ""),
            ("", ""),
        ] {
            assert_eq!(brief(s), b, "{s}");
        }
        assert_eq!((tool_name("mcp__t3-code__html_render"), file_name(r"C:\a\b.rs")), ("html render".into(), "b.rs".into()));
    }
    #[test]
    fn times_and_steps() {
        assert_eq!(seconds("1970-01-02T00:01:02.810Z"), Some(86462));
        assert_eq!((seconds("yesterday"), seconds("2026-13-01T00:00:00Z"), seconds("")), (None, None, None));
        let step = |from, to| Step { doing: Doing::Read, what: String::new(), from, to };
        let v = last(vec![step(1, None), step(2, None), step(3, Some(4)), step(5, None), step(6, None)]);
        assert_eq!(v, [step(2, Some(3)), step(3, Some(4)), step(5, Some(6)), step(6, None)]);
    }
    #[test]
    fn it_is_not_done_while_something_goes_on() {
        let with = |b: &str| one(Row { background: b.into(), ..row("a", "completed") });
        assert_eq!(one(Row { queued: true, ..row("a", "completed") }), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"subagent"}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","awaited":true}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","needsUserAction":true}]"#), Phase::Question);
        for quiet in [r#"[{"taskId":"x","kind":"command"}]"#, "[]", "null", "", "{", r#"{"kind":"subagent"}"#] {
            assert_eq!(with(quiet), Phase::Done, "{quiet}");
        }
    }
    #[test]
    fn a_helper_speaks_through_its_thread() {
        let asks = Row { parent: "b".into(), request: "command".into(), ..row("c", "running") };
        let v = agents(&[row("a", "running"), Row { parent: "a".into(), ..row("b", "running") }, asks.clone()]);
        assert_eq!((v.len(), v[0].phase, v[0].title.as_str()), (1, Phase::Approval, "a"));
        // One that goes in circles.
        assert!(agents(&[Row { parent: "c".into(), ..row("b", "running") }, asks]).is_empty());
    }
    #[test]
    fn only_changes_are_news() {
        let v = |s: &str, run: &str| agents(&[Row { run: run.into(), ..row("a", s) }]);
        let phases = |was: &[Agent], now: &[Agent]| news(was, now).iter().map(|a| a.phase).collect::<Vec<_>>();
        assert_eq!(phases(&v("running", "1"), &v("completed", "1")), [Phase::Done]);
        assert_eq!(phases(&v("completed", "1"), &v("completed", "2")), [Phase::Done], "it was over before the next look");
        assert_eq!(phases(&v("completed", "1"), &v("completed", "1")), []);
        assert_eq!(phases(&[], &v("completed", "1")), []);
        assert_eq!(phases(&v("running", "1"), &v("interrupted", "1")), []);
        let asks = agents(&[Row { request: "user_input".into(), ..row("a", "running") }]);
        assert_eq!(phases(&v("running", "1"), &asks), [Phase::Question]);
        assert_eq!(phases(&asks, &asks), []);
        assert!(!Phase::Done.wanted(Agents::Needed) && Phase::Done.wanted(Agents::All) && !Phase::Question.wanted(Agents::Off));
    }
}
