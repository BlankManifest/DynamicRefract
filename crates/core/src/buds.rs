//! What AirPods and their relatives tell everybody around them: how full they are, and whether they are worn.
//!
//! The format is not documented by Apple. It was worked out by OpenPods, AirPodsDesktop and the paper
//! "Discontinued Privacy" (hal-02394619).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub percent: u8,
    pub charging: bool,
}

/// What is known about a pair right now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Buds {
    pub left: Option<Level>,
    pub right: Option<Level>,
    pub case: Option<Level>,
    /// Left, right.
    pub worn: [bool; 2],
}
impl Buds {
    /// The one that is empty first. The case can wait.
    pub fn lowest(&self) -> Option<u8> {
        [self.left, self.right].into_iter().flatten().filter(|l| !l.charging).map(|l| l.percent).min()
    }
    fn worn(&self) -> usize {
        self.worn.iter().filter(|w| **w).count()
    }
}

/// One message out of the air.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub model: u16,
    pub buds: Buds,
}

/// How such a message begins, behind the number of the company.
pub const HEAD: [u8; 2] = [0x07, 0x19];
pub const APPLE: u16 = 76;

pub fn read(b: &[u8]) -> Option<Heard> {
    if b.len() != 27 || b[..2] != HEAD {
        return None;
    }
    let level = |v: u8, charging: bool| (v <= 10).then_some(Level { percent: v * 10, charging });
    let (state, both, rest) = (b[5], b[6], b[7]);
    // It speaks of itself and of the other one, not of left and right.
    let own = level(both & 15, rest & 0x10 != 0);
    let other = level(both >> 4, rest & 0x20 != 0);
    // Whatever is charging sits in its case, even if it says that it is worn.
    let worn = |bit: u8, l: Option<Level>| state & bit != 0 && l.is_some_and(|l| !l.charging);
    let (own, other) = ((own, worn(0x02, own)), (other, worn(0x08, other)));
    let (left, right) = if state & 0x20 != 0 { (own, other) } else { (other, own) };
    Some(Heard { model: u16::from_le_bytes([b[3], b[4]]), buds: Buds { left: left.0, right: right.0, case: level(rest & 15, rest & 0x40 != 0), worn: [left.1, right.1] } })
}

/// One thing with one battery, worn over the ears or around the neck.
pub fn single(model: u16) -> bool {
    matches!(model, 0x200A | 0x201F | 0x202D | 0x2003 | 0x2005 | 0x2006)
}
/// What Windows knows only by the name the user gave it.
pub fn name(model: u16) -> Option<&'static str> {
    Some(match model {
        0x2002 => "AirPods",
        0x200F => "AirPods 2",
        0x2013 => "AirPods 3",
        0x2019 | 0x201B => "AirPods 4",
        0x200E => "AirPods Pro",
        0x2014 | 0x2024 => "AirPods Pro 2",
        0x2027 => "AirPods Pro 3",
        0x200A | 0x201F | 0x202D => "AirPods Max",
        0x2012 => "Beats Fit Pro",
        _ => return None,
    })
}

/// Which pictures show this model best.
pub fn look(model: u16) -> Option<&'static str> {
    Some(match model {
        0x2002 | 0x200F => "2",
        0x2013 => "3",
        0x2019 | 0x201B => "4",
        0x200E => "pro",
        0x2014 | 0x2024 => "pro2",
        0x2027 => "pro3",
        0x200A | 0x201F | 0x202D => "max",
        _ => return None,
    })
}

/// Weaker than this, and it is somebody else's.
const NEAR: i16 = -80;
/// So much louder, and it is more likely the right one.
const LOUDER: i16 = 10;
/// A source that has been silent for so long is no longer to be reckoned with, in seconds.
const SILENT: i64 = 30;

