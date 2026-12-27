//! What goes on at the moment: side by side in the pill, as bubbles beside it, and an agent with all of its steps.
use super::bar::{doing, music_color, spaced, Flow, PILL_H};
use crate::state::*;
use crate::ui::{bytes, g, Kind, Ui};
use smooth_compose::painter::Shared;
use smooth_core::agents::{Agent, Doing, Maker, Step};
use smooth_core::asks::{Answer, Ask, Way, Wish};
use smooth_core::color::Color;
use smooth_core::date::countdown;
use smooth_core::i18n::{percent, plural, span, tr};
use smooth_core::progress::{left, Kind as Sort, Work};
use smooth_core::{rect, Rect};

fn step(s: &Step) -> String {
    let with = |all: &'static str, none: &'static str| if s.what.is_empty() { none.to_string() } else { all.replace("{}", &s.what) };
    match s.doing {
        Doing::Command => with(tr("Runs {}"), tr("Runs a command")),
        Doing::Change => with(tr("Changes {}"), tr("Changes a file")),
        Doing::Read => with(tr("Reads {}"), tr("Reads a file")),
        Doing::Tool => with(tr("Uses {}"), tr("Uses a tool")),
        Doing::Search => tr("Looks through files").into(),
        Doing::Web => tr("Searches the web").into(),
    }
}
/// What an agent is at, in one line.
pub fn at(a: &Agent) -> String {
    match a.work.steps.last() {
        _ if a.phase.waits() => doing(a.phase).into(),
        Some(s) if s.to.is_none() => step(s),
        Some(_) => tr("Thinking").into(),
        None => doing(a.phase).into(),
    }
}
pub fn maker(a: &Agent) -> &'static str {
    match a.maker {
        Maker::T3 => "T3 Code",
        Maker::Claude(_) => "Claude",
    }
}
pub fn face(ui: &mut Ui, a: &Agent, r: Rect) {
    match ui.st.app_of(a) {
        Some(app) => ui.picture(&IconRef::App(app.id.clone()), r),
        None => ui.p.icon(g::CODE, r, r.h * 0.6, ui.c.dim),
    }
}
/// What it is, and how far it has got.
pub fn work(w: &Work) -> (String, String) {
    let title = match w.kind {
        Sort::Copy => tr("File transfer").into(),
        _ if w.title.is_empty() => tr("Download").into(),
        _ => w.title.clone(),
    };
    let sub = match (w.over, w.kind, w.done) {
        (Some(true), ..) => tr("Finished").into(),
        (Some(false), ..) => tr("Stopped by an error").into(),
        (_, Sort::Build, _) => countdown(w.seconds),
        (_, _, Some(d)) => {
            let time = left(w).map(|s| tr("{} left").replace("{}", &span(if s < 60 { s } else { (s + 59) / 60 * 60 })));
            [Some(percent((d * 100.0) as u8)), time].into_iter().flatten().collect::<Vec<_>>().join(" · ")
        }
        (_, Sort::Download, None) => bytes(w.size),
        _ => tr("At work").into(),
    };
    (title, sub)
}
/// A ring that fills up. What nobody knows the end of has a part of one.
pub fn progress(ui: &mut Ui, w: &Work, r: Rect, size: f32) {
    let c = ui.c;
    let (part, col, sign) = match w.over {
        Some(true) => (1.0, c.good, g::CHECK),
        Some(false) => (1.0, c.bad, g::CLOSE),
        None => {
            let sign = match w.kind {
                Sort::Copy => g::COPY,
                Sort::Download => g::DOWNLOAD,
                Sort::Build => g::BOLT,
            };
            (w.done.unwrap_or(if w.kind == Sort::Build { 1.0 } else { 0.25 }), c.accent, sign)
        }
    };
    ui.p.ring(r.cx(), r.cy(), size, 3.0, part, if w.done.is_none() && w.over.is_none() { col.alpha(0.55) } else { col }, c.track);
    ui.p.icon(sign, r, size * 0.95, if w.over.is_some() { col } else { c.dim });
}
fn until(st: &State, start: i64) -> String {
    let min = (start - st.now + 59) / 60;
    if min > 0 {
        tr("in {}").replace("{}", &format!("{min} {}", tr("min")))
    } else {
        tr("now").into()
    }
}

