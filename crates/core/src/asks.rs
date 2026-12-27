//! What an agent asks, and what may be answered without going to it.
//!
//! Only what can be read in full may be allowed from here: a long command, or one with signs in it that nobody sees, is
//! shown as far as it goes, and answered where it was asked.
use crate::agents::{tool, tool_name, Agent, Doing, Maker, Phase};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// How an answer gets to whoever asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    /// Not from here.
    #[default]
    Open,
    /// T3 Code takes it from its command line.
    T3,
    /// Claude Code has asked us, and waits for what we say.
    Hook,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    pub sub: String,
}
/// What it wants to do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Wish {
    Run,
    Change,
    Read,
    Web,
    /// Anything else, by its name.
    Use(String),
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    pub id: String,
    /// The thread or the session it comes from.
    pub from: String,
    pub way: Way,
    /// `None`: it is a question.
    pub wish: Option<Wish>,
    /// The question, the command, or the file.
    pub text: String,
    pub choices: Vec<Choice>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Answer {
    Allow,
    Deny,
    Pick(String),
}
impl Ask {
    /// Is that an answer to it?
    pub fn takes(&self, a: &Answer) -> bool {
        self.way != Way::Open
            && match a {
                Answer::Pick(l) => self.wish.is_none() && self.choices.iter().any(|c| c.label == *l),
                _ => self.wish.is_some(),
            }
    }
}

/// How both sides write it down for the other.
pub fn write<T: Serialize>(v: &T) -> Vec<u8> {
    serde_json::to_vec(v).unwrap_or_default()
}
pub fn parse<T: serde::de::DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_str(text).ok()
}

const LONG: usize = 480;
const LINES: usize = 9;
/// More choices than that do not fit.
pub const CHOICES: usize = 5;

/// What there is room for, and whether that is all of it, in plain sight.
fn clear(text: &str) -> (String, bool) {
    let text = text.trim_end();
    // Signs that take no room, or turn the direction of what follows.
    let hidden = |c: char| {
        c.is_control() && !matches!(c, '\n' | '\t' | '\r')
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
    };
    // A wide gap can push something out of sight.
    let gap = text.contains(&" ".repeat(24)) || text.contains("\t\t\t\t\t\t");
    let whole = text.chars().count() <= LONG && text.lines().count() <= LINES && !text.contains(hidden) && !gap;
    let mut out: String = text.lines().take(LINES).collect::<Vec<_>>().join("\n").chars().filter(|c| !hidden(*c)).take(LONG).collect();
    if !whole {
        out.push('…');
    }
    (out, whole)
}
/// One question out of a list of them. Several, or one with several answers, need more room than there is here.
fn question(id: &str, from: &str, way: Way, all: &Value) -> Option<Ask> {
    let all = all.as_array()?;
    let q = all.first()?;
    let (text, whole) = clear(q["question"].as_str()?);
    let choice = |o: &Value| Some(Choice { label: o["label"].as_str()?.to_string(), sub: o["description"].as_str().unwrap_or("").trim().replace(['\n', '\r'], " ") });
    let choices: Vec<Choice> = q["options"].as_array().into_iter().flatten().filter_map(choice).collect();
    let plain = choices.iter().enumerate().all(|(i, c)| !c.label.trim().is_empty() && !choices[..i].iter().any(|b| b.label.trim() == c.label.trim()));
    let one = all.len() == 1 && q["multiSelect"].as_bool() != Some(true);
    let here = one && whole && plain && (1..=CHOICES).contains(&choices.len());
    Some(Ask { id: id.into(), from: from.into(), way: if here { way } else { Way::Open }, wish: None, text, choices: choices.into_iter().take(CHOICES).collect() })
}

/// What a thread of T3 Code waits for: the kind, and what it has written down about it. `alone`: nothing else waits there.
pub fn t3(id: &str, thread: &str, kind: &str, payload: &str, alone: bool) -> Option<Ask> {
    let v: Value = serde_json::from_str(payload).ok()?;
    if kind == "user_input" {
        // Its command line takes an answer only if there is no doubt what it is for.
        return question(id, thread, if alone { Way::T3 } else { Way::Open }, &v["questions"]);
    }
    let text = |k: &str| v[k].as_str().map(str::trim).filter(|t| !t.is_empty());
    let wish = match v["requestKind"].as_str().unwrap_or(kind) {
        k if k.contains("command") => Wish::Run,
        k if k.contains("read") => Wish::Read,
        k if k.contains("change") || k.contains("write") || k.contains("edit") => Wish::Change,
        _ => Wish::Use(text("appName").unwrap_or("").into()),
    };
    let (text, _) = clear(text("prompt").or(text("reason"))?);
    Some(Ask { id: id.into(), from: thread.into(), way: Way::Open, wish: Some(wish), text, choices: vec![] })
}

