slint::slint! {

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
    title: "Veloce"; background: #101114;
    preferred-width: 980px; preferred-height: 640px; min-width: 780px; min-height: 550px;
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
    in property <string> binary;
    in-out property <string> key;
    in-out property <string> uri;
    callback action(string);
    callback adjust(bool,float);
    Rectangle {
        y: 0px; height: parent.height - 102px;
        main := Rectangle {
            HorizontalLayout { x: 36px; y: 26px; height: 34px; spacing: 10px; alignment: start;
                Rectangle { width: 34px; border-radius: 10px; background: #b9ef64;
                    Image { source: @image-url("flash.svg"); width: 21px; height: 21px; colorize: #111511; }
                }
                Text { height: 34px; vertical-alignment: center; text: "Veloce"; color: #fbfbfc; font-size: 23px; font-weight: 700; }
                Text { height: 34px; vertical-alignment: center; text: "ALPHA"; color: #b9ef64; font-size: 11px; font-weight: 600; letter-spacing: 1.5px; }
            }
            Text { y: 26px; height: 34px; vertical-alignment: center; x: parent.width - self.width - 36px; text: root.online ? "Soloist connected" : root.running ? "Connecting" : "Soloist offline"; color: root.online ? #b9ef64 : #abb2bd; font-size: 13px; }
            if !root.running: Rectangle {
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
                        Action { width: 150px; label: "Start Soloist"; primary: true; tapped => {root.action("launch");} }
                    }
                    Text { text: "Key used for this session only. It can be visible to local process inspectors."; color: #a0a3ab; wrap: word-wrap; font-size: 12px; }
                }
            }
            if root.running: VerticalLayout { x: 36px; width: parent.width - 72px; spacing: 16px; alignment: center;
                Text { text: root.status; color: #b9ef64; font-size: 22px; font-weight: 600; wrap: word-wrap; }
                Text { text: "In Spotify, select Veloce from the device list. You can also paste a Spotify track, album or playlist link here after pairing."; color: #bec2ca; wrap: word-wrap; }
                HorizontalLayout { height: 40px; spacing: 10px;
                    Field { hint: "Spotify link or URI"; value <=> root.uri; submit => {root.action("uri");} }
                    Action { label: "Play"; width: 96px; primary: true; tapped => {root.action("uri");} }
                }
                Action { width: 143px; label: "Stop Soloist"; tapped => {root.action("stop");} }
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
        HorizontalLayout { x: parent.width - 166px; width: 140px; height: 22px; spacing: 11px;
            Image { source: @image-url("speaker.svg"); width: 19px; colorize: #d1d4db; }
            Bar { fraction: root.volume; move(v) => {root.adjust(false,v);} }
        }
    }
}
}
