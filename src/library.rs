//! Spotify Web API. The OAuth grant and refresh token stay in this worker only.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use url::{Url, form_urlencoded::Serializer};
type Result<T> = std::result::Result<T, &'static str>;
const REDIRECT: &str = "http://127.0.0.1:43871/callback";
const SCOPES: &str = "user-library-read playlist-read-private playlist-read-collaborative";
const LIMIT: usize = 10;

pub fn open_browser(address: &str) -> Result<()> {
    #[cfg(windows)]
    let mut cmd = Command::new("explorer.exe");
    #[cfg(target_os = "linux")]
    let mut cmd = Command::new("xdg-open");
    #[cfg(target_os = "macos")]
    let mut cmd = Command::new("open");
    cmd.arg(address)
        .spawn()
        .map_err(|_| "Cannot launch the system browser.")?;
    Ok(())
}

fn nonce() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| "System random source unavailable.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}
fn params(values: &[(&str, &str)]) -> String {
    Serializer::new(String::new())
        .extend_pairs(values.iter().copied())
        .finish()
}
fn callback(line: &str, state: &str) -> Option<Result<String>> {
    let path = line.strip_prefix("GET ")?.split_ascii_whitespace().next()?;
    if !path.starts_with("/callback?") {
        return None;
    }
    let url = Url::parse(&format!("http://127.0.0.1:43871{path}")).ok()?;
    let param = |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    if param("state").as_deref() != Some(state) {
        return None;
    }
    Some(
        param("code")
            .filter(|s| !s.is_empty())
            .ok_or("Spotify sign-in was cancelled."),
    )
}
fn authorize(id: &str, cancelled: &AtomicBool) -> Result<Value> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Enter the 32-character Web API client ID from Spotify’s dashboard.");
    }
    let listener = TcpListener::bind("127.0.0.1:43871")
        .map_err(|_| "Port 43871 is in use. Close any other login window and retry.")?;
    listener
        .set_nonblocking(true)
        .map_err(|_| "Cannot start sign-in.")?;
    let verifier = nonce()?;
    let state = nonce()?;
    let query = params(&[
        ("response_type", "code"),
        ("client_id", id),
        ("redirect_uri", REDIRECT),
        ("state", &state),
        ("scope", SCOPES),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge(&verifier)),
    ]);
    open_browser(&format!("https://accounts.spotify.com/authorize?{query}"))?;
    let code = receive_code(&listener, &state, cancelled)?;
    exchange(&[
        ("grant_type", "authorization_code"),
        ("client_id", id),
        ("redirect_uri", REDIRECT),
        ("code_verifier", &verifier),
        ("code", &code),
    ])
}

fn receive_code(listener: &TcpListener, state: &str, cancelled: &AtomicBool) -> Result<String> {
    let start = Instant::now();
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err("Sign-in cancelled.");
        }
        if start.elapsed() > Duration::from_secs(180) {
            return Err("Sign-in timed out. Try again.");
        }
        let Ok((mut stream, _)) = listener.accept() else {
            thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut line = String::new();
        if BufReader::new((&stream).take(8192))
            .read_line(&mut line)
            .is_err()
        {
            continue;
        }
        let Some(result) = callback(&line, state) else {
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
            continue;
        };
        let _=stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nReturn to Veloce to see the sign-in result. You can close this tab.");
        drop(stream);
        return result;
    }
}

