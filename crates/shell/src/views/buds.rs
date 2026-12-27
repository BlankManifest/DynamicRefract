//! Headphones in the pill, grown: each part with what is left in it.
use crate::state::*;
use crate::ui::{g, Kind, Ui};
use smooth_core::buds::{look, name, single, Level};
use smooth_core::color::Color;
use smooth_core::i18n::{percent, span, tr};
use smooth_core::{rect, Rect};
use smooth_platform::buds::Headset;

struct Part {
    label: &'static str,
    level: Option<Level>,
    worn: bool,
}
fn parts(h: &Headset) -> Vec<Part> {
    match &h.buds {
        Some(b) if !h.model.is_some_and(single) => {
            vec![Part { label: tr("Left"), level: b.left, worn: b.worn[0] }, Part { label: tr("Right"), level: b.right, worn: b.worn[1] }, Part { label: tr("Case"), level: b.case, worn: false }]
        }
        _ => vec![Part { label: tr("Battery"), level: h.percent().map(|percent| Level { percent, charging: false }), worn: false }],
    }
}
/// Small pictures of the parts, for where there is no room for words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Left,
    Right,
    Case,
}
impl Mark {
    pub fn width(self) -> f32 {
        if self == Mark::Case {
            23.0
        } else {
            14.0
        }
    }
    /// A picture of the very model, or a drawing for others.
    pub fn draw(self, ui: &Ui, model: Option<u16>, r: Rect, col: Color, there: f32) {
        let p = &ui.p;
        let side = match self {
            Mark::Left => "l",
            Mark::Right => "r",
            Mark::Case => "c",
        };
        let col = col.alpha(there);
        let picture = model.and_then(look).and_then(|m| ui.st.icon(&format!("{}{m}-{side}", crate::icons::PODS)));
        if let Some(b) = picture {
            return p.image_fit(&b, r.center(r.w, if self == Mark::Case { 17.0 } else { 20.0 }), there);
        }
        if self == Mark::Case {
            let q = r.center(16.0, 12.5);
            p.stroke(q, 4.2, 1.4, col);
            // The lid, and the light under it.
            p.fill(rect(q.x + 1.0, q.y + 4.2, q.w - 2.0, 1.2), 0.0, col);
            return p.circle(q.cx(), q.y + 8.2, 0.9, col);
        }
        // The stem is on the inside, the head leans out towards the ear.
        let q = r.center(8.0, 15.0);
        let (head, stem) = if self == Mark::Left { (q.x + 3.6, q.right() - 2.9) } else { (q.right() - 3.6, q.x + 0.1) };
        p.fill(rect(head - 3.6, q.y, 7.2, 7.6), 3.6, col);
        p.fill(rect(stem, q.y + 2.6, 2.8, 12.2), 1.4, col);
    }
}
/// What is known, and of which part.
pub fn levels(h: &Headset) -> Vec<(Option<Mark>, Level)> {
    let all = parts(h);
    let several = all.len() > 1;
    all.iter().zip([Mark::Left, Mark::Right, Mark::Case]).filter_map(|(p, m)| Some((several.then_some(m), p.level?))).collect()
}
pub fn color(ui: &Ui, percent: u8) -> Color {
    if percent <= 20 {
        ui.c.bad
    } else {
        ui.c.good
    }
}
/// A word of warning, and which of the two it is about.
pub fn low(h: &Headset) -> String {
    let which = h.buds.as_ref().and_then(|b| b.emptier()).map(|left| if left { tr("Left") } else { tr("Right") });
    match (which, h.percent()) {
        (Some(w), Some(p)) => format!("{} · {w} {}", tr("Battery low"), percent(p)),
        _ => tr("Battery low").into(),
    }
}
/// The way to hear something in them, when the sound goes elsewhere.
fn elsewhere(st: &State, h: &Headset) -> Option<String> {
    let s = &st.sound;
    if s.devices.iter().any(|d| d.id == s.device && d.headphones) {
        return None;
    }
    let mut ears = s.devices.iter().filter(|d| d.headphones);
    ears.clone().find(|d| !h.name.is_empty() && d.name.contains(&h.name)).or_else(|| ears.next().filter(|_| ears.next().is_none())).map(|d| d.id.clone())
}
/// For those who cannot see the rings.
pub fn words(h: &Headset) -> String {
    let all: Vec<_> = parts(h).iter().filter_map(|p| Some(format!("{} {}", p.label, percent(p.level?.percent)))).collect();
    format!("{}: {}", h.name, if all.is_empty() { tr("Connected").into() } else { all.join(", ") })
}

