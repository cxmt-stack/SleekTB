//! A voice call in Discord: the microphone, the sound of the call, and where it is heard.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;

const W: f32 = 380.0;
const PAD: f32 = 18.0;

pub fn size(st: &State) -> (f32, f32) {
    // Signed in, Discord's own outputs are chosen on its row; Windows' list would only confuse.
    let list = if st.discord.signed_in { 0.0 } else { 26.0 + st.sound.devices.len() as f32 * 42.0 };
    (W, PAD * 2.0 + 44.0 + 12.0 + 2.0 * 60.0 + list + 10.0 + 36.0)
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
    let sub = match &st.discord.channel {
        Some(ch) if !ch.is_empty() => format!("{} · {ch}", tr("In a call")),
        _ => tr("In a call").to_string(),
    };
    ui.text(&sub, rect(head.x, head.y + 23.0, head.w, 18.0), 12.0, 400, c.good);
    a.cut_top(12.0);
    let ((mic_off, mic), (deaf, sound)) = (st.call_mic(), st.call_sound());
    let own = st.discord.signed_in;
    let rows = [
        (
            if mic_off { g::MUTE } else { g::MIC },
            tr("Microphone"),
            match (mic_off, own) {
                (true, true) => tr("Muted in Discord"),
                (true, false) => tr("Muted for every app"),
                _ => tr("Others hear you"),
            },
            mic_off,
            mic,
        ),
        (
            if deaf { g::MUTE } else { g::HEADPHONES },
            if own { tr("Deafen") } else { tr("Sound of the call") },
            match (deaf, own) {
                (true, true) => tr("You hear nobody, and nobody hears you"),
                (true, false) => tr("Off"),
                (false, true) => tr("You hear the call"),
                _ => tr("On"),
            },
            deaf,
            sound,
        ),
    ];
    let name = |d: &smooth_core::discord::Devices| d.all.iter().find(|x| x.0 == d.chosen).map(|x| if x.0 == "default" { tr("As in Windows").to_string() } else { x.1.clone() });
    let devices = [own.then(|| name(&st.discord.input)).flatten(), own.then(|| name(&st.discord.output)).flatten()];
    let menus = [Menu::DiscordInput, Menu::DiscordOutput];
    for (((gl, title, sub, off, act), device), menu) in rows.into_iter().zip(devices).zip(menus) {
        let sub = match device {
            Some(d) => format!("{sub} · {d}"),
            None => sub.to_string(),
        };
        let sub = sub.as_str();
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
        if own {
            // Right-click, or this, chooses the device in Discord.
            let more = rect(r.right() - 40.0, r.cy() - 15.0, 30.0, 30.0);
            ui.p.icon(g::DOWN, more, 11.0, c.dim);
        }
        let s = ui.spot(r, title, 14.0, act);
        s.role = Role::Toggle(!off);
        if own {
            s.alt = Act::Open(What::Menu(menu.clone()));
            s.tip = Some(tr("Right-click to choose the device").into());
            let more = rect(r.right() - 40.0, r.cy() - 15.0, 30.0, 30.0);
            ui.spot(more, tr("Choose the device"), 15.0, Act::Open(What::Menu(menu)));
        }
    }
    let windows: &[smooth_platform::audio::Device] = if own { &[] } else { &st.sound.devices };
    if !own {
        ui.text(tr("Listen on"), a.cut_top(26.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    }
    for d in windows {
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
    let [left, go] = a.cut_top(36.0).columns(2, 8.0)[..] else { return };
    if own {
        ui.button(left, Some(g::CLOSE), tr("Hang up"), Kind::Normal, Act::HangUp);
    } else if st.cfg.feeds.discord.is_empty() {
        ui.button(left, Some(g::LINK), tr("Connect Discord"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
    } else {
        ui.button(left, Some(g::MIC), tr("Microphones"), Kind::Normal, Act::Url("ms-settings:sound".into()));
    }
    ui.button(go, Some(g::WINDOW), tr("Go to the call"), Kind::Primary, st.voice_app().map_or(Act::None, Act::App));
}
