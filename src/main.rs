#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod soloist;
#[path = "../ui/window.rs"]
mod window;
use serde_json::{Value, json};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{
    cell::RefCell,
    path::PathBuf,
    process::Command,
    rc::Rc,
    time::{Duration, Instant},
};
use window::App;

fn clock(seconds: f32) -> slint::SharedString {
    let s = seconds as u32;
    format!("{}:{:02}", s / 60, s % 60).into()
}
fn home() -> PathBuf {
    directories::ProjectDirs::from("", "Veloce", "Veloce")
        .expect("User profile unavailable")
        .data_local_dir()
        .into()
}
#[derive(Default)]
struct State {
    session: Option<soloist::Session>,
    now: soloist::Now,
    exe: PathBuf,
    last: Option<Instant>,
}
impl State {
    fn clear(&mut self, ui: &App) {
        ui.set_playing(false);
        ui.set_song("Nothing playing".into());
        ui.set_detail("Spotify Soloist".into());
        ui.set_progress(0.);
        ui.set_elapsed(clock(0.));
        ui.set_duration(clock(0.));
    }
    fn stop(&mut self, ui: &App) {
        self.session = None;
        self.last = None;
        self.now = Default::default();
        ui.set_online(false);
        ui.set_running(false);
        self.clear(ui);
    }
    fn send(&self, mut v: Value) {
        v["type"] = json!("command");
        if let Some(s) = &self.session {
            let _ = s.send.send(v);
        }
    }
    fn action(&mut self, ui: &App, cmd: &str) {
        ui.set_note("".into());
        match cmd {
            "binary" => {
                if let Some(path) =
                    tinyfiledialogs::open_file_dialog("Choose Spotify Soloist", "", None)
                {
                    let path = PathBuf::from(path);
                    if path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .is_some_and(|n| n.eq_ignore_ascii_case("soloist"))
                    {
                        self.exe = path;
                        ui.set_binary("Soloist selected".into());
                    } else {
                        ui.set_note("Select the extracted soloist executable from Spotify.".into());
                    }
                }
            }
            "docs" => {
                #[cfg(windows)]
                let mut open = Command::new("explorer.exe");
                #[cfg(target_os = "macos")]
                let mut open = Command::new("open");
                #[cfg(target_os = "linux")]
                let mut open = Command::new("xdg-open");
                if open
                    .arg("https://developer.spotify.com/documentation/soloist")
                    .spawn()
                    .is_err()
                {
                    ui.set_note("Visit developer.spotify.com/documentation/soloist".into());
                }
            }
            "launch" => {
                if !self.exe.is_file() || ui.get_key().trim().is_empty() {
                    ui.set_note(
                        "Choose Spotify’s Soloist executable and enter your personal API key."
                            .into(),
                    );
                    return;
                }
                self.stop(ui);
                let key = ui.get_key().trim().to_owned();
                ui.set_key("".into());
                ui.set_status("Starting Soloist…".into());
                ui.set_running(true);
                self.session = Some(soloist::Session::new(
                    self.exe.clone(),
                    key,
                    home().join("soloist"),
                ));
            }
            "stop" => self.stop(ui),
            "uri" => {
                if let Some(uri) = soloist::uri(ui.get_uri().as_str()) {
                    self.send(json!({"command":"play","uri":uri}));
                } else {
                    ui.set_note(
                        "Enter a valid Spotify track, album, episode or playlist link.".into(),
                    );
                }
            }
            _ if self.session.is_some() => {
                let command = if cmd == "toggle" {
                    if self.now.playing { "pause" } else { "play" }
                } else {
                    cmd
                };
                self.send(json!({"command":command}));
            }
            _ => ui.set_note("Start Soloist to control playback.".into()),
        }
    }
    fn adjust(&self, ui: &App, seek: bool, f: f32) {
        if seek {
            if self.now.length > 0. {
                self.send(json!({"command":"seek","position_ms":(self.now.length*f*1000.) as u64}));
            }
        } else {
            ui.set_volume(f);
            self.send(json!({"command":"set_volume","volume":(f*100.).round() as u32}));
        }
    }
    fn tick(&mut self, ui: &App) {
        let (position, length) = if let Some(s) = &self.session {
            let time = Instant::now();
            if let Some(last) = self.last.replace(time) {
                if self.now.playing {
                    self.now.position += (time - last).as_secs_f32();
                }
            }
            for v in s.events.try_iter() {
                if let Some(e) = v["failure"].as_str() {
                    ui.set_note(e.into());
                    self.stop(ui);
                    return;
                }
                self.now.update(&v);
                if let Some(e) = self.now.error.take() {
                    ui.set_note(e.into());
                }
                ui.set_online(self.now.online);
                ui.set_status(
                    if self.now.online {
                        "Connected to Spotify"
                    } else {
                        "Ready to pair"
                    }
                    .into(),
                );
                ui.set_song(if self.now.name.is_empty() {
                    "Spotify Soloist".into()
                } else {
                    self.now.name.clone().into()
                });
                ui.set_detail(self.now.artist.clone().into());
                ui.set_playing(self.now.playing);
                if let Some(vol) = self.now.volume.take() {
                    ui.set_volume(vol);
                }
            }
            (self.now.position, self.now.length)
        } else {
            return;
        };
        ui.set_progress(if length > 0. {
            (position / length).clamp(0., 1.)
        } else {
            0.
        });
        ui.set_elapsed(clock(position));
        ui.set_duration(clock(length));
    }
}
fn main() -> Result<(), slint::PlatformError> {
    let ui = App::new()?;
    let state = Rc::new(RefCell::new(State::default()));
    let timer = Rc::new(Timer::default());
    let weak = ui.as_weak();
    let session_state = state.clone();
    ui.on_action(move |action| {
        let Some(app) = weak.upgrade() else { return };
        let mut s = session_state.borrow_mut();
        s.action(&app, action.as_str());
        if s.session.is_none() {
            timer.stop();
        } else if !timer.running() {
            let weak = app.as_weak();
            let view_state = session_state.clone();
            let task = Rc::downgrade(&timer);
            timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
                if let Some(app) = weak.upgrade() {
                    let mut s = view_state.borrow_mut();
                    s.tick(&app);
                    if s.session.is_none() {
                        if let Some(t) = task.upgrade() {
                            t.stop()
                        }
                    }
                }
            });
        }
    });
    let weak = ui.as_weak();
    ui.on_adjust(move |seek, f| {
        if let Some(app) = weak.upgrade() {
            state.borrow().adjust(&app, seek, f);
        }
    });
    #[cfg(feature = "smoke")]
    {
        let app = ui.as_weak();
        Timer::single_shot(Duration::from_secs(5), move || {
            let ui = app.unwrap();
            let image = ui.window().take_snapshot().unwrap();
            let base = "setup";
            let mut data = format!("P6\n{} {}\n255\n", image.width(), image.height()).into_bytes();
            for pixel in image.as_bytes().chunks_exact(4) {
                data.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(format!(".tools/{base}.ppm"), data).unwrap();
            std::fs::write(
                format!(".tools/{base}.txt"),
                format!(
                    "{} {} {} {} {}",
                    ui.get_song(),
                    ui.get_detail(),
                    ui.get_elapsed(),
                    ui.get_playing(),
                    ui.get_note()
                ),
            )
            .unwrap();
            slint::quit_event_loop().unwrap();
        });
    }
    ui.run()
}
