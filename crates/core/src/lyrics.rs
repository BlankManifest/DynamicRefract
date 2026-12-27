//! The words of a song, each line with its time. They come from lrclib.net, in the format of LRC files.
use crate::search::encode;

/// Longer than any song, but an answer from the internet can say anything.
const LINES: usize = 2000;
const WIDE: usize = 200;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics(Vec<(f64, String)>);

impl Lyrics {
    /// `[01:02.50] Words`. A line can have several times; without one it is no line of the song.
    pub fn read(t: &str) -> Option<Lyrics> {
        let mut v = vec![];
        for line in t.lines() {
            let (mut rest, mut times) = (line.trim(), vec![]);
            while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
                let Some(t) = time(tag) else { break };
                times.push(t);
                rest = after.trim_start();
            }
            let words: String = rest.trim().chars().take(WIDE).collect();
            v.extend(times.into_iter().map(|t| (t, words.clone())));
            if v.len() > LINES {
                return None;
            }
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.iter().any(|l| !l.1.is_empty()).then_some(Lyrics(v))
    }
    fn index(&self, at: f64) -> usize {
        self.0.partition_point(|l| l.0 <= at)
    }
    /// What is being sung, and what comes after it. Nothing while only the instruments play.
    pub fn at(&self, at: f64) -> (Option<&str>, Option<&str>) {
        let i = self.index(at);
        let words = |l: &(f64, String)| !l.1.is_empty();
        let now = i.checked_sub(1).map(|i| &self.0[i]).filter(|l| words(l));
        (now.map(|l| l.1.as_str()), self.0[i..].iter().find(|l| words(l)).map(|l| l.1.as_str()))
    }
    /// When the next line begins.
    pub fn next(&self, at: f64) -> Option<f64> {
        self.0.get(self.index(at)).map(|l| l.0)
    }
}

/// `01:02.50`
fn time(t: &str) -> Option<f64> {
    let (m, s) = t.split_once(':')?;
    let (m, s) = (m.trim().parse::<u32>().ok()?, s.trim().replace(':', ".").parse::<f64>().ok()?);
    (m < 1000 && (0.0..60.0).contains(&s)).then_some(m as f64 * 60.0 + s)
}

/// Where to ask: first for this very song, then for any that is called the same.
pub fn addresses(title: &str, artist: &str, seconds: f64) -> [String; 2] {
    let what = format!("artist_name={}&track_name={}", encode(artist), encode(title));
    [format!("https://lrclib.net/api/get?{what}&duration={}", seconds.round() as i64), format!("https://lrclib.net/api/search?{what}")]
}
/// An answer from there: one song, or a list of them. One of another length has other times.
pub fn answer(json: &str, seconds: f64) -> Option<Lyrics> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let read = |s: &serde_json::Value| {
        let near = s["duration"].as_f64().is_none_or(|d| (d - seconds).abs() <= 3.0);
        s["syncedLyrics"].as_str().filter(|_| near).and_then(Lyrics::read)
    };
    match &v {
        serde_json::Value::Array(all) => all.iter().find_map(read),
        one => read(one),
    }
}
/// Is it worth asking? What a browser plays is mostly no song, and is nobody's business.
pub fn song(app: &str, title: &str, artist: &str, seconds: f64) -> bool {
    const BROWSERS: [&str; 10] = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc.exe", "thebrowser", "zen", "308046b0af4a39cb"];
    let app = app.to_lowercase();
    !title.is_empty() && !artist.is_empty() && (30.0..1200.0).contains(&seconds) && !BROWSERS.iter().any(|b| app.contains(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SONG: &str = "[ar: Nobody]\n[00:05.00] One\n[00:09.50] \n[00:12.00][01:00.25] Two, again\nno time\n";
    #[test]
    fn follows_the_song() {
        let l = Lyrics::read(SONG).unwrap();
        assert_eq!(l.at(0.0), (None, Some("One")));
        assert_eq!(l.at(5.0), (Some("One"), Some("Two, again")));
        assert_eq!(l.at(10.0), (None, Some("Two, again")));
        assert_eq!(l.at(99.0), (Some("Two, again"), None));
        assert_eq!((l.next(0.0), l.next(5.0), l.next(12.0), l.next(61.0)), (Some(5.0), Some(9.5), Some(60.25), None));
    }
    #[test]
    fn what_makes_no_sense_is_no_song() {
        for t in ["", "words", "[00:01.00]", "[xx:01.00] a", "[00:75.00] a", "[ti: x]", "[", "[]]["] {
            assert_eq!(Lyrics::read(t), None, "{t}");
        }
        assert_eq!(Lyrics::read(&"[00:01.00] a\n".repeat(LINES + 5)), None);
    }
    #[test]
    fn takes_the_one_of_the_same_length() {
        let list = r#"[{"duration":100.0,"syncedLyrics":"[00:01.00] Live"},{"duration":201.0,"syncedLyrics":null},{"duration":201.0,"syncedLyrics":"[00:01.00] This"}]"#;
        assert_eq!(answer(list, 200.0).unwrap().at(2.0).0, Some("This"));
        assert_eq!(answer(r#"{"duration":200,"syncedLyrics":"[00:01.00] A"}"#, 200.0).unwrap().at(2.0).0, Some("A"));
        assert_eq!(answer("[]", 200.0), None);
        assert_eq!(answer("<html>", 200.0), None);
        assert!(addresses("A & B", "Ö", 200.4)[0].ends_with("artist_name=%C3%96&track_name=A%20%26%20B&duration=200"));
    }
    #[test]
    fn asks_only_for_songs() {
        assert!(song("Spotify.exe", "a", "b", 200.0));
        assert!(!song("MSEdge", "a", "b", 200.0) && !song("Spotify.exe", "a", "", 200.0) && !song("Spotify.exe", "a", "b", 0.0));
    }
}
