//! Small Windows-only host. No Slint backend is initialized in this process.
use crate::{
    home,
    soloist::{self, Now, Session},
};
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
use windows_sys::core::w;

const CALLBACK: u32 = WM_APP + 5;
const SHOW_MENU: u32 = WM_APP + 6;
const EXIT: u32 = WM_APP + 7;
const RESTORE: u32 = WM_APP + 8;
static TASKBAR_CREATED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
const ERROR: &str = "Cannot start the tray player. Check the Soloist file and key.";
const NO_WINDOW: u32 = 0x08000000;
type Result<T> = std::result::Result<T, &'static str>;

// The path and key travel through a one-use anonymous pipe, never a temp file.
pub fn launch(exe: PathBuf, key: String) -> Result<()> {
    let mut child = Command::new(std::env::current_exe().map_err(|_| ERROR)?)
        .arg("--tray-worker")
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ERROR)?;
    let data = serde_json::to_vec(&(exe, key)).map_err(|_| ERROR)?;
    child
        .stdin
        .take()
        .ok_or(ERROR)?
        .write_all(&data)
        .map_err(|_| ERROR)?;
    let mut reply = String::new();
    BufReader::new(child.stdout.take().ok_or(ERROR)?)
        .read_line(&mut reply)
        .map_err(|_| ERROR)?;
    if reply.trim() == "ready" {
        return Ok(());
    }
    let _ = child.wait();
    Err(ERROR)
}

pub fn dispatch(mode: &str) {
    let result = run(mode);
    if mode == "--tray-worker" {
        if result.is_err() {
            let _ = writeln!(std::io::stdout(), "failed");
        }
    } else if let Err(e) = result {
        if mode == "--tray-check" {
            std::process::exit(2);
        }
        // A tray invoked directly has no parent window to report failures to.
        unsafe {
            MessageBoxW(
                null_mut(),
                wide(e).as_ptr(),
                w!("Veloce"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Forward shell callbacks to the message loop. No Rust state is accessed
    // reentrantly while TrackPopupMenu runs its own nested message pump.
    unsafe {
        match msg {
            m if m != 0 && TASKBAR_CREATED.get() == Some(&m) => {
                PostMessageW(hwnd, RESTORE, 0, 0);
                0
            }
            CALLBACK if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU) => {
                PostMessageW(hwnd, SHOW_MENU, 0, 0);
                0
            }
            WM_CLOSE => {
                PostMessageW(hwnd, EXIT, 0, 0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

struct Icon(NOTIFYICONDATAW);
impl Icon {
    fn create() -> Result<Self> {
        // The window and its message loop live on this thread. LoadIconW
        // returns a shared resource; Windows owns the icon handle.
        unsafe {
            let instance = GetModuleHandleW(null());
            let cls = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: w!("VeloceTrayHost"),
                ..Default::default()
            };
            if RegisterClassW(&cls) == 0 {
                return Err(ERROR);
            }
            let hwnd = CreateWindowExW(
                0,
                cls.lpszClassName,
                w!("Veloce"),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(ERROR);
            }
            let mut icon = Self(NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: CALLBACK,
                hIcon: LoadIconW(instance, 1usize as *const u16),
                ..Default::default()
            });
            let label = wide("Veloce • Spotify Connect");
            icon.0.szTip[..label.len()].copy_from_slice(&label);
            if icon.0.hIcon.is_null()
                || Shell_NotifyIconW(NIM_ADD, &icon.0) == 0
                || SetTimer(hwnd, 1, 500, None) == 0
            {
                return Err(ERROR);
            }
            Ok(icon)
        }
    }
    fn menu(&self, now: &Now, owned: bool) -> i32 {
        unsafe {
            let hwnd = self.0.hWnd;
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return 0;
            }
            let name = if now.name.is_empty() {
                "Veloce".to_owned()
            } else {
                now.name
                    .chars()
                    .take(60)
                    .collect::<String>()
                    .replace('&', "&&")
            };
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide(&name).as_ptr());
            if !now.quality().is_empty() {
                AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide(now.quality()).as_ptr());
            }
            AppendMenuW(menu, MF_STRING, 1, w!("Open Veloce"));
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            let flags = if now.online { MF_STRING } else { MF_GRAYED };
            AppendMenuW(
                menu,
                flags,
                2,
                if now.playing { w!("Pause") } else { w!("Play") },
            );
            AppendMenuW(menu, flags, 3, w!("Previous track"));
            AppendMenuW(menu, flags, 4, w!("Next track"));
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                menu,
                MF_STRING,
                5,
                if owned {
                    w!("Stop Soloist and exit")
                } else {
                    w!("Exit tray controls")
                },
            );
            let mut cursor = POINT::default();
            GetCursorPos(&mut cursor);
            SetForegroundWindow(hwnd);
            let choice = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                cursor.x,
                cursor.y,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(hwnd, WM_NULL, 0, 0);
            choice
        }
    }
}
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.0.hWnd, 1);
            Shell_NotifyIconW(NIM_DELETE, &self.0);
            DestroyWindow(self.0.hWnd);
        }
    }
}

