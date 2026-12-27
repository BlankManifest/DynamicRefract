//! What Windows does not tell about a song in Spotify: which playlist it is from, and whether the user likes it.
//! Spotify's web service is asked when the song changes, and at no other time.
use crate::{util, web, Post};
use smooth_core::spotify::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

const API: &str = "https://api.spotify.com/v1/me";
/// So long the browser may take to come back.
const PATIENCE: Duration = Duration::from_secs(180);

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// The Client ID of the user's app.
    Client(String),
    SignIn,
    SignOut,
    /// Another song, or the same one looked at again.
    Song(String),
    Like(bool),
    /// The playlists of the user are wanted.
    Lists,
    /// Put the song in this one.
    Add(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    #[default]
    Off,
    /// The browser is open.
    Asking,
    On,
    /// It did not work out.
    Failed,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub title: String,
    pub liked: Option<bool>,
    pub from: From,
    /// The name of the playlist. Spotify keeps those it makes itself to itself.
    pub list: Option<String>,
    pub cover: Option<String>,
    /// Those that come after it.
    pub next: Vec<Next>,
    /// The playlists it was put in from here, and whether that worked.
    pub added: Vec<(String, bool)>,
    uri: String,
}
impl Song {
    pub fn sample(title: &str, list: &str) -> Song {
        Song { title: title.into(), liked: Some(true), from: From::Playlist(String::new()), list: Some(list.into()), cover: None, next: vec![], added: vec![], uri: String::new() }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spotify {
    pub access: Access,
    pub song: Option<Song>,
    /// The sign-in is from before the queue and the playlists, and does not reach them.
    pub narrow: bool,
    /// Where a song can be put, once anyone has asked.
    pub lists: Option<Vec<List>>,
}

fn file() -> PathBuf {
    util::data_dir().join("spotify.bin")
}
/// Written so that only this user on this computer can read it.
fn seal(b: &[u8], open: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let r = if open {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)
        } else {
            CryptProtectData(&from, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)
        };
        r.ok()?;
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}
fn random() -> Option<String> {
    let mut b = [0u8; 48];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then(|| base64url(&b))
}

/// Answers worth telling apart.
enum No {
    /// The sign-in is not good any more.
    Over,
    /// Perhaps later.
    Now,
}

struct Worker {
    client: String,
    refresh: Option<String>,
    access: Option<(String, Instant)>,
    /// The names of playlists do not change while one listens to them.
    lists: Vec<(String, Option<String>)>,
    out: Spotify,
    post: Post<Spotify>,
}
impl Worker {
    fn tell(&self) {
        (self.post)(self.out.clone());
    }
    fn keep(&mut self, refresh: Option<String>) {
        match refresh.as_ref().and_then(|r| seal(r.as_bytes(), false)) {
            Some(b) => {
                let _ = std::fs::write(file(), b);
            }
            None => {
                let _ = std::fs::remove_file(file());
            }
        }
        self.refresh = refresh;
    }
    fn sign_out(&mut self, access: Access) {
        self.keep(None);
        self.access = None;
        self.lists.clear();
        self.out = Spotify { access, ..Default::default() };
        self.tell();
    }
    fn token(&mut self, body: &str) -> Result<(), No> {
        let (code, text) = web::send("POST", "https://accounts.spotify.com/api/token", "Content-Type: application/x-www-form-urlencoded\r\n", body.as_bytes()).map_err(|_| No::Now)?;
        match token(&text).filter(|_| code == 200) {
            Some(t) => {
                if t.refresh.is_some() && t.refresh != self.refresh {
                    self.keep(t.refresh);
                }
                self.out.narrow = !t.whole;
                self.access = Some((t.access, Instant::now() + Duration::from_secs(t.seconds.saturating_sub(60))));
                Ok(())
            }
            None if over(&text) => Err(No::Over),
            None => Err(No::Now),
        }
    }
    /// Ask Spotify something. An answer of 404 and the like is `None`.
    fn ask(&mut self, method: &str, url: &str) -> Result<Option<String>, No> {
        for again in [true, false] {
            if self.access.as_ref().is_none_or(|a| a.1 <= Instant::now()) {
                let refresh = self.refresh.clone().ok_or(No::Over)?;
                self.token(&renewal(&self.client, &refresh))?;
            }
            let Some((access, _)) = &self.access else { return Err(No::Now) };
            let (code, text) = web::send(method, url, &format!("Authorization: Bearer {access}\r\n"), b"").map_err(|_| No::Now)?;
            match code {
                200..=299 => return Ok(Some(text)),
                401 if again => self.access = None,
                401 => return Err(No::Over),
                _ => return Ok(None),
            }
        }
        Err(No::Now)
    }
    fn song(&mut self, title: &str) -> Result<bool, No> {
        let Some(p) = self.ask("GET", &format!("{API}/player/currently-playing"))?.as_deref().and_then(playing) else { return Ok(false) };
        if p.title != title {
            return Ok(false);
        }
        let list = match &p.from {
            From::Playlist(id) => match self.lists.iter().find(|l| l.0 == *id) {
                Some(l) => l.1.clone(),
                None => {
                    let name = self.ask("GET", &format!("https://api.spotify.com/v1/playlists/{id}?fields=name"))?.as_deref().and_then(playlist);
                    self.lists.push((id.clone(), name.clone()));
                    name
                }
            },
            _ => None,
        };
        let liked = self.ask("GET", &format!("{API}/library/contains?uris={}", smooth_core::search::encode(&p.uri)))?.as_deref().and_then(liked);
        let (next, added) = self.out.song.take().filter(|s| s.uri == p.uri).map(|s| (s.next, s.added)).unwrap_or_default();
        self.out.access = Access::On;
        self.out.song = Some(Song { title: p.title, liked, from: p.from, list, cover: p.cover, next, added, uri: p.uri.clone() });
        self.tell();
        if !self.out.narrow {
            let next = self.ask("GET", &format!("{API}/player/queue"))?.map(|t| queue(&t, &p.uri)).unwrap_or_default();
            if let Some(s) = self.out.song.as_mut().filter(|s| s.next != next) {
                s.next = next;
                self.tell();
            }
        }
        Ok(true)
    }
    fn lists(&mut self) -> Result<(), No> {
        let me = self.ask("GET", API)?.as_deref().and_then(user).unwrap_or_default();
        let mut all = vec![];
        // Nobody chooses among more than that.
        for page in 0..6 {
            let Some(text) = self.ask("GET", &format!("{API}/playlists?limit=50&offset={}", page * 50))? else { break };
            let (some, more) = lists(&text, &me);
            all.extend(some);
            if !more {
                break;
            }
        }
        self.out.lists = Some(all);
        self.tell();
        Ok(())
    }
    fn add(&mut self, list: String) -> Result<(), No> {
        let Some(uri) = self.out.song.as_ref().map(|s| s.uri.clone()) else { return Ok(()) };
        let done = self.ask("POST", &format!("https://api.spotify.com/v1/playlists/{list}/items?uris={}", smooth_core::search::encode(&uri)))?.is_some();
        if let Some(s) = self.out.song.as_mut().filter(|s| s.uri == uri) {
            s.added.retain(|a| a.0 != list);
            s.added.push((list, done));
        }
        self.tell();
        Ok(())
    }
    fn like(&mut self, on: bool) -> Result<(), No> {
        let Some(uri) = self.out.song.as_ref().map(|s| smooth_core::search::encode(&s.uri)) else { return Ok(()) };
        let done = self.ask(if on { "PUT" } else { "DELETE" }, &format!("{API}/library?uris={uri}"))?.is_some();
        if let Some(s) = &mut self.out.song {
            s.liked = Some(if done { on } else { !on });
        }
        self.tell();
        Ok(())
    }
    /// Send the browser to Spotify and wait for it to come back.
    fn sign_in(&mut self, rx: &Receiver<Cmd>, song: &mut Option<String>) -> Option<()> {
        let (verifier, state) = (random()?, random()?);
        let sum: Vec<u8> = {
            let hex = util::sha256(verifier.as_bytes());
            (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect()
        };
        if sum.len() != 32 {
            return None;
        }
        // Only this computer can reach it.
        let door = TcpListener::bind(("127.0.0.1", PORT)).ok()?;
        door.set_nonblocking(true).ok()?;
        self.out = Spotify { access: Access::Asking, narrow: self.out.narrow, ..Default::default() };
        self.tell();
        let page = sign_in(&self.client, &base64url(&sum), &state);
        util::open(&page);
        let end = Instant::now() + PATIENCE;
        while Instant::now() < end {
            match rx.try_recv() {
                // The page was closed, perhaps by accident.
                Ok(Cmd::SignIn) => {
                    util::open(&page);
                }
                Ok(Cmd::SignOut | Cmd::Client(_)) => return None,
                Ok(Cmd::Song(t)) => *song = Some(t),
                Ok(Cmd::Like(_) | Cmd::Lists | Cmd::Add(_)) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return None,
                Err(_) => {}
            }
            let Ok((mut s, _)) = door.accept() else {
                std::thread::sleep(Duration::from_millis(120));
                continue;
            };
            let _ = s.set_nonblocking(false);
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            let mut b = [0u8; 4096];
            let n = s.read(&mut b).unwrap_or(0);
            let got = reply(String::from_utf8_lossy(&b[..n]).lines().next().unwrap_or(""), &state);
            let ok = match &got {
                Reply::Stranger => {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    continue;
                }
                Reply::Refused => false,
                Reply::Code(code) => self.token(&exchange(&self.client, code, &verifier)).is_ok(),
            };
            let words = if ok { smooth_core::i18n::tr("Connected. You can close this page.") } else { smooth_core::i18n::tr("That did not work") };
            let body = format!("<!doctype html><meta charset=utf-8><title>{0}</title><body style=\"font:20px system-ui;display:grid;place-items:center;height:90vh\">{words}", smooth_core::APP);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            return ok.then_some(());
        }
        None
    }
}

/// Costs a sleeping thread until there is something to ask.
pub fn start(client: String, post: Post<Spotify>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    util::thread("spotify", move || {
        let refresh = std::fs::read(file()).ok().and_then(|b| seal(&b, true)).and_then(|b| String::from_utf8(b).ok());
        let mut w = Worker { client, refresh, access: None, lists: vec![], out: Spotify::default(), post };
        if w.refresh.is_some() && is_client(&w.client) {
            w.out.access = Access::On;
            w.tell();
        }
        let mut song: Option<String> = None;
        let mut tries = 0;
        loop {
            // Spotify itself needs a moment to know which song it plays.
            let cmd = if song.is_some() && w.out.access == Access::On {
                match rx.recv_timeout(Duration::from_millis(if tries == 0 { 900 } else { 2500 })) {
                    Ok(c) => Some(c),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => return,
                }
            } else {
                match rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => return,
                }
            };
            let r = match cmd {
                Some(Cmd::Song(t)) => {
                    (song, tries) = (Some(t), 0);
                    Ok(())
                }
                Some(Cmd::Client(c)) => {
                    if c != w.client {
                        w.client = c;
                        w.sign_out(Access::Off);
                    }
                    Ok(())
                }
                Some(Cmd::SignOut) => {
                    w.sign_out(Access::Off);
                    Ok(())
                }
                Some(Cmd::SignIn) if !is_client(&w.client) => {
                    w.sign_out(Access::Failed);
                    Ok(())
                }
                Some(Cmd::SignIn) => {
                    if w.sign_in(&rx, &mut song).is_some() {
                        w.out.access = Access::On;
                        w.tell();
                        tries = 0;
                    } else if w.refresh.is_some() {
                        // It was only to allow more. What was good before still is.
                        w.out.access = Access::On;
                        w.tell();
                    } else {
                        w.sign_out(Access::Failed);
                    }
                    Ok(())
                }
                Some(Cmd::Like(on)) if w.out.access == Access::On => w.like(on),
                Some(Cmd::Lists) if w.out.access == Access::On => w.lists(),
                Some(Cmd::Add(list)) if w.out.access == Access::On => w.add(list),
                Some(Cmd::Like(_) | Cmd::Lists | Cmd::Add(_)) => Ok(()),
                None => {
                    let title = song.clone().unwrap_or_default();
                    let done = w.song(&title);
                    tries += 1;
                    if matches!(done, Ok(true)) || tries > 3 {
                        song = None;
                    }
                    done.map(|_| ())
                }
            };
            if matches!(r, Err(No::Over)) {
                w.sign_out(Access::Off);
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_sealed_can_be_opened_again() {
        let s = seal(b"token", false).unwrap();
        assert!(!s.windows(5).any(|w| w == b"token"));
        assert_eq!(seal(&s, true).unwrap(), b"token");
        assert_eq!(seal(b"rubbish", true), None);
        assert!(random().unwrap().len() == 64 && random() != random());
    }
}
