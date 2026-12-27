//! What Spotify is asked, and what its answers mean. The asking itself is `platform/spotify.rs`.
use crate::search::encode;
use serde_json::Value;

/// Where the browser comes back to after signing in. It has to be written down like this in the user's app at Spotify.
pub const RETURN: &str = "http://127.0.0.1:43110/callback";
pub const PORT: u16 = 43110;
/// No more than what is needed: see the song, see the playlist it is from, like it.
const SCOPES: &str = "user-read-currently-playing user-library-read user-library-modify playlist-read-private";

pub fn is_client(id: &str) -> bool {
    id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit())
}
pub fn sign_in(client: &str, challenge: &str, state: &str) -> String {
    let e = encode;
    format!(
        "https://accounts.spotify.com/authorize?response_type=code&client_id={}&scope={}&redirect_uri={}&state={}&code_challenge_method=S256&code_challenge={}",
        e(client),
        e(SCOPES),
        e(RETURN),
        e(state),
        e(challenge)
    )
}
/// Binary data the way addresses can carry it.
pub fn base64url(b: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            out.push(SIGNS[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Code(String),
    /// The user has said no, or something went wrong there.
    Refused,
    /// Not from Spotify, or not for this attempt.
    Stranger,
}
/// The first line the browser sends when it comes back.
pub fn reply(line: &str, state: &str) -> Reply {
    let Some(query) = line.strip_prefix("GET /callback?").and_then(|l| l.split(' ').next()) else { return Reply::Stranger };
    let get = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('='));
    if state.is_empty() || get("state") != Some(state) {
        return Reply::Stranger;
    }
    // Sent on exactly as it came: it is already written the way addresses need it.
    match get("code").filter(|c| !c.is_empty() && c.chars().all(|c| c.is_ascii_alphanumeric() || "-_.~%".contains(c))) {
        Some(c) => Reply::Code(c.into()),
        None => Reply::Refused,
    }
}
pub fn exchange(client: &str, code: &str, verifier: &str) -> String {
    format!("grant_type=authorization_code&code={code}&redirect_uri={}&client_id={}&code_verifier={}", encode(RETURN), encode(client), encode(verifier))
}
pub fn renewal(client: &str, refresh: &str) -> String {
    format!("grant_type=refresh_token&refresh_token={}&client_id={}", encode(refresh), encode(client))
}

#[derive(Clone, PartialEq)]
pub struct Token {
    pub access: String,
    /// Missing when the old one stays good.
    pub refresh: Option<String>,
    pub seconds: u64,
}
pub fn token(json: &str) -> Option<Token> {
    let v: Value = serde_json::from_str(json).ok()?;
    let access = v["access_token"].as_str()?.to_string();
    // It becomes a line of a request.
    let plain = !access.is_empty() && access.chars().all(|c| c.is_ascii_graphic());
    plain.then(|| Token { access, refresh: v["refresh_token"].as_str().map(Into::into), seconds: v["expires_in"].as_u64().unwrap_or(3600) })
}
/// The sign-in itself is no longer good, so asking again is no use.
pub fn over(json: &str) -> bool {
    serde_json::from_str::<Value>(json).is_ok_and(|v| v["error"] == "invalid_grant")
}

#[derive(Clone, Debug, PartialEq)]
pub enum From {
    /// The id of the playlist.
    Playlist(String),
    Liked,
    Elsewhere,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    pub uri: String,
    pub title: String,
    pub from: From,
    /// Where its picture is, for when Windows has none.
    pub cover: Option<String>,
}
fn is_id(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric())
}
pub fn playing(json: &str) -> Option<Playing> {
    let v: Value = serde_json::from_str(json).ok()?;
    let uri = v["item"]["uri"].as_str()?;
    if !uri.strip_prefix("spotify:track:").is_some_and(is_id) {
        return None;
    }
    let c = &v["context"];
    let last = c["uri"].as_str().and_then(|u| u.rsplit(':').next()).unwrap_or("");
    let from = match c["type"].as_str() {
        Some("playlist") if is_id(last) => From::Playlist(last.into()),
        Some("collection") => From::Liked,
        _ => From::Elsewhere,
    };
    // The smallest that is still sharp in the player.
    let images = v["item"]["album"]["images"].as_array().into_iter().flatten();
    let cover = images.filter(|i| i["width"].as_u64().is_some_and(|w| w >= 300)).min_by_key(|i| i["width"].as_u64()).and_then(|i| i["url"].as_str());
    let cover = cover.filter(|u| u.starts_with("https://i.scdn.co/")).map(Into::into);
    Some(Playing { uri: uri.into(), title: v["item"]["name"].as_str().unwrap_or("").into(), from, cover })
}
pub fn playlist(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    v["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(Into::into)
}
pub fn liked(json: &str) -> Option<bool> {
    serde_json::from_str::<Vec<bool>>(json).ok()?.first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signing_in() {
        assert!(is_client("0123456789abcdef0123456789ABCDEF") && !is_client("0123") && !is_client(&"&".repeat(32)));
        let url = sign_in("abc", "ch", "st");
        assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A43110%2Fcallback&state=st&") && url.ends_with("code_challenge=ch") && RETURN.contains(&PORT.to_string()));
        assert_eq!(["", "f", "fo", "foo", "\u{3ff}?"].map(|s| base64url(s.as_bytes())), ["", "Zg", "Zm8", "Zm9v", "z78_"]);
        // From RFC 7636.
        let sum = [19, 211, 30, 150, 26, 26, 216, 236, 47, 22, 177, 12, 76, 152, 46, 8, 118, 168, 120, 173, 109, 241, 68, 86, 110, 225, 137, 74, 203, 112, 249, 195];
        assert_eq!(base64url(&sum), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
    #[test]
    fn only_the_answer_that_was_asked_for() {
        assert_eq!(reply("GET /callback?code=AQ-x_1&state=s1 HTTP/1.1", "s1"), Reply::Code("AQ-x_1".into()));
        assert_eq!(reply("GET /callback?error=access_denied&state=s1 HTTP/1.1", "s1"), Reply::Refused);
        for no in ["GET /callback?code=a&state=other HTTP/1.1", "GET /callback?code=a HTTP/1.1", "GET /favicon.ico HTTP/1.1", "POST /callback?code=a&state=s1", ""] {
            assert_eq!(reply(no, "s1"), Reply::Stranger, "{no}");
        }
        assert_eq!(reply("GET /callback?code=a&state= HTTP/1.1", ""), Reply::Stranger);
    }
    #[test]
    fn answers() {
        let t = token(r#"{"access_token":"a","expires_in":3600}"#).unwrap();
        assert!(t.access == "a" && t.refresh.is_none() && t.seconds == 3600);
        assert!(token(r#"{"access_token":"a\r\nX: y"}"#).is_none() && token("no").is_none());
        assert!(over(r#"{"error":"invalid_grant"}"#) && !over(r#"{"error":"server_error"}"#) && !over("<html>"));
        let p = |c: &str| playing(&format!(r#"{{"item":{{"uri":"spotify:track:7a","name":"Song"}},"context":{c}}}"#)).map(|p| p.from);
        assert_eq!(p(r#"{"type":"playlist","uri":"spotify:playlist:37i9"}"#), Some(From::Playlist("37i9".into())));
        assert_eq!(p(r#"{"type":"collection","uri":"spotify:user:x:collection"}"#), Some(From::Liked));
        assert_eq!(p(r#"{"type":"playlist","uri":"spotify:playlist:a/../b"}"#), Some(From::Elsewhere));
        assert_eq!(p("null"), Some(From::Elsewhere));
        assert_eq!(playing(r#"{"item":{"uri":"spotify:local:a:b"}}"#), None);
        let art = |host: &str| {
            let i = |w: u32| format!(r#"{{"width":{w},"url":"https://{host}/{w}"}}"#);
            playing(&format!(r#"{{"item":{{"uri":"spotify:track:7a","name":"Song","album":{{"images":[{},{},{}]}}}}}}"#, i(640), i(300), i(64))).unwrap().cover
        };
        assert_eq!((art("i.scdn.co").as_deref(), art("example.com")), (Some("https://i.scdn.co/300"), None));
        assert_eq!((liked("[true]"), liked("[]"), liked("{}")), (Some(true), None, None));
        assert_eq!((playlist(r#"{"name":" Evening "}"#).as_deref(), playlist("{}")), (Some("Evening"), None));
    }
}