/// For the tip that explains it, and for those who cannot see it.
pub fn words(st: &State, id: &LiveId) -> String {
    match id {
        LiveId::Agent(id) => st.agent(id).map_or(String::new(), |a| format!("{}: {}", a.title, at(a))),
        LiveId::Media => st.track.as_ref().map_or(String::new(), |t| [t.title.as_str(), t.artist.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" – ")),
        LiveId::Timer => st.timer.as_ref().map_or(String::new(), |t| format!("{}: {}", if t.focus { tr("Focus") } else { tr("Timer") }, countdown(t.left().as_secs_f32().ceil() as i64))),
        LiveId::Work(id) => st.work(id).map_or(String::new(), |w| {
            let (title, sub) = work(w);
            let speed = if w.speed > 0 && w.over.is_none() { format!(" · {}{}", bytes(w.speed), tr("/s")) } else { String::new() };
            format!("{title}: {sub}{speed}")
        }),
        LiveId::Event => st.next_event().map_or(String::new(), |e| format!("{}, {}", e.title, until(st, e.start))),
        LiveId::Mic => {
            let who: Vec<_> = st.in_use.microphone.iter().map(|m| st.app_name(m)).collect();
            let what = if st.sound.deaf { tr("Click to be heard again") } else { tr("Click to mute") };
            format!("{} · {what}", tr("{} is listening").replace("{}", &who.join(", ")))
        }
        LiveId::Code => st.code.as_ref().map_or(String::new(), |c| format!("{}: {}", tr("Copy"), spaced(&c.digits))),
    }
}

