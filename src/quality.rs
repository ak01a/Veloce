//! Consume Soloist diagnostics in memory. Only validated stream fields survive.
use crate::soloist::{Now, uri};
use std::{
    collections::VecDeque,
    io::Read,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Default, Clone)]
pub struct Formats(Arc<Mutex<VecDeque<(String, String, Instant)>>>);
impl Formats {
    fn record(&self, track: String, label: String) {
        if let Ok(mut list) = self.0.lock() {
            list.retain(|v| v.0 != track);
            if list.len() >= 4 {
                list.pop_front();
            }
            list.push_back((track, label, Instant::now()));
        }
    }
    pub fn update(&self, now: &mut Now) {
        if !now.active || !now.online || now.uri.is_empty() {
            now.format.clear();
            return;
        }
        if let Ok(mut list) = self.0.lock() {
            list.retain(|v| v.2.elapsed() < Duration::from_secs(600));
            if let Some(i) = list.iter().position(|v| v.0 == now.uri) {
                if let Some((_, label, _)) = list.remove(i) {
                    now.format = label;
                }
            }
        }
    }
    pub fn watch(&self, pipe: impl Read + Send + 'static) {
        let cache = self.clone();
        std::thread::spawn(move || cache.drain(pipe));
    }
    fn drain(&self, mut pipe: impl Read) {
        let mut block = [0u8; 8192];
        let mut line = Vec::with_capacity(512);
        let mut discard = false;
        let mut fields = Fields::default();
        loop {
            let n = match pipe.read(&mut block) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            };
            for &b in &block[..n] {
                if b == b'\n' {
                    if !discard
                        && let Ok(text) = std::str::from_utf8(&line)
                        && let Some((track, label)) = fields.parse(text)
                    {
                        self.record(track, label);
                    }
                    line.clear();
                    discard = false;
                } else if line.len() < 8192 {
                    line.push(b);
                } else {
                    discard = true;
                    fields = Fields::default();
                }
            }
        }
    }
}

#[derive(Default)]
struct Fields {
    track: Option<String>,
    codec: Option<&'static str>,
    kbps: Option<u32>,
}
impl Fields {
    fn parse(&mut self, line: &str) -> Option<(String, String)> {
        let field = |name| {
            line.rsplit_once(name)
                .and_then(|(_, v)| v.split_whitespace().next())
        };
        if line.contains("track_uri:") {
            *self = Self::default();
            let id = field("track_uri:")?;
            if id.starts_with("spotify:track:") || id.starts_with("spotify:episode:") {
                self.track = uri(id);
            }
        } else if line.contains("codec:") {
            self.kbps = None;
            self.codec = match field("codec:")?.to_ascii_lowercase().as_str() {
                "flac" => Some("Lossless · FLAC"),
                "alac" => Some("Lossless · ALAC"),
                "ogg" | "vorbis" => Some("Vorbis"),
                "aac" => Some("AAC"),
                "mp3" => Some("MP3"),
                "opus" => Some("Opus"),
                _ => None,
            };
        } else if !line.contains("average bitrate:")
            && let Some(rate) = field("bitrate:")
        {
            self.kbps = rate
                .parse::<u32>()
                .ok()
                .filter(|n| (8000..=1000000).contains(n))
                .map(|n| n / 1000);
        } else if let Some(hz) = field("sample rate:") {
            let fields = std::mem::take(self);
            let codec = fields.codec?;
            let rate = hz
                .parse::<u32>()
                .ok()
                .filter(|v| (8000..=384000).contains(v))?;
            let label = if !codec.starts_with("Lossless")
                && let Some(kbps) = fields.kbps
            {
                format!("{codec} · {kbps} kbps")
            } else {
                format!("{codec} · {} kHz", rate as f64 / 1000.)
            };
            return Some((fields.track?, label));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "spotify:track:1111111111111111111111";
    const B: &str = "spotify:track:2222222222222222222222";
    #[test]
    fn preload_cannot_replace_current_quality() {
        let cache = Formats::default();
        cache.drain(format!("track_uri: {A}\n codec: vorbis\n bitrate: 160000 bits/s\n sample rate: 44100 Hz\ntrack_uri: {B}\n codec: flac\n sample rate: 44100 Hz\n").as_bytes());
        let mut n = Now {
            active: true,
            online: true,
            playing: true,
            uri: A.into(),
            ..Now::default()
        };
        cache.update(&mut n);
        assert_eq!(n.quality(), "Vorbis · 160 kbps");
        n.update(&serde_json::json!({"type":"track_changed","item":{"uri":B}}));
        assert_eq!(n.quality(), "");
        cache.update(&mut n);
        assert_eq!(n.quality(), "Lossless · FLAC · 44.1 kHz");
        n.playing = false;
        assert_eq!(n.quality(), "");
        n.playing = true;
        n.active = false;
        assert_eq!(n.quality(), "");
    }
    #[test]
    fn unknown_or_truncated_stream_never_claims_lossless() {
        let cache = Formats::default();
        cache.drain(format!("track_uri: {A}\ncodec: flac\n{}\nsample rate: 44100 Hz\ntrack_uri: {B}\ncodec: unknown\nsample rate: 44100 Hz\ncodec: flac\nsample rate: 44100 Hz\n","x".repeat(9000)).as_bytes());
        assert!(cache.0.lock().unwrap().is_empty());
    }
}
