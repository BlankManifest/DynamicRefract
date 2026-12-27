//! The threads of T3 Code, from the database it keeps on this computer. Nothing is written there.
use crate::sqlite::Db;
use smooth_core::agents::{brief, file_name, last, tool, tool_name, Doing, Row, Step, Work};
use std::collections::HashMap;
use std::ffi::CStr;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The folder of T3 Code.
pub fn root() -> Option<PathBuf> {
    std::env::var_os("T3CODE_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".t3")))
}
fn database(root: &Path) -> PathBuf {
    root.join(r"userdata\statev2.sqlite")
}

/// Changes whenever something was written, and costs next to nothing to ask for. `None` when T3 Code has
/// not been used on this computer.
pub fn stamp(root: &Path) -> Option<(u64, SystemTime)> {
    let db = database(root);
    // New entries go to a second file first, which is not there while the program is closed. The time
    // in the folder lags behind, only an open file tells the real one.
    let m = File::open(db.with_extension("sqlite-wal")).or_else(|_| File::open(&db)).ok()?.metadata().ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Only what has moved in the last days, and of a conversation nothing but its title and what kind of steps it takes.
const THREADS: &CStr = c"
SELECT t.thread_id, t.title,
  (SELECT p.title FROM projection_projects p WHERE p.project_id = t.project_id),
  CASE json_extract(t.payload_json, '$.lineage.relationshipToParent')
    WHEN 'subagent' THEN json_extract(t.payload_json, '$.lineage.parentThreadId') END,
  r.run_id, r.status,
  EXISTS (SELECT 1 FROM orchestration_v2_projection_runs q WHERE q.thread_id = t.thread_id AND q.status = 'queued'),
  (SELECT q.kind FROM orchestration_v2_projection_runtime_requests q
    WHERE q.thread_id = t.thread_id AND q.status = 'pending' ORDER BY q.created_at DESC LIMIT 1),
  (SELECT json_extract(p.payload_json, '$.pendingBackgroundTasks') FROM orchestration_v2_projection_provider_threads p
    WHERE p.provider_thread_id = t.active_provider_thread_id)
FROM orchestration_v2_projection_threads t
LEFT JOIN orchestration_v2_projection_runs r ON r.run_id = (
  SELECT l.run_id FROM orchestration_v2_projection_runs l
  WHERE l.thread_id = t.thread_id AND l.status <> 'queued' ORDER BY l.ordinal DESC LIMIT 1)
WHERE t.updated_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-' || ?1 || ' days')
  AND t.archived_at IS NULL AND t.deleted_at IS NULL";

/// The runs under way: when they began and how much was done in them.
const RUNS: &CStr = c"
SELECT r.run_id, strftime('%s', coalesce(json_extract(r.payload_json, '$.startedAt'), r.requested_at)),
  (SELECT count(*) FROM orchestration_v2_projection_turn_items i WHERE i.run_id = r.run_id AND i.type = 'command_execution'),
  (SELECT count(DISTINCT json_extract(i.payload_json, '$.fileName')) FROM orchestration_v2_projection_turn_items i WHERE i.run_id = r.run_id AND i.type = 'file_change')
FROM orchestration_v2_projection_runs r JOIN orchestration_v2_projection_threads t ON t.thread_id = r.thread_id
WHERE r.status IN ('preparing', 'starting', 'running', 'waiting')
  AND t.updated_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-' || ?1 || ' days') AND t.archived_at IS NULL AND t.deleted_at IS NULL";
/// Their last steps, oldest first. What was said and what came of a command stay where they are.
const STEPS: &CStr = c"
SELECT i.run_id, i.type, substr(json_extract(i.payload_json, '$.input'), 1, 600), json_extract(i.payload_json, '$.toolName'),
  json_extract(i.payload_json, '$.fileName'), strftime('%s', json_extract(i.payload_json, '$.startedAt')), strftime('%s', json_extract(i.payload_json, '$.completedAt'))
FROM orchestration_v2_projection_runs r JOIN orchestration_v2_projection_threads t ON t.thread_id = r.thread_id
JOIN orchestration_v2_projection_turn_items i ON i.run_id = r.run_id
WHERE r.status IN ('preparing', 'starting', 'running', 'waiting')
  AND t.updated_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-' || ?1 || ' days') AND t.archived_at IS NULL AND t.deleted_at IS NULL
  AND i.type IN ('command_execution', 'file_change', 'file_search', 'web_search', 'dynamic_tool', 'subagent')
  AND i.ordinal > (SELECT max(m.ordinal) - 16 FROM orchestration_v2_projection_turn_items m WHERE m.run_id = r.run_id)
ORDER BY i.run_id, i.ordinal";

fn work(db: &Db) -> HashMap<String, Work> {
    let mut all = HashMap::new();
    for v in db.rows(RUNS, 2).unwrap_or_default() {
        let n = |i: usize| v[i].parse::<i64>().unwrap_or(0);
        all.insert(v[0].clone(), Work { since: n(1), steps: vec![], commands: n(2) as u32, files: n(3) as u32 });
    }
    if all.is_empty() {
        return all;
    }
    for v in db.rows(STEPS, 2).unwrap_or_default() {
        let (Some(w), Ok(from)) = (all.get_mut(&v[0]), v[5].parse()) else { continue };
        let (doing, what) = match v[1].as_str() {
            "command_execution" => (Doing::Command, brief(&v[2])),
            "file_change" => (Doing::Change, file_name(&v[4])),
            "file_search" => (Doing::Search, String::new()),
            "web_search" => (Doing::Web, String::new()),
            _ => match tool(&v[3]) {
                Doing::Tool => (Doing::Tool, tool_name(&v[3])),
                known => (known, String::new()),
            },
        };
        w.steps.push(Step { doing, what, from, to: v[6].parse().ok() });
    }
    for w in all.values_mut() {
        w.steps = last(std::mem::take(&mut w.steps));
    }
    all
}

/// `None` when there is no such database, or one of a version this does not understand.
pub fn read(root: &Path) -> Option<Vec<Row>> {
    let db = Db::open(&database(root))?;
    let rows = db.rows(THREADS, 2)?;
    let mut work = work(&db);
    let row = |v: Vec<String>| {
        let [id, title, project, parent, run, status, queued, request, background] = <[String; 9]>::try_from(v).ok()?;
        Some(Row { id, title, project, parent, status, queued: queued == "1", request, background, work: work.remove(&run).unwrap_or_default(), run })
    };
    rows.into_iter().map(row).collect()
}

/// The address that shows a thread in T3 Code.
pub fn link(root: &Path, thread: &str) -> Option<String> {
    let env = std::fs::read_to_string(root.join(r"userdata\environment-id")).ok()?;
    let e = smooth_core::search::encode;
    Some(format!("t3code://threads/{}/{}", e(env.trim()), e(thread)))
}
