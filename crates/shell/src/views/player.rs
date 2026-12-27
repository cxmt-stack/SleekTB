//! What is playing, full size: the cover, the controls, the volume, and the lyrics in time with the song.
use super::bar::music_color;
use crate::state::*;
use crate::ui::*;
use smooth_core::date::countdown;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

pub const SIZE: (f32, f32) = (820.0, 470.0);
const PAD: f32 = 24.0;
const COVER: f32 = 240.0;

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let Some(t) = &st.track else {
        return ui.empty(a, g::PLAY, tr("Nothing is playing"), "");
    };
    let tint = music_color(st);
    ui.p.fill_gradient(ui.p.area(), 28.0, &[(0.0, tint.alpha(0.30)), (1.0, tint.alpha(0.06))], true);
    let close = rect(a.right() - 30.0, a.y - 6.0, 30.0, 30.0);
    ui.icon_button(close, g::CLOSE, tr("Close"), Act::Close);
    let mut left = a.cut_left(COVER);
    a.cut_left(PAD + 8.0);
    let cover = left.cut_top(COVER);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 18.0, 1.0),
        None => {
            ui.p.fill(cover, 18.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(72.0, 72.0));
        }
    }
    left.cut_top(14.0);
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, left.cut_top(24.0), 17.0, 600, c.text);
    ui.text(artist, left.cut_top(20.0), 13.0, 400, c.dim);
    left.cut_top(10.0);
    // Where it is.
    let now = t.now();
    let line = left.cut_top(16.0);
    if t.duration > 0.0 {
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.5, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
    }
    let mut times = left.cut_top(18.0);
    if t.duration > 0.0 {
        ui.text(&countdown(now as i64), times.cut_left(60.0), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), times.cut_right(60.0), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    super::home::transport_keys(ui, left.cut_top(40.0), t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    left.cut_top(8.0);
    let vol = left.cut_top(30.0);
    ui.slider(vol, if st.sound.muted { 0.0 } else { st.sound.volume }, Some(super::bar::volume_glyph(st)), tr("Volume"), Slide::Volume);
    lyrics(ui, a);
}

fn lyrics(ui: &mut Ui, a: Rect) {
    let st = ui.st;
    let Some(t) = &st.track else { return };
    if !st.cfg.home.lyrics {
        let mid = a.center(a.w, 120.0);
        ui.empty(rect(mid.x, mid.y, mid.w, 70.0), g::TEXT, tr("Lyrics are off"), tr("They come from lrclib.net, which then hears the title and artist of each song"));
        let b = rect(a.cx() - 90.0, mid.bottom() - 40.0, 180.0, 34.0);
        ui.button(b, None, tr("Show lyrics"), Kind::Primary, Act::Set(std::rc::Rc::new(|c| c.home.lyrics = true)));
        return;
    }
    let found = st.lyrics.as_ref().filter(|l| l.0 == lyrics_key(t));
    let got = match found {
        None => return ui.empty(a, g::TEXT, tr("Looking for lyrics…"), ""),
        Some((_, None)) => return ui.empty(a, g::TEXT, tr("No lyrics for this song"), "lrclib.net"),
        Some((_, Some(l))) => l,
    };
    if got.instrumental && got.synced.is_empty() && got.plain.is_empty() {
        return ui.empty(a, g::PLAY, tr("Instrumental"), "");
    }
    if got.synced.is_empty() {
        // Without times: the words, to scroll through.
        ui.out.body = Some((a, got.plain.len() as f32 * 28.0 + 20.0));
        return;
    }
    // All of them, scrolled so that the line being sung stays in the middle; the compositor glides to the next.
    ui.out.body = Some((a, PAD_LINES * 2.0 + got.synced.len() as f32 * ROW));
}

/// Room above the first line and below the last, so that they too can stand in the middle.
pub const PAD_LINES: f32 = 200.0;
pub const ROW: f32 = 40.0;

/// Where the line being sung lies in the scrolled lyrics, to keep it in the middle.
pub fn now_at(st: &State) -> Option<f32> {
    let t = st.track.as_ref()?;
    let (_, Some(l)) = st.lyrics.as_ref().filter(|l| l.0 == lyrics_key(t))? else { return None };
    if l.synced.is_empty() {
        return None;
    }
    let i = smooth_core::lyrics::line_at(&l.synced, (t.now() * 1000.0) as i64);
    // Before the first line the first one waits a little below the middle.
    Some(PAD_LINES + i.map_or(-1.0, |i| i as f32) * ROW + ROW / 2.0)
}

/// The scrolled words of lyrics without times.
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some((_, Some(l))) = &st.lyrics else { return };
    let mut a = ui.p.area();
    if !l.synced.is_empty() {
        let ms = st.track.as_ref().map_or(0, |t| (t.now() * 1000.0) as i64);
        let now = smooth_core::lyrics::line_at(&l.synced, ms).map_or(-1, |n| n as i32);
        for (i, (_, text)) in l.synced.iter().enumerate() {
            let r = rect(a.x, a.y + PAD_LINES + i as f32 * ROW, a.w, ROW);
            let text = if text.is_empty() { "♪" } else { text.as_str() };
            let off = (i as i32 - now).abs() as f32;
            if i as i32 == now {
                ui.text(text, r, 21.0, 700, c.text);
            } else {
                // Sung lines fade faster than those still to come.
                let k = if (i as i32) < now { 0.22 } else { 0.14 };
                ui.text(text, r.inset(0.0, 4.0), 16.0, 500, c.dim.alpha((1.0 - off * k).max(0.18)));
            }
        }
        return;
    }
    for line in &l.plain {
        ui.text(if line.is_empty() { " " } else { line }, a.cut_top(28.0), 15.0, 500, c.text);
    }
}

/// What a song is known by, for its lyrics.
pub fn lyrics_key(t: &smooth_platform::media::Track) -> String {
    format!("{}\n{}", t.artist, t.title)
}