struct Source {
    address: u64,
    loud: i16,
    at: i64,
}
/// Follows one pair among all that can be heard. They change their address now and then, and each of the two may speak.
#[derive(Default)]
pub struct Follow {
    model: u16,
    sources: Vec<Source>,
    /// When left and right were last heard of.
    seen: [i64; 2],
    now: Option<Buds>,
}
impl Follow {
    pub fn new(model: u16) -> Follow {
        Follow { model, ..Default::default() }
    }
    /// What has changed by this message, if it is from the right pair.
    pub fn hear(&mut self, address: u64, loud: i16, h: &Heard, at: i64) -> Option<Buds> {
        if h.model != self.model {
            return None;
        }
        self.sources.retain(|s| at - s.at < SILENT);
        let known = self.sources.iter().position(|s| s.address == address);
        if known.is_none() {
            let loudest = self.sources.iter().map(|s| s.loud).max();
            if loud < NEAR || loudest.is_some_and(|l| loud < l + LOUDER) && self.differs(&h.buds) {
                return None;
            }
            if self.differs(&h.buds) {
                // The one before was a stranger's.
                *self = Follow::new(self.model);
            }
        }
        match known.and_then(|i| self.sources.get_mut(i)) {
            Some(s) => (s.loud, s.at) = (loud, at),
            None => self.sources.push(Source { address, loud, at }),
        }
        let mut next = h.buds.clone();
        if let Some(was) = &self.now {
            // In a closed case they are silent. What was last heard is right for a while.
            for (i, (new, old)) in [(&mut next.left, was.left), (&mut next.right, was.right)].into_iter().enumerate() {
                if new.is_none() && at - self.seen[i] < SILENT {
                    *new = old;
                }
            }
            // The case only speaks through a pair that sits in it.
            next.case = next.case.or(was.case);
        }
        for (i, l) in [h.buds.left, h.buds.right].into_iter().enumerate() {
            if l.is_some() {
                self.seen[i] = at;
            }
        }
        (self.now.as_ref() != Some(&next)).then(|| {
            self.now = Some(next.clone());
            next
        })
    }
    /// Further off than one step of ten percent.
    fn differs(&self, b: &Buds) -> bool {
        let far = |a: Option<Level>, b: Option<Level>| matches!((a, b), (Some(a), Some(b)) if a.percent.abs_diff(b.percent) > 10);
        self.now.as_ref().is_some_and(|n| far(n.left, b.left) || far(n.right, b.right))
    }
}

