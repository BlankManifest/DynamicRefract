//! Headphones in the pill, grown: each part with what is left in it.
use crate::state::*;
use crate::ui::{g, Kind, Ui};
use smooth_core::buds::{name, single, Level};
use smooth_core::color::Color;
use smooth_core::i18n::{percent, tr};
use smooth_core::rect;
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
/// What is known, each with the shortest mark that tells it from the others.
pub fn levels(h: &Headset) -> Vec<(String, Level)> {
    let all = parts(h);
    let names: Vec<_> = all.iter().map(|p| p.label).collect();
    let mark = |i: usize| if all.len() == 1 { String::new() } else { initial(&names, i) };
    all.iter().enumerate().filter_map(|(i, p)| Some((mark(i), p.level?))).collect()
}
fn initial(names: &[&str], i: usize) -> String {
    let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
    let n = (1..4).find(|n| names.iter().enumerate().all(|(k, o)| k == i || cut(o, *n) != cut(names[i], *n)));
    cut(names[i], n.unwrap_or(4))
}
pub fn color(ui: &Ui, percent: u8) -> Color {
    if percent <= 20 {
        ui.c.bad
    } else {
        ui.c.good
    }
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
    ui.p.icon(g::HEADPHONES, face, 20.0, c.accent);
    head.cut_left(13.0);
    ui.text(&h.name, rect(head.x, head.y + 2.0, head.w, 22.0), 15.0, 600, c.text);
    let kind = h.model.and_then(name).filter(|n| *n != h.name);
    ui.text(&kind.map_or(tr("Connected").to_string(), |k| format!("{} · {k}", tr("Connected"))), rect(head.x, head.y + 23.0, head.w, 18.0), 12.0, 400, c.dim);
    let foot = a.cut_bottom(36.0);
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

#[cfg(test)]
mod tests {
    use super::initial;
    #[test]
    fn marks_are_short_and_differ() {
        let all = |n: [&str; 3]| [0, 1, 2].map(|i| initial(&n, i));
        assert_eq!(all(["Left", "Right", "Case"]), ["L", "R", "C"]);
        assert_eq!(all(["Sol", "Sağ", "Kutu"]), ["So", "Sa", "K"]);
        assert_eq!(all(["左", "右", "ケース"]), ["左", "右", "ケ"]);
    }
}
