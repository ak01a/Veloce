#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod browser;
mod library;
mod quality;
#[cfg(windows)]
mod setup;
mod soloist;
#[cfg(windows)]
mod tray;
#[path = "../ui/window.rs"]
mod window;
use serde_json::{Value, json};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{
    cell::RefCell,
    path::PathBuf,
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
    #[cfg(windows)]
    pending: Option<setup::Pending>,
}
impl State {
    fn clear(&mut self, ui: &App) {
        ui.set_quality("".into());
        ui.set_playing(false);
        ui.set_song("Nothing playing".into());
        ui.set_detail("Spotify Soloist".into());
        ui.set_progress(0.);
        ui.set_elapsed(clock(0.));
        ui.set_duration(clock(0.));
    }
    fn stop(&mut self, ui: &App) {
        self.session = None;
        #[cfg(windows)]
        {
            self.pending = None;
        }
        self.last = None;
        self.now = Default::default();
        ui.set_online(false);
        ui.set_running(false);
        ui.set_attached(false);
        self.clear(ui);
    }
    fn send(&self, mut v: Value) {
        v["type"] = json!("command");
        if let Some(s) = &self.session {
            let _ = s.send.send(v);
        }
    }
    fn action(&mut self, ui: &App, cmd: &str) {
        if ui.get_starting() {
            return;
        }
        ui.set_note("".into());
        match cmd {
            #[cfg(windows)]
            "forget" => {
                self.pending = None;
                match setup::forget() {
                    Ok(()) => {
                        ui.set_saved(false);
                        ui.set_remember(false);
                        ui.set_note("Saved setup removed. Current playback is unchanged.".into());
                    }
                    Err(e) => ui.set_note(e.into()),
                }
            }
            "binary" => {
                if let Some(path) = pick_soloist() {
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
            "docs" | "dashboard" => {
                let page = if cmd == "docs" {
                    "https://developer.spotify.com/documentation/soloist"
                } else {
                    "https://developer.spotify.com/dashboard"
                };
                if let Err(e) = library::open_browser(page) {
                    ui.set_note(e.into())
                }
            }
            "attach" => {
                if self.session.is_some() {
                    return;
                }
                if let Some(stream) = soloist::existing(&home().join("soloist")) {
                    self.session = Some(soloist::Session::attach(stream));
                    ui.set_running(true);
                    ui.set_attached(true);
                    ui.set_status("Connecting to the running player…".into());
                }
            }
            "launch" | "tray" | "restore" => {
                if self.session.is_some() || ui.get_starting() {
                    return;
                }
                if soloist::existing(&home().join("soloist")).is_some() {
                    self.action(ui, "attach");
                    return;
                }
                let manual = || (ui.get_key().trim().to_owned(), cmd == "tray");
                #[cfg(windows)]
                let (key, tray_mode) = if cmd == "restore" {
                    match setup::load() {
                        Ok((exe, key, tray)) => {
                            self.exe = exe;
                            ui.set_binary("Soloist selected".into());
                            (key, tray)
                        }
                        Err(e) => {
                            ui.set_note(e.into());
                            return;
                        }
                    }
                } else {
                    manual()
                };
                #[cfg(not(windows))]
                let (key, _) = manual();
                if !self.exe.is_file() || key.is_empty() {
                    ui.set_note(
                        "Choose Spotify’s Soloist executable and enter your personal API key."
                            .into(),
                    );
                    return;
                }
                self.stop(ui);
                #[cfg(windows)]
                if cmd != "restore" && ui.get_remember() {
                    match setup::Pending::prepare(&self.exe, &key, tray_mode) {
                        Ok(data) => self.pending = Some(data),
                        Err(e) => {
                            ui.set_note(e.into());
                            return;
                        }
                    }
                }
                ui.set_key("".into());
                #[cfg(windows)]
                if tray_mode {
                    let pending = self.pending.take();
                    ui.set_starting(true);
                    ui.set_note("Starting Soloist in the Windows tray…".into());
                    let weak = ui.as_weak();
                    let exe = self.exe.clone();
                    std::thread::spawn(move || {
                        let result = tray::launch(exe, key);
                        let _ = weak.upgrade_in_event_loop(move |app| {
                            app.set_starting(false);
                            match result {
                                Err(e) => app.set_note(e.into()),
                                Ok(()) => {
                                    if let Some(p) = pending {
                                        if p.save().is_err() {
                                            app.invoke_action("attach".into());
                                            app.set_note(
                                                "Tray started, but setup could not be saved."
                                                    .into(),
                                            );
                                            return;
                                        }
                                    }
                                    let _ = slint::quit_event_loop();
                                }
                            }
                        });
                    });
                    return;
                }
                ui.set_status("Starting Soloist…".into());
                ui.set_running(true);
                self.session = Some(soloist::Session::new(
                    self.exe.clone(),
                    key,
                    home().join("soloist"),
                ));
            }
            "stop" => self.stop(ui),
            "offline" => {
                ui.set_note("Start Soloist, then press Play to play the selected item.".into())
            }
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
                #[cfg(windows)]
                if v["type"] == "ready" {
                    if let Some(p) = self.pending.take() {
                        match p.save() {
                            Ok(()) => ui.set_saved(true),
                            Err(e) => ui.set_note(e.into()),
                        }
                    }
                }
                self.now.update(&v);
                if let Some(e) = self.now.error.take() {
                    ui.set_note(e.into());
                }
                ui.set_online(self.now.online);
                ui.set_status(
                    if self.now.online && self.now.active {
                        "Veloce is the active device"
                    } else if self.now.online {
                        "Select Veloce in Spotify Connect"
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
            s.formats.update(&mut self.now);
            if ui.get_quality().as_str() != self.now.quality() {
                ui.set_quality(self.now.quality().into());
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
fn pick_soloist() -> Option<String> {
    #[cfg(windows)]
    {
        // Windows shell extensions can stay resident for the whole process.
        // Isolate the chooser so their memory is released before Soloist starts.
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new(std::env::current_exe().ok()?)
            .arg("--choose-player")
            .creation_flags(0x08000000)
            .output()
            .ok()?;
        let path = String::from_utf8(out.stdout).ok()?;
        (out.status.success() && !path.is_empty()).then_some(path)
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "macos")]
        let out = std::process::Command::new("osascript")
            .args([
                "-e",
                "POSIX path of (choose file with prompt \"Choose Spotify Soloist\")",
            ])
            .output()
            .ok()?;
        #[cfg(target_os = "linux")]
        let out = std::process::Command::new("zenity")
            .args(["--file-selection", "--title=Choose Spotify Soloist"])
            .output()
            .or_else(|_| {
                std::process::Command::new("kdialog")
                    .arg("--getopenfilename")
                    .output()
            })
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
    }
}
fn main() -> Result<(), slint::PlatformError> {
    #[cfg(windows)]
    if let Some(mode) = std::env::args()
        .nth(1)
        .filter(|s| matches!(s.as_str(), "--tray-worker" | "--tray" | "--tray-check"))
    {
        tray::dispatch(&mode);
        return Ok(());
    }
    #[cfg(windows)]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--choose-player")) {
        use std::io::Write;
        if let Some(path) = tinyfiledialogs::open_file_dialog("Choose Spotify Soloist", "", None) {
            let _ = std::io::stdout().write_all(path.as_bytes());
        }
        return Ok(());
    }
    let ui = App::new()?;
    ui.set_has_tray(cfg!(windows));
    let browser = RefCell::new(browser::Browser::default());
    let weak = ui.as_weak();
    ui.on_browse(move |action| {
        if let Some(app) = weak.upgrade() {
            browser.borrow_mut().navigate(&app, action.as_str());
        }
    });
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
    #[cfg(not(feature = "smoke"))]
    {
        ui.invoke_action("attach".into());
        #[cfg(windows)]
        {
            ui.set_saved(setup::file().is_file());
            if !ui.get_running()
                && ui.get_saved()
                && !std::env::args_os().skip(1).any(|s| s == "--setup")
            {
                ui.invoke_action("restore".into());
            }
        }
    }
    #[cfg(feature = "smoke")]
    {
        let base = match std::env::args().nth(1).as_deref() {
            Some("quality") => {
                ui.set_saved(true);
                ui.set_running(true);
                ui.set_online(true);
                ui.set_playing(true);
                ui.set_status("Veloce is the active device".into());
                ui.set_song("Example track".into());
                ui.set_detail("Example artist".into());
                ui.set_elapsed("1:12".into());
                ui.set_duration("3:00".into());
                ui.set_progress(0.4);
                ui.set_quality("Lossless · FLAC · 44.1 kHz".into());
                "quality"
            }
            Some("login") => {
                ui.set_library(true);
                "login"
            }
            Some("library") => {
                ui.set_library(true);
                ui.set_signed_in(true);
                ui.set_section("playlists".into());
                let items = (1..=10)
                    .map(|i| window::Song {
                        title: format!("Example playlist {i}").into(),
                        detail: "playlist   Sample library".into(),
                        uri: "".into(),
                        playlist: true,
                    })
                    .collect::<Vec<_>>();
                ui.set_more(true);
                ui.set_rows(slint::ModelRc::new(slint::VecModel::from(items)));
                "library"
            }
            _ => "setup",
        };
        std::fs::create_dir_all(".tools").unwrap();
        let app = ui.as_weak();
        Timer::single_shot(Duration::from_secs(5), move || {
            let ui = app.unwrap();
            let image = ui.window().take_snapshot().unwrap();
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