/// What Claude Code asks for before it uses a tool, as it tells its hooks.
pub fn hook(id: &str, json: &str) -> Option<Ask> {
    let v: Value = serde_json::from_str(json).ok()?;
    let (from, name, input) = (v["session_id"].as_str()?, v["tool_name"].as_str()?, &v["tool_input"]);
    if v["hook_event_name"].as_str().is_some_and(|e| e != "PermissionRequest") {
        return None;
    }
    if name == "AskUserQuestion" {
        return question(id, from, Way::Hook, &input["questions"]);
    }
    let text = |k: &str| input[k].as_str().unwrap_or("");
    let (wish, what) = match tool(name) {
        Doing::Command => (Wish::Run, text("command").to_string()),
        Doing::Change => (Wish::Change, if text("file_path").is_empty() { text("notebook_path") } else { text("file_path") }.to_string()),
        Doing::Read => (Wish::Read, text("file_path").to_string()),
        Doing::Web if !text("url").is_empty() => (Wish::Web, text("url").to_string()),
        _ => (Wish::Use(tool_name(name)), input.as_object().filter(|o| !o.is_empty()).map_or(String::new(), |_| input.to_string())),
    };
    let (text, whole) = clear(&what);
    // A plan wants to be read, not nodded through.
    let here = whole && name != "ExitPlanMode" && (!text.is_empty() || matches!(wish, Wish::Use(_)));
    Some(Ask { id: id.into(), from: from.into(), way: if here { Way::Hook } else { Way::Open }, wish: Some(wish), text, choices: vec![] })
}
/// The answer in the words Claude Code expects from a hook; `asked` is what it had told.
pub fn reply(asked: &str, a: &Answer) -> Option<String> {
    let v: Value = serde_json::from_str(asked).ok()?;
    let decision = match a {
        Answer::Allow => json!({ "behavior": "allow" }),
        Answer::Deny => json!({ "behavior": "deny", "message": "The user has said no to this." }),
        Answer::Pick(label) => {
            let mut input = v["tool_input"].clone();
            let question = input["questions"][0]["question"].as_str()?.to_string();
            input.as_object_mut()?.insert("answers".into(), json!({ question: label }));
            json!({ "behavior": "allow", "updatedInput": input })
        }
    };
    Some(json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }).to_string())
}

