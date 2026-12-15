use crate::{
    library::{Account, Page, View},
    window::{App, Song},
};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Browser {
    account: Arc<Mutex<Account>>,
    view: View,
}
impl Browser {
    pub fn navigate(&mut self, ui: &App, cmd: &str) {
        if ui.get_busy() {
            return;
        }
        ui.set_note("".into());
        if cmd == "logout" {
            *self = Self::default();
            ui.set_signed_in(false);
            ui.set_rows(Default::default());
            ui.set_search("".into());
            ui.set_client("".into());
            ui.set_message("".into());
            return;
        }
        let id = ui.get_client().to_string();
        let login = cmd == "login";
        match cmd {
            "next" => self.view.step(true),
            "back" => self.view.step(false),
            _ => {
                let kind = if login { "liked" } else { cmd };
                let query = if kind == "collection" {
                    ui.get_collection().to_string()
                } else {
                    ui.get_search().to_string()
                };
                self.view = View {
                    kind: kind.into(),
                    query,
                    offset: 0,
                };
            }
        }
        let account = self.account.clone();
        let view = self.view.clone();
        ui.set_section(view.kind.clone().into());
        ui.set_page((view.offset / 10 + 1) as i32);
        ui.set_rows(Default::default());
        ui.set_more(false);
        ui.set_message(
            if login {
                "Finish sign-in in your browser…"
            } else {
                "Loading…"
            }
            .into(),
        );
        ui.set_busy(true);
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let mut account = account.lock().unwrap_or_else(|e| e.into_inner());
            let result = if login { account.login(&id) } else { Ok(()) };
            let connected = result.is_ok();
            let response = result.and_then(|_| account.fetch(&view));
            drop(account);
            let _ = weak.upgrade_in_event_loop(move |app| {
                app.set_busy(false);
                app.set_signed_in(connected);
                match response {
                    Ok(Page { rows, more }) => {
                        app.set_more(more);
                        app.set_message(
                            if rows.is_empty() {
                                "No playable results on this page."
                            } else {
                                ""
                            }
                            .into(),
                        );
                        let rows: Vec<_> = rows
                            .into_iter()
                            .map(|r| Song {
                                playlist: r.uri.starts_with("spotify:playlist:"),
                                title: r.title.into(),
                                detail: r.detail.into(),
                                uri: r.uri.into(),
                            })
                            .collect();
                        app.set_rows(ModelRc::new(VecModel::from(rows)));
                    }
                    Err(e) => app.set_message(e.into()),
                }
            });
        });
    }
}