// Use the platform TLS stack via curl. No credentials in process arguments,
// no automatic redirects, and no user curl configuration.
fn request(url: &str, input: &str) -> Result<Value> {
    #[cfg(windows)]
    let mut cmd = Command::new(
        std::path::PathBuf::from(
            std::env::var_os("SystemRoot").ok_or("Windows directory unavailable.")?,
        )
        .join("System32/curl.exe"),
    );
    #[cfg(not(windows))]
    let mut cmd = Command::new("/usr/bin/curl");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut http = cmd
        .args([
            "-q",
            "--silent",
            "--proto",
            "=https",
            "--max-time",
            "18",
            "--max-filesize",
            "2097152",
            "--write-out",
            "\n%{http_code}",
            "--config",
            "-",
            "--url",
            url,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Install curl to use the Spotify Web API.")?;
    http.stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .map_err(|_| "Could not start Web API request.")?;
    let out = http
        .wait_with_output()
        .map_err(|_| "Cannot reach Spotify.")?;
    if !out.status.success() {
        return Err("Spotify request failed. Check the network or try a smaller query.");
    }
    let idx = out
        .stdout
        .iter()
        .rposition(|&c| c == b'\n')
        .ok_or("Invalid response from Spotify.")?;
    let (body, status) = (&out.stdout[..idx], &out.stdout[idx + 1..]);
    match status {
        b"200" => serde_json::from_slice(body).map_err(|_| "Invalid Spotify data."),
        b"401" | b"400" => {
            Err("Spotify rejected the request. Check your client ID and sign in again.")
        }
        b"403" => Err("Spotify denied access. Check your app permissions and allowed users."),
        b"404" => Err("Spotify does not expose this collection to your app."),
        b"429" => Err("Spotify rate limit reached. Wait before retrying."),
        _ => Err("Spotify is unavailable. Try again later."),
    }
}
fn exchange(values: &[(&str, &str)]) -> Result<Value> {
    request(
        "https://accounts.spotify.com/api/token",
        &format!("data = \"{}\"\n", params(values)),
    )
}
#[derive(Default)]
pub struct Account {
    id: String,
    access: String,
    refresh: String,
    expires: Option<Instant>,
}
impl Account {
    fn install(&mut self, v: Value) -> Result<()> {
        let token = v["access_token"]
            .as_str()
            .filter(|s| {
                !s.is_empty()
                    && s.bytes()
                        .all(|c| c.is_ascii_graphic() && c != b'"' && c != b'\\')
            })
            .ok_or("Spotify returned an invalid token.")?;
        self.access = token.to_string();
        if let Some(refresh) = v["refresh_token"].as_str() {
            self.refresh = refresh.to_owned();
        }
        self.expires = Some(
            Instant::now()
                + Duration::from_secs(
                    v["expires_in"]
                        .as_u64()
                        .unwrap_or(3600)
                        .min(86400)
                        .saturating_sub(60),
                ),
        );
        Ok(())
    }
    pub fn login(&mut self, id: &str, cancelled: &AtomicBool) -> Result<()> {
        let id = id.trim();
        let auth = authorize(id, cancelled)?;
        *self = Self::default();
        self.install(auth)?;
        self.id = id.into();
        Ok(())
    }
    pub fn fetch(&mut self, view: &View) -> Result<Page> {
        if self.access.is_empty() {
            return Err("Sign in to your Spotify library first.");
        }
        if self.expires.is_some_and(|t| Instant::now() >= t) {
            if self.refresh.is_empty() {
                return Err("Sign in again to refresh your session.");
            }
            self.install(exchange(&[
                ("grant_type", "refresh_token"),
                ("client_id", &self.id),
                ("refresh_token", &self.refresh),
            ])?)?;
        }
        let v = request(
            &view.endpoint()?,
            &format!("header = \"Authorization: Bearer {}\"\n", self.access),
        )?;
        view.parse(&v)
    }
}

#[derive(Default, Clone)]
pub struct View {
    pub kind: String,
    pub query: String,
    pub offset: usize,
}
pub struct Entry {
    pub title: String,
    pub detail: String,
    pub uri: String,
}
pub struct Page {
    pub rows: Vec<Entry>,
    pub more: bool,
}
impl View {
    pub fn step(&mut self, next: bool) {
        self.offset = if next {
            self.offset.saturating_add(LIMIT)
        } else {
            self.offset.saturating_sub(LIMIT)
        };
    }
    fn endpoint(&self) -> Result<String> {
        let path = match self.kind.as_str() {
            "liked" => "me/tracks".into(),
            "albums" => "me/albums".into(),
            "playlists" => "me/playlists".into(),
            "search" if !self.query.trim().is_empty() => "search".into(),
            "search" => return Err("Enter a track, album or playlist name."),
            "collection" => {
                let uri = crate::soloist::uri(&self.query).ok_or("Invalid playlist.")?;
                let id = uri
                    .strip_prefix("spotify:playlist:")
                    .ok_or("Invalid playlist.")?;
                format!("playlists/{id}/items")
            }
            _ => return Err("Unknown library section."),
        };
        let mut url = format!(
            "https://api.spotify.com/v1/{path}?limit={LIMIT}&offset={}",
            self.offset
        );
        if self.kind == "search" {
            url.push('&');
            url.push_str(&params(&[
                ("q", self.query.trim()),
                ("type", "track,album,playlist"),
            ]))
        }
        Ok(url)
    }
    fn parse(&self, v: &Value) -> Result<Page> {
        let groups: Vec<_> = if self.kind == "search" {
            vec![&v["tracks"], &v["albums"], &v["playlists"]]
        } else {
            vec![v]
        };
        let mut valid = false;
        let mut page = Page {
            rows: Vec::new(),
            more: false,
        };
        for group in groups {
            let Some(items) = group["items"].as_array() else {
                continue;
            };
            valid = true;
            page.more |= group["next"].is_string();
            for row in items.iter().take(LIMIT) {
                let item = match self.kind.as_str() {
                    "liked" => &row["track"],
                    "albums" => &row["album"],
                    "collection" if !row["item"].is_null() => &row["item"],
                    "collection" => &row["track"],
                    _ => row,
                };
                let Some(uri) = item["uri"].as_str().and_then(crate::soloist::uri) else {
                    continue;
                };
                if item["is_playable"] == false || item["is_local"] == true {
                    continue;
                }
                let title = item["name"].as_str().unwrap_or("Untitled").to_owned();
                let who = item["artists"][0]["name"]
                    .as_str()
                    .or_else(|| item["owner"]["display_name"].as_str())
                    .unwrap_or("");
                let kind = uri.split(':').nth(1).unwrap_or("track");
                page.rows.push(Entry {
                    title,
                    detail: format!("{kind}   {who}"),
                    uri,
                });
            }
        }
        if valid {
            Ok(page)
        } else {
            Err("Spotify returned no usable library data.")
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn browser_callback_over_loopback() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let client = thread::spawn(move || {
            for (state, expected) in [("other", "400"), ("correct", "200")] {
                let mut socket = std::net::TcpStream::connect(address).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                write!(socket,"GET /callback?state={state}&code=test%2Bcode HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
                let mut response = String::new();
                BufReader::new(socket).read_line(&mut response).unwrap();
                assert!(response.contains(expected));
            }
        });
        assert_eq!(
            receive_code(&listener, "correct", &AtomicBool::new(false)).unwrap(),
            "test+code"
        );
        client.join().unwrap();
        assert!(receive_code(&listener, "correct", &AtomicBool::new(true)).is_err());
    }
    #[test]
    fn pkce_rfc7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert!(callback("GET /callback?state=wrong&code=a HTTP/1.1", "expected").is_none());
        assert_eq!(
            callback(
                "GET /callback?code=x%2By&state=expected HTTP/1.1",
                "expected"
            ),
            Some(Ok("x+y".into()))
        );
    }
    #[test]
    fn search_is_encoded_and_paged() {
        let mut v = View {
            kind: "search".into(),
            query: "a & b".into(),
            offset: 0,
        };
        v.step(true);
        assert!(v.endpoint().unwrap().contains("offset=10&q=a+%26+b"));
        let page=v.parse(&json!({"tracks":{"next":"page2","items":[null,{"uri":"spotify:track:2JRo0gjbX4GrCqBYdRohoo","name":"Title"}]}})).unwrap();
        assert!(page.more);
        assert_eq!(page.rows.len(), 1);
    }
    #[test]
    fn saved_music_and_pagination() {
        for (section, field) in [("liked", "track"), ("albums", "album")] {
            let mut view = View {
                kind: section.into(),
                ..Default::default()
            };
            let uri = format!("spotify:{field}:2JRo0gjbX4GrCqBYdRohoo");
            let response = json!({"items":[{(field):{"uri":uri,"name":"Example","artists":[{"name":"Artist"}]}},null]});
            let page = view.parse(&response).unwrap();
            assert_eq!(page.rows.len(), 1);
            assert_eq!(page.rows[0].uri, uri);
            assert!(page.rows[0].detail.ends_with("Artist"));
            assert!(!page.more);
            view.step(false);
            assert_eq!(view.offset, 0);
        }
    }
    #[test]
    fn token_refresh_keeps_previous_refresh_token() {
        let mut account = Account::default();
        account
            .install(json!({"access_token":"first","refresh_token":"refresh"}))
            .unwrap();
        account.install(json!({"access_token":"next"})).unwrap();
        assert_eq!(account.refresh, "refresh");
        assert!(
            account
                .install(json!({"access_token":"invalid\nheader"}))
                .is_err()
        );
    }
    #[test]
    fn refuses_untrusted_collection_ids() {
        let v = View {
            kind: "collection".into(),
            query: "../me/tracks".into(),
            offset: 0,
        };
        assert!(v.endpoint().is_err());
        assert_eq!(
            callback("GET /callback?state=x&error=access_denied HTTP/1.1", "x"),
            Some(Err("Spotify sign-in was cancelled."))
        );
    }
    #[test]
    fn parses_nested_playlist_tracks() {
        let v = View {
            kind: "collection".into(),
            query: "spotify:playlist:2JRo0gjbX4GrCqBYdRohoo".into(),
            offset: 0,
        };
        assert!(v.endpoint().unwrap().contains("/items?"));
        let song = json!({"uri":"spotify:track:2JRo0gjbX4GrCqBYdRohoo","name":"Track"});
        let p = v
            .parse(&json!({"items":[{"item":song},{"track":song},{"item":null}]}))
            .unwrap();
        assert_eq!(p.rows.len(), 2);
    }
}