pub fn size(st: &State) -> (f32, f32) {
    let known = st.buds.as_ref().is_some_and(|h| h.percent().is_some() || h.buds.is_some());
    (380.0, if known { 250.0 } else { 134.0 })
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(h) = &st.buds else { return };
    let mut a = ui.p.area().inset(20.0, 18.0);
    let mut head = a.cut_top(44.0);
    let face = head.cut_left(44.0);
    ui.p.circle(face.cx(), face.cy(), 22.0, c.accent.alpha(0.24));
    let picture = |part: &str| h.model.and_then(look).and_then(|m| ui.st.icon(&format!("{}{m}{part}", crate::icons::PODS)));
    match (picture("-l"), picture("-r")) {
        (Some(a), Some(b)) => {
            ui.p.image_fit(&a, rect(face.x + 6.0, face.y + 9.0, 16.0, 26.0), 1.0);
            ui.p.image_fit(&b, rect(face.x + 22.0, face.y + 9.0, 16.0, 26.0), 1.0);
        }
        _ => match h.model.filter(|m| look(*m) == Some("max")).and_then(|_| picture("")) {
            Some(b) => ui.p.image_fit(&b, face.center(30.0, 32.0), 1.0),
            None => ui.p.icon(g::HEADPHONES, face, 20.0, c.accent),
        },
    }
    head.cut_left(13.0);
    ui.text(&h.name, rect(head.x, head.y + 2.0, head.w, 22.0), 15.0, 600, c.text);
    let kind = h.model.and_then(name).filter(|n| *n != h.name).map(str::to_string);
    let time = st.buds_left.filter(|s| *s >= 300).map(|s| tr("about {} left").replace("{}", &span(s / 300 * 300)));
    let sub: Vec<_> = [Some(tr("Connected").to_string()), kind, time].into_iter().flatten().collect();
    ui.text(&sub.join(" · "), rect(head.x, head.y + 23.0, head.w, 18.0), 12.0, 400, c.dim);
    let mut foot = a.cut_bottom(36.0);
    if let Some(id) = elsewhere(st, h) {
        let left = foot.cut_left((foot.w - 8.0) / 2.0);
        foot.cut_left(8.0);
        ui.button(left, None, tr("Play sound here"), Kind::Primary, Act::Output(id));
    }
    ui.button(foot, None, if st.calling == Some(h.container) { tr("One moment…") } else { tr("Disconnect") }, Kind::Normal, Act::Headset(h.container, false));
    a.cut_top(14.0);
    a.cut_bottom(14.0);
    if a.h < 60.0 {
        return;
    }
    let all = parts(h);
    for (r, p) in a.columns(all.len(), 8.0).into_iter().zip(all) {
        let (x, y) = (r.cx(), r.y + 31.0);
        ui.p.ring(x, y, 27.0, 5.0, p.level.map_or(0.0, |l| l.percent as f32 / 100.0), p.level.map_or(c.track, |l| color(ui, l.percent)), c.track);
        let inside = rect(x - 27.0, y - 27.0, 54.0, 54.0);
        match p.level {
            Some(l) => ui.center(&l.percent.to_string(), inside, 16.0, 600, c.text),
            None => ui.center("–", inside, 16.0, 600, c.dim),
        }
        ui.center(p.label, rect(r.x, r.y + 64.0, r.w, 18.0), 12.5, 600, c.text);
        let sub = match p.level {
            Some(l) if l.charging => tr("Charging"),
            _ if p.worn => tr("In ear"),
            _ => "",
        };
        ui.center(sub, rect(r.x, r.y + 82.0, r.w, 16.0), 11.0, 400, c.dim);
    }
}
