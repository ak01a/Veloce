use serde_json::{Value, json};
use std::{
    fs, io,
    net::{Ipv4Addr, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};
use tungstenite::{Error, Message};

pub fn uri(input: &str) -> Option<String> {
    let input = input.trim();
    let path = if let Some(s) = input.strip_prefix("https://open.spotify.com/") {
        let path = s.split(['?', '#']).next()?.trim_end_matches('/');
        let path = match path.split_once('/') {
            Some((prefix, rest))
                if prefix.starts_with("intl-")
                    && prefix.len() == 7
                    && prefix[5..].bytes().all(|c| c.is_ascii_alphabetic()) =>
            {
                rest
            }
            _ => path,
        };
        let (kind, id) = path.split_once('/')?;
        format!("{kind}:{id}")
    } else {
        input.strip_prefix("spotify:")?.to_owned()
    };
    let (kind, id) = path.split_once(':')?;
    (matches!(kind, "track" | "album" | "playlist" | "episode")
        && id.len() == 22
        && id.bytes().all(|b| b.is_ascii_alphanumeric()))
    .then(|| format!("spotify:{path}"))
}

#[derive(Default)]
pub struct Now {
    pub uri: String,
    pub format: String,
    pub online: bool,
    pub active: bool,
    pub playing: bool,
    pub name: String,
    pub artist: String,
    pub length: f32,
    pub position: f32,
    pub volume: Option<f32>,
    pub error: Option<String>,
}
impl Now {
    pub fn quality(&self) -> &str {
        if self.playing && self.active && self.online {
            &self.format
        } else {
            ""
        }
    }
    pub fn update(&mut self, v: &Value) {
        match v["type"].as_str().unwrap_or_default() {
            "auth_state" => {
                self.online = v["logged_in"] == true;
                if !self.online {
                    *self = Self::default();
                }
            }
            "error" => {
                self.error = Some(
                    "Soloist declined the command. Check pairing and playback availability.".into(),
                )
            }
            "playback_state" | "device_changed" | "track_changed" | "playback_changed"
            | "position_sync" | "volume_changed" => {}
            _ => return,
        }
        if let Some(active) = v["is_active"].as_bool() {
            self.active = active;
        }
        if let Some(s) = v["status"].as_str() {
            self.playing = s == "playing";
        }
        if v["type"] == "track_changed" || v.get("item").is_some() {
            let next = v["item"]["uri"].as_str().unwrap_or_default();
            if next != self.uri || v["type"] == "track_changed" {
                self.format.clear();
                self.uri = next.to_owned();
            }
        }
        if let Some(item) = v.get("item") {
            let d = &item["decorations"];
            self.name = d["identity"]["name"].as_str().unwrap_or_default().into();
            self.artist = d["creators"][0]["decorations"]["identity"]["name"]
                .as_str()
                .unwrap_or("Spotify Soloist")
                .into();
            self.length = d["playback"]["duration_ms"].as_u64().unwrap_or(0) as f32 / 1000.;
            self.position = 0.;
        }
        if let Some(p) = v["position"]["position_ms"].as_u64() {
            self.position = p as f32 / 1000.;
        }
        if let Some(p) = v["volume"].as_u64() {
            self.volume = Some(p.min(100) as f32 / 100.);
        }
    }
}
pub struct Session {
    pub formats: crate::quality::Formats,
    pub send: Sender<Value>,
    pub events: Receiver<Value>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.send.send(Value::Null);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
struct Owned(Child);
impl Drop for Owned {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Session {
    /// An attached session owns only its socket. Disconnecting never stops audio.
    pub fn attach(stream: TcpStream) -> Self {
        let (send, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let worker = thread::spawn(move || {
            if let Err(reason) = control(stream, rx, &tx) {
                let _ = tx.send(json!({"failure":reason}));
            }
        });
        Self {
            formats: Default::default(),
            send,
            events,
            worker: Some(worker),
        }
    }
    pub fn new(exe: PathBuf, key: String, dir: PathBuf) -> Self {
        let (send, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let formats = crate::quality::Formats::default();
        let diagnostics = formats.clone();
        let worker = thread::spawn(move || {
            if let Err(reason) = run(exe, key, dir, rx, &tx, diagnostics) {
                let _ = tx.send(json!({"failure":reason}));
            }
        });
        Self {
            formats,
            send,
            events,
            worker: Some(worker),
        }
    }
}

pub fn existing(dir: &Path) -> Option<TcpStream> {
    // Never follow the contents of ws.addr to an external interface.
    if fs::read_to_string(dir.join("ws.addr")).ok()?.trim() != "127.0.0.1" {
        return None;
    }
    let port = fs::read_to_string(dir.join("ws.port"))
        .ok()?
        .trim()
        .parse::<u16>()
        .ok()?;
    TcpStream::connect_timeout(
        &(Ipv4Addr::LOCALHOST, port).into(),
        Duration::from_millis(150),
    )
    .ok()
}

fn run(
    exe: PathBuf,
    key: String,
    dir: PathBuf,
    rx: Receiver<Value>,
    tx: &Sender<Value>,
    formats: crate::quality::Formats,
) -> Result<(), &'static str> {
    fs::create_dir_all(&dir).map_err(|_| "Cannot create Soloist data directory.")?;
    let owner = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("veloce.lock"))
        .map_err(|_| "Cannot open the playback lock.")?;
    owner
        .try_lock()
        .map_err(|_| "Veloce is already starting a player. Reopen the app to connect.")?;
    if existing(&dir).is_some() {
        return Err("Soloist is already running. Reopen Veloce to connect.");
    }
    let port_file = dir.join("ws.port");
    if port_file.exists() {
        fs::remove_file(&port_file).map_err(|_| "Cannot reset Soloist port file.")?;
    }
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = Owned(
        cmd.args([
            "--verbose",
            "--device-name",
            "Veloce",
            "--ws",
            "127.0.0.1:0",
            "--cache-size",
            "100",
            "--data-dir",
        ])
        .arg(&dir)
        .arg("--cache-dir")
        .arg(dir.join("cache"))
        .arg("--api-key")
        .arg(key)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Could not open Soloist. Choose the extracted Spotify executable.")?,
    );
    drop(cmd);
    if let Some(output) = child.0.stdout.take() {
        formats.watch(output);
    }
    if let Some(output) = child.0.stderr.take() {
        formats.watch(output);
    }
    let start = Instant::now();
    let stream = loop {
        if let Ok(Value::Null) = rx.try_recv() {
            return Ok(());
        }
        if child.0.try_wait().ok().flatten().is_some() {
            return Err("Soloist exited. Check your API key and download a current build.");
        }
        if let Some(port) = fs::read_to_string(&port_file)
            .ok()
            .and_then(|s| s.trim().parse::<u16>().ok())
        {
            if let Ok(s) = TcpStream::connect_timeout(
                &([127, 0, 0, 1], port).into(),
                Duration::from_millis(150),
            ) {
                break s;
            }
        }
        if start.elapsed() > Duration::from_secs(20) {
            return Err("Soloist did not open its local control port.");
        }
        thread::sleep(Duration::from_millis(100));
    };
    control(stream, rx, tx)
}

fn control(stream: TcpStream, rx: Receiver<Value>, tx: &Sender<Value>) -> Result<(), &'static str> {
    let address = stream.peer_addr().map_err(|_| "Connection closed.")?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|_| "Socket unavailable.")?;
    stream
        .set_write_timeout(Some(Duration::from_secs(1)))
        .map_err(|_| "Socket unavailable.")?;
    let (mut ws, _) = tungstenite::client(format!("ws://{address}/"), stream)
        .map_err(|_| "Soloist handshake failed.")?;
    ws.get_mut()
        .set_read_timeout(Some(Duration::from_millis(150)))
        .map_err(|_| "Socket unavailable.")?;
    let _ = tx.send(json!({"type":"ready"}));
    loop {
        for val in rx.try_iter() {
            if val.is_null() {
                return Ok(());
            }
            ws.send(Message::text(val.to_string()))
                .map_err(|_| "Soloist connection lost.")?;
        }
        match ws.read() {
            Ok(Message::Text(s)) => {
                if let Ok(v) = serde_json::from_str(&s) {
                    if tx.send(v).is_err() {
                        return Ok(());
                    }
                }
            }
            Ok(Message::Close(_)) => return Err("Soloist disconnected."),
            Ok(_) => {}
            Err(Error::Io(e))
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) => {}
            Err(_) => return Err("Lost connection to Soloist."),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an active, paired Veloce Soloist session"]
    fn live_playback() {
        let dir = crate::home().join("soloist");
        let port: u16 = fs::read_to_string(dir.join("ws.port"))
            .expect("Start Veloce and Soloist first")
            .trim()
            .parse()
            .unwrap();
        let stream = TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).unwrap();
        let (out, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let worker = thread::spawn(move || control(stream, rx, &tx));
        let deadline = Instant::now() + Duration::from_secs(8);
        let mut now = Now::default();
        let mut active = false;
        while Instant::now() < deadline {
            let Ok(v) = events.recv_timeout(Duration::from_millis(400)) else {
                continue;
            };
            if let Some(a) = v["is_active"].as_bool() {
                active = a;
            }
            now.update(&v);
            if now.online && now.playing && active && !now.name.is_empty() {
                break;
            }
        }
        let _ = out.send(Value::Null);
        worker.join().unwrap().unwrap();
        assert!(
            now.online && now.playing && active && !now.name.is_empty(),
            "Expected active playback on the paired Veloce device"
        );
    }
    #[test]
    fn local_websocket_roundtrip() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (out, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let client = thread::spawn(move || control(TcpStream::connect(address).unwrap(), rx, &tx));
        let (s, _) = listener.accept().unwrap();
        let timeout = Duration::from_secs(4);
        s.set_read_timeout(Some(timeout)).unwrap();
        let mut ws = tungstenite::accept(s).unwrap();
        assert_eq!(events.recv_timeout(timeout).unwrap()["type"], "ready");
        let event = json!({"type":"auth_state","logged_in":true});
        ws.send(Message::text(event.to_string())).unwrap();
        assert_eq!(events.recv_timeout(timeout).unwrap(), event);
        let pause = json!({"type":"command","command":"pause"});
        out.send(pause.clone()).unwrap();
        assert_eq!(ws.read().unwrap().to_text().unwrap(), pause.to_string());
        out.send(Value::Null).unwrap();
        client.join().unwrap().unwrap();
    }
    #[test]
    fn detached_controller_leaves_receiver_available() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        for _ in 0..2 {
            let client = Session::attach(TcpStream::connect(addr).unwrap());
            let (socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut peer = tungstenite::accept(socket).unwrap();
            assert_eq!(
                client.events.recv_timeout(Duration::from_secs(3)).unwrap()["type"],
                "ready"
            );
            drop(client);
            assert!(peer.read().is_err());
        }
    }
    #[test]
    fn accepts_spotify_links_only() {
        let id = "2JRo0gjbX4GrCqBYdRohoo";
        assert_eq!(
            uri(&format!("https://open.spotify.com/track/{id}?si=123")),
            Some(format!("spotify:track:{id}"))
        );
        assert!(uri("https://other.example/track/abc").is_none());
        assert!(uri("spotify:track:invalid").is_none());
        assert_eq!(
            uri(&format!(
                "https://open.spotify.com/intl-de/album/{id}#section"
            )),
            Some(format!("spotify:album:{id}"))
        );
        assert!(uri(&format!("https://open.spotify.com/track/{id}/extra")).is_none());
        assert!(uri(&format!("https://open.spotify.com.fake/track/{id}")).is_none());
    }
    #[test]
    fn transfer_is_distinct_from_login() {
        let mut now = Now::default();
        now.update(&json!({"type":"auth_state","logged_in":true,"is_active":true}));
        now.update(&json!({"type":"device_changed","is_active":false}));
        assert!(now.online && !now.active);
        now.update(&json!({"type":"playback_state","status":"playing","is_active":true}));
        assert!(now.online && now.active && now.playing);
    }
    #[test]
    fn logout_clears_connection_status() {
        let mut now = Now::default();
        now.update(&json!({"type":"auth_state","logged_in":true}));
        assert!(now.online);
        now.update(&json!({"type":"playback_changed","status":"playing"}));
        now.update(&json!({"type":"auth_state","logged_in":false}));
        assert!(!now.online);
        assert!(!now.playing);
    }
    #[test]
    fn snapshot_and_delta() {
        let mut n = Now::default();
        n.update(&json!({"type":"playback_state","status":"playing","item":{"decorations":{"identity":{"name":"Test"},"playback":{"duration_ms":90000}}},"position":{"position_ms":16000},"volume":30}));
        n.update(&json!({"type":"playback_changed","status":"paused"}));
        assert_eq!(n.length, 90.);
        assert_eq!(n.position, 16.);
        assert_eq!(n.name, "Test");
        assert!(!n.playing);
    }
}