/// One of two in the pill.
pub fn segment(f: &mut Flow, st: &State, id: &LiveId) {
    let (c, from) = (f.c, f.x);
    let (mut wave, mut door) = (None, None);
    let two = |f: &mut Flow, a: &str, b: &str, col: Color| {
        let w = f.sh.measure(a, 13.0, 600, None).0.max(f.sh.measure(b, 11.5, 400, None).0).ceil() + 2.0;
        f.add(w.clamp(48.0, 156.0), |ui, r| {
            ui.text(a, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
            ui.text(b, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, col);
        });
    };
    f.gap(8.0);
    match id {
        LiveId::Agent(id) => {
            let Some(a) = st.agent(id) else { return };
            f.gap(2.0);
            f.add(26.0, |ui, r| face(ui, a, r.center(24.0, 24.0)));
            f.gap(9.0);
            two(f, &a.title, &at(a), if a.phase.waits() { c.warn } else { c.dim });
        }
        LiveId::Media => {
            let Some(t) = &st.track else { return };
            f.add(30.0, |ui, r| cover(ui, r.center(30.0, 30.0), 9.0));
            f.gap(9.0);
            two(f, &t.title, &t.artist, c.dim);
            f.gap(10.0);
            f.add(24.0, |ui, r| {
                ui.out.wave = Some((r.center(24.0, 18.0), music_color(st)));
                wave = Some(r);
            });
        }
        LiveId::Timer => {
            let Some(t) = &st.timer else { return };
            f.add(28.0, |ui, r| timer(ui, r, 12.0));
            f.gap(9.0);
            f.sized(&countdown(t.left().as_secs_f32().ceil() as i64), &countdown(t.total), 14.0, 600, c.text);
        }
        LiveId::Work(id) => {
            let Some(w) = st.work(id) else { return };
            let (title, sub) = work(w);
            f.add(28.0, |ui, r| progress(ui, w, r, 12.0));
            f.gap(9.0);
            two(f, &title, &sub, c.dim);
        }
        LiveId::Event => {
            let Some(e) = st.next_event() else { return };
            f.gap(4.0);
            f.icon(g::CALENDAR, 16.0, c.accent);
            f.gap(9.0);
            two(f, e.title, &until(st, e.start), if e.start <= st.now { c.warn } else { c.dim });
            if let Some(link) = e.door(st.now) {
                f.gap(10.0);
                door = Some((join(f), link.to_string()));
            }
        }
        LiveId::Code | LiveId::Mic => {}
    }
    f.gap(14.0);
    let r = rect(from, 0.0, f.x - from, f.h);
    if let Some(ui) = &mut f.ui {
        ui.spot(r, &words(st, id), r.h / 2.0, Act::Live(id.clone()));
        if let Some(r) = wave {
            pause(ui, r);
        }
        if let Some((r, link)) = door {
            ui.spot(r, tr("Join"), 14.0, Act::Join(link));
        }
    }
}
/// The look of the button that leads to a call. What it does goes on top of everything else.
pub fn join(f: &mut Flow) -> Rect {
    let c = f.c;
    let w = f.sh.measure(tr("Join"), 13.0, 600, None).0.ceil() + 28.0;
    let r = rect(f.x, f.h / 2.0 - 14.0, w, 28.0);
    f.add(w, |ui, _| {
        ui.p.fill(r, 14.0, c.accent);
        ui.center(tr("Join"), r, 13.0, 600, c.on_accent);
    });
    r
}
/// The dancing lines stop and start the music.
pub fn pause(ui: &mut Ui, r: Rect) {
    let playing = ui.st.track.as_ref().is_some_and(|t| t.playing);
    let label = if playing { tr("Pause") } else { tr("Play") };
    let s = ui.spot(r.center(r.w + 14.0, 34.0), label, 12.0, Act::Media(smooth_platform::media::Cmd::Toggle));
    s.tip = Some(label.into());
}
pub fn line(f: &mut Flow) {
    let c = f.c;
    f.add(1.0, |ui, r| ui.p.fill(rect(r.x, 11.0, 1.0, r.h - 22.0), 0.0, c.line));
}
fn cover(ui: &mut Ui, r: Rect, round: f32) {
    let st = ui.st;
    match (&st.cover, &st.track) {
        (Some(k), _) => ui.p.image(&k.1, r, round, 1.0),
        (None, Some(t)) => ui.picture(&super::home::player_icon(st, &t.app), r),
        _ => {}
    }
}
fn timer(ui: &mut Ui, r: Rect, size: f32) {
    let Some(t) = &ui.st.timer else { return };
    let c = ui.c;
    ui.p.ring(r.cx(), r.cy(), size, 3.0, t.left().as_secs_f32() / t.total.max(1) as f32, c.accent, c.track);
    ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, size, c.dim);
}

/// One beside the pill.
pub fn bubble(f: &mut Flow, st: &State, k: u8) {
    let c = f.c;
    f.add(PILL_H, |ui, r| match st.bubbles().get(k as usize) {
        Some(LiveId::Agent(id)) => {
            let Some(a) = st.agent(id) else { return };
            let col = if a.phase.waits() { c.warn } else { c.accent.alpha(0.55) };
            ui.p.ring(r.cx(), r.cy(), 17.0, 2.0, 1.0, col, c.track);
            face(ui, a, r.center(20.0, 20.0));
        }
        Some(LiveId::Media) => {
            let q = r.center(32.0, 32.0);
            cover(ui, q, 16.0);
            if st.track.as_ref().is_some_and(|t| !t.playing) {
                // Dark on any cover, so the sign on it can be read.
                ui.p.fill(q, 16.0, Color::BLACK.alpha(0.5));
                ui.p.icon(g::PAUSE, q, 12.0, Color::WHITE);
            }
        }
        Some(LiveId::Timer) => timer(ui, r, 15.0),
        Some(LiveId::Work(id)) => {
            let Some(w) = st.work(id) else { return };
            progress(ui, w, r, 15.0);
        }
        Some(LiveId::Mic) => {
            let (sign, col) = if st.sound.deaf { (g::MIC_OFF, c.bad) } else { (g::MIC, c.warn) };
            ui.p.fill(r.center(32.0, 32.0), 16.0, col.alpha(0.18));
            ui.p.icon(sign, r, 16.0, col);
        }
        Some(LiveId::Event) => ui.p.icon(g::CALENDAR, r, 17.0, c.accent),
        Some(LiveId::Code) => ui.p.icon(g::KEY, r, 16.0, c.accent),
        None => {}
    });
}

