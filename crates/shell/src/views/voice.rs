//! A voice call in Discord: the microphone, the sound of the call, and where it is heard.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;

const W: f32 = 380.0;
const PAD: f32 = 18.0;

pub fn size(st: &State) -> (f32, f32) {
    (W, PAD * 2.0 + 44.0 + 12.0 + 2.0 * 52.0 + 8.0 + 26.0 + st.sound.devices.len() as f32 * 42.0 + 10.0 + 40.0)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(exe) = st.voice() else { return };
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(44.0);
    ui.picture(&st.voice_icon(exe), head.cut_left(36.0).center(32.0, 32.0));
    head.cut_left(12.0);
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text("Discord", rect(head.x, head.y + 2.0, head.w, 22.0), 15.0, 600, c.text);
    ui.text(tr("In a call"), rect(head.x, head.y + 23.0, head.w, 18.0), 12.0, 400, c.good);
    a.cut_top(12.0);
    let mic_off = st.sound.mic_muted == Some(true);
    let rows = [
        (if mic_off { g::MUTE } else { g::MIC }, tr("Microphone"), if mic_off { tr("Muted for every app") } else { tr("Others hear you") }, mic_off, Act::Mic(!mic_off)),
        (if st.voice_deaf { g::MUTE } else { g::HEADPHONES }, tr("Sound of the call"), if st.voice_deaf { tr("Off") } else { tr("On") }, st.voice_deaf, Act::Deafen(!st.voice_deaf)),
    ];
    for (gl, title, sub, off, act) in rows {
        let r = a.cut_top(52.0);
        a.cut_top(8.0);
        ui.card(r);
        let mut q = r.inset(12.0, 8.0);
        let b = q.cut_left(36.0).center(36.0, 36.0);
        ui.p.circle(b.cx(), b.cy(), 18.0, if off { c.bad } else { c.accent.alpha(0.2) });
        ui.p.icon(gl, b, 15.0, if off { smooth_core::color::Color::WHITE } else { c.accent });
        q.cut_left(12.0);
        ui.text(title, rect(q.x, q.y + 1.0, q.w, 20.0), 13.5, 600, c.text);
        ui.text(sub, rect(q.x, q.y + 20.0, q.w, 16.0), 12.0, 400, if off { c.bad } else { c.dim });
        let s = ui.spot(r, title, 14.0, act);
        s.role = Role::Toggle(!off);
    }
    ui.text(tr("Listen on"), a.cut_top(26.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for d in &st.sound.devices {
        let mut r = a.cut_top(42.0).inset(0.0, 2.0);
        let on = d.id == st.sound.device;
        if on {
            ui.p.fill(r, 11.0, c.accent.alpha(0.16));
        }
        ui.spot(r, &d.name, 11.0, Act::Output(d.id.clone())).role = Role::Radio(on);
        r.cut_left(10.0);
        ui.p.icon(if d.headphones { g::HEADPHONES } else { g::SPEAKER }, r.cut_left(22.0), 14.0, c.dim);
        r.cut_left(8.0);
        if on {
            ui.p.icon(g::CHECK, r.cut_right(30.0), 12.0, c.accent);
        }
        ui.text(&d.name, r, 13.0, 400, c.text);
    }
    a.cut_top(10.0);
    let [mics, go] = a.cut_top(36.0).columns(2, 8.0)[..] else { return };
    ui.button(mics, Some(g::MIC), tr("Microphones"), Kind::Normal, Act::Url("ms-settings:sound".into()));
    ui.button(go, Some(g::WINDOW), tr("Go to the call"), Kind::Primary, st.voice_app().map_or(Act::None, Act::App));
}