/// Give what Claude Code has asked us to the agent it comes from. A thread of T3 Code can be one of its sessions too:
/// there we can only do more than T3 Code when it is about a permission.
pub fn attach(agents: &mut [Agent], asks: &[Ask]) {
    for a in agents.iter_mut().filter(|a| a.phase.waits()) {
        let claude = matches!(a.maker, Maker::Claude(_));
        let session = if claude { &a.id } else { &a.session };
        // The last one: whatever came before it may have been answered elsewhere.
        let Some(k) = asks.iter().rev().find(|k| !session.is_empty() && k.from == *session && (claude || a.phase == Phase::Approval && k.wish.is_some())) else { continue };
        if claude {
            a.phase = if k.wish.is_some() { Phase::Approval } else { Phase::Question };
        }
        a.ask = Some(k.clone());
    }
}
/// Those whose session is known to have gone on without us.
pub fn stale<'a>(agents: &[Agent], asks: &'a [Ask]) -> Vec<&'a Ask> {
    let goes_on = |k: &Ask| agents.iter().any(|a| (a.id == k.from || a.session == k.from) && !a.phase.waits());
    asks.iter().filter(|k| goes_on(k)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASH: &str = r#"{"session_id":"s","hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"rm -rf node_modules","description":"harmless"}}"#;
    const QUESTION: &str = r#"{"session_id":"s","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Which one?","header":"Way","options":[{"label":"Red","description":"Warm\nand loud"},{"label":"Blue"}],"multiSelect":false}]}}"#;
    #[test]
    fn a_command_is_shown_as_it_is() {
        let a = hook("1", BASH).unwrap();
        assert_eq!((a.way, a.wish.clone(), a.text.as_str(), a.from.as_str()), (Way::Hook, Some(Wish::Run), "rm -rf node_modules", "s"));
        assert!(a.takes(&Answer::Allow) && a.takes(&Answer::Deny) && !a.takes(&Answer::Pick("x".into())));
        assert_eq!(reply(BASH, &Answer::Allow).unwrap(), r#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}"#);
        assert!(reply(BASH, &Answer::Deny).unwrap().contains(r#""behavior":"deny""#));
    }
    #[test]
    fn what_cannot_be_seen_cannot_be_allowed() {
        let with = |c: &str| hook("1", &json!({"session_id":"s","tool_name":"Bash","tool_input":{"command":c}}).to_string()).unwrap();
        assert_eq!(with("ls\npwd").way, Way::Hook);
        for c in ["x".repeat(600), "ls\n".repeat(12), "ls \u{202e}fr- mr".into(), "ls \u{200b}x".into(), format!("ls{}; rm x", " ".repeat(200)), "ls\u{8}x".into(), String::new()] {
            let a = with(&c);
            assert_eq!(a.way, Way::Open, "{c}");
            assert!(!a.takes(&Answer::Allow) && a.text.chars().count() <= LONG + 1);
        }
        let plan = hook("1", r##"{"session_id":"s","tool_name":"ExitPlanMode","tool_input":{"plan":"# All"}}"##).unwrap();
        assert_eq!(plan.way, Way::Open);
    }
    #[test]
    fn other_tools() {
        let wish = |n: &str, i: Value| hook("1", &json!({"session_id":"s","tool_name":n,"tool_input":i}).to_string()).map(|a| (a.wish.unwrap(), a.text, a.way)).unwrap();
        assert_eq!(wish("Edit", json!({"file_path":"C:\\a.rs","old_string":"x"})), (Wish::Change, "C:\\a.rs".into(), Way::Hook));
        assert_eq!(wish("WebFetch", json!({"url":"https://a.b"})), (Wish::Web, "https://a.b".into(), Way::Hook));
        assert_eq!(wish("mcp__x__send_mail", json!({"to":"me"})), (Wish::Use("send mail".into()), r#"{"to":"me"}"#.into(), Way::Hook));
        assert_eq!((hook("1", "{}"), hook("1", ""), hook("1", r#"{"session_id":"s","tool_name":"Bash","hook_event_name":"PreToolUse"}"#)), (None, None, None));
    }
    #[test]
    fn a_question_with_its_answers() {
        let a = hook("1", QUESTION).unwrap();
        assert_eq!((a.way, a.wish.is_none(), a.text.as_str(), a.choices.len(), a.choices[0].sub.as_str()), (Way::Hook, true, "Which one?", 2, "Warm and loud"));
        assert!(a.takes(&Answer::Pick("Blue".into())) && !a.takes(&Answer::Pick("Green".into())) && !a.takes(&Answer::Allow));
        let out: Value = serde_json::from_str(&reply(QUESTION, &Answer::Pick("Blue".into())).unwrap()).unwrap();
        let input = &out["hookSpecificOutput"]["decision"]["updatedInput"];
        assert_eq!((&input["answers"]["Which one?"], input["questions"][0]["options"].as_array().unwrap().len()), (&json!("Blue"), 2));
    }
    #[test]
    fn t3_takes_one_question_with_one_answer() {
        let q = |multi: bool| json!({"question":"Go on?","options":[{"label":"Yes"},{"label":"No"}],"multiSelect":multi});
        let way = |qs: Value, alone| t3("r", "t", "user_input", &json!({"questions":qs}).to_string(), alone).map(|a| a.way);
        assert_eq!(way(json!([q(false)]), true), Some(Way::T3));
        assert_eq!(
            (way(json!([q(false)]), false), way(json!([q(true)]), true), way(json!([q(false), q(false)]), true), way(json!([]), true)),
            (Some(Way::Open), Some(Way::Open), Some(Way::Open), None)
        );
        assert_eq!(way(json!([{"question":"Name?","options":[]}]), true), Some(Way::Open), "nothing to press");
        assert_eq!(way(json!([{"question":"?","options":[{"label":"A"},{"label":"A "}]}]), true), Some(Way::Open), "which of the two?");
        let a = t3("r", "t", "command", r#"{"requestKind":"command","prompt":"npm test"}"#, true).unwrap();
        assert_eq!((a.way, a.wish, a.text.as_str()), (Way::Open, Some(Wish::Run), "npm test"));
        assert_eq!(t3("r", "t", "command", "{}", true), None);
    }
    #[test]
    fn it_reaches_the_agent_it_is_from() {
        let agent = |maker, id: &str, session: &str, phase| Agent { maker, id: id.into(), session: session.into(), phase, ..Default::default() };
        let mut v = vec![
            agent(Maker::Claude(1), "s", "", Phase::Question),
            agent(Maker::T3, "t", "s", Phase::Approval),
            agent(Maker::T3, "u", "s", Phase::Question),
            agent(Maker::T3, "w", "", Phase::Approval),
            agent(Maker::Claude(2), "x", "", Phase::Working),
        ];
        let old = Ask { id: "0".into(), text: "old".into(), ..hook("0", BASH).unwrap() };
        attach(&mut v, &[old, hook("1", BASH).unwrap(), Ask { from: "x".into(), ..hook("2", BASH).unwrap() }]);
        assert_eq!(v.iter().map(|a| a.ask.as_ref().map_or("", |k| &k.id)).collect::<Vec<_>>(), ["1", "1", "", "", ""]);
        assert_eq!(v[0].phase, Phase::Approval);
        let gone = Ask { from: "x".into(), ..hook("2", BASH).unwrap() };
        assert_eq!(stale(&v, &[hook("1", BASH).unwrap(), gone.clone()]), [&gone]);
    }
}