const W: f32 = 400.0;
/// What is left of that for what is asked.
const ASK_W: f32 = W - 40.0;
fn wish(w: &Wish) -> String {
    match w {
        Wish::Run => tr("Wants to run this").into(),
        Wish::Change => tr("Wants to change this file").into(),
        Wish::Read => tr("Wants to read this").into(),
        Wish::Web => tr("Wants to open this").into(),
        Wish::Use(t) if t.is_empty() => tr("Wants to use a tool").into(),
        Wish::Use(t) => tr("Wants to use {}").replace("{}", t),
    }
}
fn choice_h(k: &Ask) -> f32 {
    if k.choices.iter().any(|c| !c.sub.is_empty()) {
        48.0
    } else {
        36.0
    }
}
/// How high the words are, and all of it.
fn ask_size(sh: &Shared, k: &Ask) -> (f32, f32) {
    let text = |w: f32, size: f32| if k.text.is_empty() { 0.0 } else { sh.measure(&k.text, size, 400, Some(w)).1.ceil() };
    if k.wish.is_some() {
        let h = text(ASK_W - 28.0, 13.0);
        (h, 14.0 + 20.0 + if h > 0.0 { 6.0 + h + 20.0 } else { 0.0 } + 50.0)
    } else {
        let h = text(ASK_W, 14.0);
        (h, 14.0 + h + 10.0 + k.choices.len() as f32 * (choice_h(k) + 6.0) + if k.way == Way::Open { 50.0 } else { 0.0 })
    }
}
/// What it asks, all of it, and the ways to answer.
fn ask(ui: &mut Ui, a: &Agent, k: &Ask, mut r: Rect) {
    let c = ui.c;
    let (h, _) = ask_size(ui.p.shared(), k);
    let busy = ui.st.answers(&k.id);
    let here = k.way != Way::Open;
    let say = |x: Answer| if busy { Act::None } else { Act::Answer(a.id.clone(), k.id.clone(), x) };
    r.cut_top(14.0);
    if let Some(w) = &k.wish {
        ui.text(&wish(w), r.cut_top(20.0), 12.5, 600, c.warn);
        if h > 0.0 {
            r.cut_top(6.0);
            let q = r.cut_top(h + 20.0);
            ui.p.fill(q, 12.0, c.card);
            ui.para(&k.text, rect(q.x + 14.0, q.y + 10.0, q.w - 28.0, h), 13.0, c.text);
        }
    } else {
        ui.para(&k.text, r.cut_top(h), 14.0, c.text);
        r.cut_top(10.0);
        let row = choice_h(k);
        for o in &k.choices {
            let q = r.cut_top(row);
            r.cut_top(6.0);
            ui.p.fill(q, 12.0, if here { c.track } else { c.card });
            let col = if busy || !here { c.dim } else { c.text };
            let line = if o.sub.is_empty() { q } else { rect(q.x, q.y + 6.0, q.w, 18.0) };
            ui.text(&o.label, line.inset(14.0, 0.0), 13.0, 600, col);
            if !o.sub.is_empty() {
                ui.text(&o.sub, rect(q.x + 14.0, q.y + 25.0, q.w - 28.0, 16.0), 11.5, 400, c.dim);
            }
            if here {
                let s = ui.spot(q, &o.label, 12.0, say(Answer::Pick(o.label.clone())));
                s.detail.clone_from(&o.sub);
            }
        }
        if here {
            return;
        }
    }
    let mut foot = r.cut_bottom(36.0);
    if busy {
        return ui.text(tr("One moment…"), foot, 13.0, 600, c.dim);
    }
    let mut put = |ui: &mut Ui, label: &str, kind, act| {
        let w = (ui.p.measure(label, 13.0, 600) + 36.0).max(84.0);
        ui.button(foot.cut_right(w), None, label, kind, act);
        foot.cut_right(8.0);
    };
    if here {
        put(ui, tr("Allow"), Kind::Primary, say(Answer::Allow));
        put(ui, tr("Deny"), Kind::Normal, say(Answer::Deny));
        put(ui, tr("Open"), Kind::Quiet, Act::Agent(a.id.clone()));
    } else {
        put(ui, tr("Open"), Kind::Primary, Act::Agent(a.id.clone()));
        ui.text(doing(a.phase), foot, 13.0, 600, c.warn);
    }
}