/// Pause when one is taken out, go on when it is back.
#[derive(Default)]
pub struct Ears {
    paused: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Music {
    Pause,
    Play,
}
impl Ears {
    pub fn change(&mut self, was: Option<&Buds>, now: &Buds, playing: bool) -> Option<Music> {
        // Whoever has started the music again by hand is past that.
        self.paused &= !playing;
        let (a, b) = (was?.worn(), now.worn());
        if b < a && playing {
            self.paused = true;
            return Some(Music::Pause);
        }
        (b > a && std::mem::take(&mut self.paused)).then_some(Music::Play)
    }
}

/// Say it once when it gets low, and again only after it has been charged.
#[derive(Default)]
pub struct Low {
    said: bool,
}
impl Low {
    pub fn change(&mut self, percent: Option<u8>) -> bool {
        match percent {
            Some(p) if p <= 20 => !std::mem::replace(&mut self.said, true),
            Some(p) if p > 30 => {
                self.said = false;
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn message(head: [u8; 11]) -> Vec<u8> {
        let mut v = head.to_vec();
        v.resize(27, 0);
        v
    }
    /// Both were heard on 2026-12-27, seconds apart: ours at -50 dBm, a stranger's at -97.
    const OURS: [u8; 11] = [0x07, 0x19, 0x01, 0x24, 0x20, 0x02, 0xf6, 0x8f, 0x10, 0x00, 0x05];
    const THEIRS: [u8; 11] = [0x07, 0x19, 0x01, 0x14, 0x20, 0x01, 0x44, 0x8f, 0x10, 0x00, 0x08];
    fn full(percent: u8) -> Option<Level> {
        Some(Level { percent, charging: false })
    }
    fn both(l: u8, r: u8) -> Heard {
        Heard { model: 0x2024, buds: Buds { left: full(l), right: full(r), case: None, worn: [true, true] } }
    }

    #[test]
    fn reads_what_was_heard() {
        let h = read(&message(OURS)).unwrap();
        assert_eq!((h.model, name(h.model)), (0x2024, Some("AirPods Pro 2")));
        assert_eq!(h.buds, Buds { left: None, right: full(60), case: None, worn: [false, true] });
        assert_eq!(h.buds.lowest(), Some(60));
        assert_eq!(read(&message(THEIRS)).unwrap().model, 0x2014);
    }
    #[test]
    fn left_right_and_the_case() {
        // From the left one: itself 90 % and worn, the other 80 % and charging in a case with 50 %, which charges too.
        let h = read(&message([7, 0x19, 1, 0x24, 0x20, 0x20 | 0x02 | 0x08, 0x89, 0x40 | 0x20 | 5, 0, 0, 0])).unwrap();
        assert_eq!(h.buds.left, full(90));
        assert_eq!(h.buds.right, Some(Level { percent: 80, charging: true }));
        assert_eq!(h.buds.case, Some(Level { percent: 50, charging: true }));
        assert_eq!(h.buds.worn, [true, false], "what is charging is not worn");
        assert_eq!(h.buds.lowest(), Some(90));
    }
    #[test]
    fn anything_else_is_left_alone() {
        assert_eq!(read(&[]), None);
        assert_eq!(read(&message(OURS)[..26]), None);
        assert_eq!(read(&message([0x10, 5, 1, 0x24, 0x20, 0, 0, 0, 0, 0, 0])), None);
    }
    #[test]
    fn a_stranger_is_not_ours() {
        let mut f = Follow::new(0x2024);
        assert!(f.hear(1, -50, &read(&message(THEIRS)).unwrap(), 0).is_none(), "another model");
        assert!(f.hear(2, -97, &both(40, 40), 0).is_none(), "far away");
        assert!(f.hear(3, -55, &both(90, 80), 0).is_some());
        assert!(f.hear(2, -60, &both(40, 40), 1).is_none(), "near, but quite different");
        assert!(f.hear(3, -95, &both(80, 80), 2).is_some(), "ours, at the other end of the flat");
        // A new address with the same levels is ours too.
        assert!(f.hear(4, -58, &both(80, 80), 3).is_none(), "nothing new");
        assert_eq!(f.hear(4, -58, &both(70, 80), 4).unwrap().left, full(70));
    }
    #[test]
    fn the_louder_one_wins_after_a_wrong_start() {
        let mut f = Follow::new(0x2024);
        f.hear(1, -78, &both(20, 20), 0);
        assert_eq!(f.hear(2, -50, &both(90, 90), 1).unwrap().left, full(90));
        assert!(f.hear(1, -78, &both(20, 20), 2).is_none());
    }
    #[test]
    fn what_falls_silent_is_remembered_for_a_while() {
        let mut f = Follow::new(0x2024);
        let mut h = both(90, 80);
        h.buds.case = full(50);
        f.hear(1, -50, &h, 0);
        let alone = Heard { model: 0x2024, buds: Buds { left: None, right: full(80), case: None, worn: [false, true] } };
        let now = f.hear(1, -50, &alone, 10).unwrap();
        assert_eq!((now.left, now.case, now.worn), (full(90), full(50), [false, true]));
        f.hear(1, -50, &alone, 29);
        let now = f.hear(1, -50, &alone, 31).unwrap();
        assert_eq!((now.left, now.case), (None, full(50)));
    }
    #[test]
    fn music_stops_and_goes_on() {
        let worn = |l, r| Buds { worn: [l, r], ..Default::default() };
        let mut e = Ears::default();
        assert_eq!(e.change(None, &worn(true, true), true), None, "just connected");
        assert_eq!(e.change(Some(&worn(true, true)), &worn(false, true), true), Some(Music::Pause));
        assert_eq!(e.change(Some(&worn(false, true)), &worn(true, true), false), Some(Music::Play));
        // What was not playing does not start.
        assert_eq!(e.change(Some(&worn(true, true)), &worn(false, true), false), None);
        assert_eq!(e.change(Some(&worn(false, true)), &worn(true, true), false), None);
        // Started again by hand with one in: putting the other in changes nothing.
        e.change(Some(&worn(true, true)), &worn(false, true), true);
        assert_eq!(e.change(Some(&worn(false, true)), &worn(true, true), true), None);
    }
    #[test]
    fn low_is_said_once() {
        let mut l = Low::default();
        assert_eq!([Some(30), Some(20), Some(10), None, Some(20), Some(30), Some(20), Some(90), Some(20)].map(|p| l.change(p)), [false, true, false, false, false, false, false, false, true]);
    }
}