fn run(mode: &str) -> Result<()> {
    let owned = mode == "--tray-worker";
    let check = mode == "--tray-check";
    let dir = home().join("soloist");
    let _lock = if check {
        None
    } else {
        fs::create_dir_all(&dir).map_err(|_| ERROR)?;
        let file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("tray.lock"))
            .map_err(|_| ERROR)?;
        file.try_lock()
            .map_err(|_| "Veloce is already in your system tray.")?;
        Some(file)
    };
    let session = if owned {
        let (exe, key): (PathBuf, String) =
            serde_json::from_reader(std::io::stdin().take(16384)).map_err(|_| ERROR)?;
        if key.is_empty()
            || !exe
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("soloist"))
        {
            return Err(ERROR);
        }
        Session::new(exe, key, dir)
    } else {
        let stream = soloist::existing(&dir).ok_or("Start Soloist in Veloce first.")?;
        Session::attach(stream)
    };
    let icon = Icon::create()?;
    TASKBAR_CREATED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    let mut now = Now::default();
    let mut ready = false;
    let started = Instant::now();
    loop {
        let mut msg = MSG::default();
        if unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } <= 0 {
            break;
        }
        match msg.message {
            WM_TIMER => {
                for v in session.events.try_iter() {
                    if v.get("failure").is_some() {
                        return Err("Soloist disconnected.");
                    }
                    if v["type"] == "ready" && !ready {
                        ready = true;
                        if owned {
                            let mut out = std::io::stdout().lock();
                            writeln!(out, "ready")
                                .and_then(|_| out.flush())
                                .map_err(|_| ERROR)?;
                        }
                    }
                    now.update(&v);
                }
                session.formats.update(&mut now);
                if !ready && started.elapsed() > Duration::from_secs(25) {
                    return Err(ERROR);
                }
                if check && started.elapsed() > Duration::from_secs(8) {
                    return if ready && now.online {
                        Ok(())
                    } else {
                        Err(ERROR)
                    };
                }
            }
            SHOW_MENU => match icon.menu(&now, owned) {
                1 => {
                    if let Ok(path) = std::env::current_exe() {
                        let _ = Command::new(path).spawn();
                    }
                }
                n @ 2..=4 => {
                    let command = match n {
                        2 if now.playing => "pause",
                        2 => "play",
                        3 => "skip_prev",
                        _ => "skip_next",
                    };
                    let _ = session
                        .send
                        .send(json!({"type":"command","command":command}));
                }
                5 => break,
                _ => {}
            },
            EXIT => break,
            RESTORE => unsafe {
                Shell_NotifyIconW(NIM_ADD, &icon.0);
            },
            _ => unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
    Ok(())
}