const ROW: f32 = 26.0;
pub fn size(st: &State, sh: &Shared, id: &str) -> (f32, f32) {
    let Some(a) = st.agent(id) else { return (W, 84.0) };
    if let Some(k) = &a.ask {
        return (W, 40.0 + 44.0 + ask_size(sh, k).1);
    }
    let steps = if a.work.steps.is_empty() { 0.0 } else { 12.0 + ROW * a.work.steps.len() as f32 };
    let sums = if a.work.commands + a.work.files > 0 { 30.0 } else { 0.0 };
    (W, 40.0 + 44.0 + steps + sums + if a.phase.waits() { 50.0 } else { 0.0 })
}
pub fn draw(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let Some(a) = st.agent(id) else { return };
    let all = ui.p.area();
    let s = ui.spot(all, &a.title, 28.0, Act::Agent(a.id.clone()));
    (s.glow, s.detail) = (None, at(a));
    let mut r = all.inset(20.0, 20.0);
    let mut head = r.cut_top(44.0);
    face(ui, a, head.cut_left(38.0).center(36.0, 36.0));
    head.cut_left(12.0);
    let now = smooth_platform::util::now();
    if a.work.since > 0 {
        ui.right(&countdown(now - a.work.since), rect(head.right() - 70.0, head.y + 2.0, 70.0, 20.0), 13.0, 600, c.text);
    }
    ui.text(&a.title, rect(head.x, head.y + 2.0, head.w - 74.0, 20.0), 14.5, 600, c.text);
    let sub: Vec<_> = [maker(a), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect();
    ui.text(&sub.join(" · "), rect(head.x, head.y + 23.0, head.w, 18.0), 12.0, 400, c.dim);
    if let Some(k) = &a.ask {
        return ask(ui, a, k, r);
    }
    if a.phase.waits() {
        let mut foot = r.cut_bottom(36.0);
        r.cut_bottom(14.0);
        let label = tr("Open");
        let w = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(foot.cut_right(w), None, label, Kind::Primary, Act::Agent(a.id.clone()));
        ui.text(doing(a.phase), foot, 13.0, 600, c.warn);
    }
    if a.work.commands + a.work.files > 0 {
        let sums = r.cut_bottom(30.0);
        ui.p.fill(rect(sums.x, sums.y + 5.0, sums.w, 1.0), 0.0, c.line);
        let counts = [(a.work.commands, "command", "commands"), (a.work.files, "file changed", "files changed")];
        let words: Vec<_> = counts.into_iter().filter(|n| n.0 > 0).map(|(n, one, many)| plural(n as u64, one, many)).collect();
        ui.text(&words.join("  ·  "), rect(sums.x, sums.y + 12.0, sums.w, 18.0), 12.0, 400, c.dim);
    }
    if a.work.steps.is_empty() {
        return;
    }
    r.cut_top(12.0);
    for s in &a.work.steps {
        let q = r.cut_top(ROW);
        let on = s.to.is_none() && !a.phase.waits();
        let mark = rect(q.x, q.y, 38.0, q.h);
        if on {
            ui.p.circle(mark.cx(), mark.cy(), 4.0, c.accent);
        } else {
            ui.p.icon(g::CHECK, mark, 12.0, c.dim);
        }
        ui.text(&step(s), rect(q.x + 50.0, q.y, q.w - 110.0, q.h), 13.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.right(&countdown(s.to.unwrap_or(now) - s.from), rect(q.right() - 56.0, q.y, 56.0, q.h), 12.0, 400, c.dim);
    }
}
