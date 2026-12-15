slint::slint! {
import { ListView } from "std-widgets.slint";
export struct Song {title:string,detail:string,uri:string,playlist:bool}

component Action inherits Rectangle {
    in property <string> label;
    in property <bool> primary;
    callback tapped;
    height: 40px;
    border-radius: 10px;
    background: primary ? (area.has-hover ? #d5ff95 : #b9ef64) : (area.has-hover ? #373b40 : #292c31);
    HorizontalLayout {
        height: parent.height; padding-left: 15px; padding-right: 15px; spacing: 8px; alignment: center;
        Text { vertical-alignment: center; text: root.label; height: 40px; font-size: 14px; font-weight: 600; color: root.primary ? #11150f : #f5f5f5; }
    }
    area := TouchArea { mouse-cursor: pointer; clicked => { root.tapped(); } }
}
component Field inherits Rectangle {
    in-out property <string> value <=> entry.text;
    in property <string> hint;
    in property <bool> secret;
    callback change(string);
    callback submit;
    height: 40px; border-radius: 9px; background: #191b1f; border-width: 1px;
    border-color: entry.has-focus ? #b9ef64 : #34373c;
    Text { x: 14px; text: entry.text == "" ? root.hint : ""; color: #95999f; font-size: 14px; }
    entry := TextInput { x: 14px; width: parent.width - 28px; height: 100%; vertical-alignment: center;
        single-line: true; input-type: root.secret ? password : text; font-size: 14px; color: white;
        edited => { root.change(self.text); } accepted => { root.submit(); }
    }
}
component Bar inherits Rectangle {
    in property <float> fraction;
    callback move(float);
    height: 22px;
    Rectangle { y: 9px; height: 4px; border-radius: 2px; background: #3b3d43;
        Rectangle { x: 0px; width: parent.width * root.fraction; border-radius: 2px; background: #b9ef64; }
    }
    if drag.has-hover: Rectangle { x: (root.width - self.width) * root.fraction; width: 10px; height: 10px; border-radius: 5px; background: white; }
    drag := TouchArea { mouse-cursor: pointer;
        clicked => { root.move(max(0,min(1,self.mouse-x / self.width))); }
        moved => { if self.pressed { root.move(max(0,min(1,self.mouse-x / self.width))); } }
    }
}
component Symbol inherits Rectangle {
    in property <image> icon;
    in property <bool> big;
    callback tap;
    width: big ? 42px : 32px; height: self.width; border-radius: self.width / 2;
    background: big ? (a.has-hover ? #d5ff95 : #b9ef64) : (a.has-hover ? #34373c : transparent);
    Image { width: root.big ? 21px : 17px; height: self.width; source: root.icon; colorize: root.big ? #111410 : #ededed; }
    a := TouchArea { mouse-cursor: pointer; clicked => {root.tap();} }
}
export component App inherits Window {
    title: "Veloce"; icon: @image-url("app-icon.png"); background: #101114;
    preferred-width: 810px; preferred-height: 570px; min-width: 740px; min-height: 540px;
    default-font-size: 14px;
    in property <string> song: "Nothing playing";
    in property <string> detail: "Spotify Soloist";
    in property <bool> playing;
    in property <float> progress;
    in property <float> volume: 0.65;
    in property <string> elapsed: "0:00";
    in property <string> duration: "0:00";
    in property <string> note;
    in property <string> status: "Not connected";
    in property <bool> online;
    in property <bool> running;
    in property <bool> attached;
    in property <bool> starting;
    in property <bool> has-tray;
    in property <bool> saved;
    in-out property <bool> remember;
    in property <string> quality;
    in property <string> binary;
    in-out property <string> key;
    in-out property <string> uri;
    in-out property <bool> library;
    in-out property <string> client;
    in-out property <string> search;
    in-out property <string> collection;
    in property <[Song]> rows;
    in property <bool> signed-in;
    in property <bool> busy;
    in property <string> message;
    in property <string> section;
    in property <int> page: 1;
    in property <bool> more;
    callback browse(string);
    callback action(string);
    callback adjust(bool,float);
    Rectangle {
        y: 0px; height: parent.height - 102px;
        main := Rectangle {
            HorizontalLayout { x: 36px; y: 26px; height: 34px; spacing: 10px; alignment: start;
                Rectangle { width: 40px; height: 34px;
                    Image { source: @image-url("app-icon.png"); width: 44px; height: 44px; }
                }
                Text { height: 34px; vertical-alignment: center; text: "Veloce"; color: #fbfbfc; font-size: 23px; font-weight: 700; }
                Text { height: 34px; vertical-alignment: center; text: "ALPHA"; color: #b9ef64; font-size: 11px; font-weight: 600; letter-spacing: 1.5px; }
            }
            Text { y: 26px; height: 34px; vertical-alignment: center; x: parent.width - self.width - 36px; text: root.online ? "Soloist connected" : root.running ? "Connecting" : "Soloist offline"; color: root.online ? #b9ef64 : #abb2bd; font-size: 13px; }
            Action { x: 224px; y: 23px; width: 136px; label: root.library ? "Player" : "Your library"; tapped => {root.library = !root.library;} }
            if root.saved && !root.library && !root.starting: Action { x: 371px; y: 23px; width: 139px; label: "Forget setup"; tapped => {root.action("forget");} }
            if root.library && !root.signed-in: VerticalLayout { x: 36px; y: 83px; height: parent.height - 132px; width: parent.width - 72px; spacing: 15px; alignment: center;
                Text { text: "Connect your library"; color: white; font-size: 25px; font-weight: 600; }
                Text { text: "Use a Spotify Web API app with this redirect URI. Your client ID is separate from your Soloist key."; color: #b8bfc2; wrap: word-wrap; }
                TextInput { text: "http://127.0.0.1:43871/callback"; color: #b9ef64; read-only: true; single-line: true; height: 23px; }
                HorizontalLayout { height: 40px; spacing: 9px;
                    Action { width: 156px; label: "Open dashboard"; tapped => {root.action("dashboard");} }
                    Field { horizontal-stretch: 1; hint: "Web API client ID"; value <=> root.client; submit => {root.browse("login");} }
                    Action { width: 112px; label: root.busy ? "Cancel" : "Sign in"; primary: !root.busy; tapped => {root.browse(root.busy ? "cancel" : "login");} }
                }
                Text { text: root.message; color: #e2cc99; wrap: word-wrap; }
            }
            if root.library && root.signed-in: Rectangle { x: 30px; width: parent.width - 60px; y: 80px; height: parent.height - 128px;
                HorizontalLayout { y: 0px; height: 40px; spacing: 7px;
                    Action { label: "Liked"; primary: root.section=="liked"; tapped => {root.browse("liked");} }
                    Action { label: "Albums"; primary: root.section=="albums"; tapped => {root.browse("albums");} }
                    Action { label: "Playlists"; primary: root.section=="playlists"; tapped => {root.browse("playlists");} }
                    Field { horizontal-stretch: 1; hint: "Search Spotify"; value <=> root.search; submit => {root.browse("search");} }
                    Action { label: "Search"; primary: root.section=="search"; tapped => {root.browse("search");} }
                    Action { label: "Sign out"; tapped => {root.browse("logout");} }
                }
                Text { color: #cbd0d6; text: root.message; wrap: word-wrap; horizontal-alignment: center; }
                ListView { y: 48px; height: parent.height - 97px;
                    for row in root.rows: Rectangle { height: 46px; background: #181b1f; border-width: 1px; border-color: #101114; border-radius: 8px;
                        Text { x: 13px; width: parent.width * 0.45; text: row.title; overflow: elide; color: white; }
                        Text { x: parent.width * 0.48; width: parent.width * 0.29; text: row.detail; overflow: elide; color: #a9b0bb; font-size: 12px; }
                        if row.playlist: Action { x: parent.width - 151px; width: 71px; label: "Open"; tapped => {root.collection = row.uri;root.browse("collection");} }
                        Action { x: parent.width - 74px; width: 69px; label: "Play"; tapped => {root.uri=row.uri; if root.online {root.action("uri");} else {root.library=false;root.action("offline");}} }
                    }
                }
                HorizontalLayout { y: parent.height - 41px; height: 40px; spacing: 15px; alignment: center;
                    if root.page > 1: Action { label:"Previous"; tapped => {root.browse("back");} }
                    Text { color: #abb2bd; text: (root.section=="collection" ? "Playlist   /   " : "")+"Page "+root.page; height: 40px; vertical-alignment: center; }
                    if root.more: Action { label:"Next"; tapped => {root.browse("next");} }
                }
            }
            if !root.library && !root.running: Rectangle {
                x: 36px; y: 84px; width: parent.width - 72px; height: parent.height - 137px;
                Rectangle { y: 0px; width: parent.width; height: 39%; background: #1c2020; border-radius: 16px; clip: true;
                    Image { source: @image-url("vinyl.svg"); width: parent.width * 0.42; height: parent.height * 0.95; x: parent.width - self.width - 10px; image-fit: contain; }
                    Text { x: 24px; y: parent.height * 0.23; text: "Spotify Soloist"; font-size: 24px; font-weight: 700; color: #f8faf8; }
                    Text { x: 24px; y: parent.height * 0.53; width: parent.width * 0.51; text: "Play on this computer with Spotify Connect. Requires Premium and a personal Soloist key."; wrap: word-wrap; color: #b8bfc2; }
                }
                VerticalLayout { y: parent.height * 0.39 + 14px; height: parent.height * 0.61 - 14px; spacing: 9px; alignment: center;
                    HorizontalLayout { spacing: 12px; height: 40px;
                        Action { width: 180px; label: "1    Get Soloist"; tapped => {root.action("docs");} }
                        Action { horizontal-stretch: 1; label: root.binary == "" ? "2    Choose Soloist executable" : root.binary; tapped => {root.action("binary");} }
                    }
                    HorizontalLayout { height: 40px; spacing: 12px;
                        Field { horizontal-stretch: 1; hint: "3    Personal Soloist API key"; value <=> root.key; secret: true; submit => {root.action("launch");} }
                        if root.has-tray: Action { width: 126px; label: root.starting ? "Starting…" : "Start in tray"; tapped => {root.action("tray");} }
                        Action { width: 134px; label: "Start Soloist"; primary: true; tapped => {root.action("launch");} }
                    }
                    if root.has-tray: Rectangle { height: 21px;
                        Rectangle { x: 1px; width: 17px; height: 17px; border-radius: 4px; border-width: 1px; border-color: root.remember ? #b9ef64 : #89909c; background: root.remember ? #b9ef64 : transparent;
                            Text { text: root.remember ? "✓" : ""; color: #101114; horizontal-alignment: center; font-weight: 700; }
                        }
                        Text { x: 27px; text: "Remember my key on this PC and start Soloist when I open Veloce"; color: #e3e6e9; font-size: 13px; }
                        TouchArea { mouse-cursor: pointer; clicked => { if !root.starting {root.remember = !root.remember;} } }
                    }
                    Text { text: root.remember ? "Windows encrypts saved setup. Local processes may still see the key during playback." : "Key used for this session only. Local processes may see it during playback."; color: #a0a3ab; wrap: word-wrap; font-size: 12px; }
                    if root.has-tray: Text { text: "Tray mode closes this window. Reopen Veloce to browse music while playback continues."; color: #a0a3ab; wrap: word-wrap; font-size: 12px; }
                }
            }
            if !root.library && root.running: VerticalLayout { x: 36px; width: parent.width - 72px; spacing: 16px; alignment: center;
                Text { text: root.status; color: #b9ef64; font-size: 22px; font-weight: 600; wrap: word-wrap; }
                Text { text: root.attached ? "Using the running Soloist player. Closing this window leaves playback running." : "In Spotify, select Veloce from the device list. You can also paste a Spotify track, album or playlist link here after pairing."; color: #bec2ca; wrap: word-wrap; }
                HorizontalLayout { height: 40px; spacing: 10px;
                    Field { hint: "Spotify link or URI"; value <=> root.uri; submit => {root.action("uri");} }
                    Action { label: "Play"; width: 96px; primary: true; tapped => {root.action("uri");} }
                }
                Action { width: 143px; label: root.attached ? "Disconnect" : "Stop Soloist"; tapped => {root.action("stop");} }
            }
            Text { x: 36px; y: parent.height - 43px; width: parent.width - 72px; height: 38px; wrap: word-wrap; text: root.note; color: #e2cc99; font-size: 13px; }
        }
    }
    Rectangle { y: parent.height - 102px; height: 102px; background: #191b1f;
        Rectangle { y: 0px; height: 1px; background: #2e3136; }
        Rectangle { x: 22px; width: 48px; height: 48px; border-radius: 9px; background: #2b3031;
            Image { source: @image-url("music.svg"); width: 22px; height: 22px; colorize: #b9ef64; }
        }
        Text { x: 82px; y: 29px; width: parent.width * 0.29 - 88px; text: root.song; color: white; font-weight: 600; overflow: elide; }
        Text { x: 82px; y: 53px; width: parent.width * 0.29 - 88px; text: root.detail; color: #a7adb6; font-size: 12px; overflow: elide; }
        HorizontalLayout { y: 15px; height: 42px; alignment: center; spacing: 13px;
            Rectangle { width: 32px; height: 42px; Symbol { icon: @image-url("prev.svg"); tap => {root.action("skip_prev");} } }
            Symbol { big: true; icon: root.playing ? @image-url("pause.svg") : @image-url("play.svg"); tap => {root.action("toggle");} }
            Rectangle { width: 32px; height: 42px; Symbol { icon: @image-url("next.svg"); tap => {root.action("skip_next");} } }
        }
        HorizontalLayout { y: 63px; height: 22px; width: parent.width * 0.41; spacing: 8px;
            Text { vertical-alignment: center; text: root.elapsed; color: #b5b9c0; font-size: 12px; }
            Bar { fraction: root.progress; move(v) => {root.adjust(true,v);} }
            Text { vertical-alignment: center; text: root.duration; color: #b5b9c0; font-size: 12px; }
        }
        if root.quality != "": Text { x: parent.width - 207px; y: 12px; width: 181px; horizontal-alignment: right; text: root.quality; font-size: 12px; color: #b9ef64; }
        HorizontalLayout { x: parent.width - 166px; width: 140px; height: 22px; spacing: 11px;
            Image { source: @image-url("speaker.svg"); width: 19px; colorize: #d1d4db; }
            Bar { fraction: root.volume; move(v) => {root.adjust(false,v);} }
        }
    }
}
}
