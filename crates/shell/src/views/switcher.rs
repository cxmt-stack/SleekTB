//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::SwitcherStyle;
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

/// A row of tiles this big, or as big as fits.
fn ribbon(n: usize, ctx: Ctx) -> (usize, f32) {
    let shown = n.clamp(1, 7);
    let w = ((ctx.w * 0.9 - 2.0 * PAD) / shown as f32).min(300.0);
    (shown, w)
}
/// The ones shown in a row that may be longer than the screen: those around the chosen one.
fn window_of(n: usize, shown: usize, selected: usize) -> std::ops::Range<usize> {
    let start = selected.saturating_sub(shown / 2).min(n.saturating_sub(shown));
    start..(start + shown).min(n)
}
const LIST_ROW: f32 = 44.0;
const ICON: f32 = 76.0;

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    match st.cfg.look.switcher {
        SwitcherStyle::Grid => {}
        SwitcherStyle::Ribbon => {
            let (shown, w) = ribbon(n, ctx);
            return (shown as f32 * w + 2.0 * PAD, w / 1.6 + HEAD + 2.0 * PAD + filter);
        }
        SwitcherStyle::Carousel => {
            let big = (ctx.w * 0.42).min(620.0);
            return ((ctx.w * 0.86).min(big * 2.4), big / 1.6 + HEAD + 2.0 * PAD + 26.0 + filter);
        }
        SwitcherStyle::List => return (460.0, (n.min(12) as f32 * LIST_ROW + 2.0 * PAD + filter).min(ctx.h * 0.8)),
        SwitcherStyle::Map => {
            let w = (ctx.w * 0.62).min(1100.0);
            return (w + 2.0 * PAD, w * ctx.h / ctx.w + 2.0 * PAD + 30.0 + filter);
        }
        SwitcherStyle::Icons => {
            let shown = n.min(((ctx.w * 0.9 - 2.0 * PAD) / ICON) as usize).max(1);
            return (shown as f32 * ICON + 2.0 * PAD, ICON + 30.0 + 2.0 * PAD + filter);
        }
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let n = st.switch.len();
    match st.cfg.look.switcher {
        SwitcherStyle::Grid => {
            let (cols, w, h) = grid(n, ui.ctx);
            let left = a.cx() - cols as f32 * w / 2.0;
            for i in 0..n {
                let (x, y) = cell(i, n, cols);
                tile(ui, i, rect(left + x * w, a.y + y * h, w, h).inset(4.0, 4.0), true);
            }
        }
        SwitcherStyle::Ribbon => {
            let (shown, w) = ribbon(n, ui.ctx);
            let left = a.cx() - shown as f32 * w / 2.0;
            for (k, i) in window_of(n, shown, st.selected).enumerate() {
                tile(ui, i, rect(left + k as f32 * w, a.y, w, a.h).inset(4.0, 4.0), true);
            }
        }
        SwitcherStyle::Carousel => {
            // The chosen one large in the middle, its neighbours smaller to each side.
            let mut name = a.cut_bottom(26.0);
            let big = (ui.ctx.w * 0.42).min(620.0);
            let at = |d: i32| {
                let wk = |k: i32| big * 0.62f32.powi(k);
                // Each neighbour tucks a quarter of itself under the one before.
                let off: f32 = (1..=d.abs()).map(|k| wk(k - 1) / 2.0 + wk(k) / 2.0 - wk(k) * 0.25).sum();
                let (w, h) = (wk(d.abs()), (big / 1.6 + HEAD) * 0.62f32.powi(d.abs()));
                let x = a.cx() + d.signum() as f32 * off;
                rect(x - w / 2.0, a.cy() - h / 2.0, w, h)
            };
            let sel = st.selected.min(n - 1) as i32;
            // Far ones first, so that nearer ones lie on top.
            for d in [-2, 2, -1, 1, 0] {
                let i = sel + d;
                if i < 0 || i >= n as i32 {
                    continue;
                }
                let r = at(d);
                if r.x < a.x - 1.0 || r.right() > a.right() + 1.0 {
                    continue;
                }
                tile(ui, i as usize, r.inset(4.0, 4.0), d == 0);
            }
            if let Some(win) = st.switch.get(sel as usize).and_then(|h| st.wins.iter().find(|x| x.hwnd == *h)) {
                let app = st.owner.get(&win.hwnd).map(|id| st.app_name(id)).unwrap_or_default();
                ui.center(&format!("{app} · {}", win.title), name.cut_top(22.0), 13.0, 600, c.text);
            }
        }
        SwitcherStyle::List => {
            let shown = window_of(n, ((a.h / LIST_ROW) as usize).max(1), st.selected);
            for (k, i) in shown.enumerate() {
                let hwnd = st.switch[i];
                let Some(win) = st.wins.iter().find(|x| x.hwnd == hwnd) else { continue };
                let id = st.owner.get(&hwnd).cloned().unwrap_or_default();
                let mut r = rect(a.x, a.y + k as f32 * LIST_ROW, a.w, LIST_ROW).inset(0.0, 2.0);
                let on = i == st.selected;
                if on {
                    ui.p.fill(r, 12.0, c.accent.alpha(0.2));
                }
                let s = ui.spot(r, &win.title, 12.0, Act::Window(hwnd));
                s.role = Role::Radio(on);
                r.cut_left(10.0);
                ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
                r.cut_left(12.0);
                if i < 9 {
                    ui.center(&(i + 1).to_string(), r.cut_right(28.0), 11.5, 600, c.faint);
                }
                let app = st.app_name(&id);
                ui.text(&win.title, rect(r.x, r.y + 3.0, r.w, 20.0), 13.0, if on { 600 } else { 400 }, c.text);
                ui.text(&app, rect(r.x, r.y + 21.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        SwitcherStyle::Map => {
            // The screen in small, every window where it really is.
            let mut name = a.cut_bottom(30.0);
            ui.p.fill(a, 14.0, c.well);
            // Back to front, and the chosen one on top of all.
            let order: Vec<usize> = (0..n).rev().filter(|i| *i != st.selected).chain((st.selected < n).then_some(st.selected)).collect();
            for (k, i) in order.into_iter().enumerate() {
                let hwnd = st.switch[i];
                let (x, y, w, h) = st.switch_places.get(&hwnd).copied().unwrap_or_else(|| {
                    // Minimised or unknown: in a row along the bottom.
                    let s = 0.16;
                    ((k as f32 * s * 1.05) % 0.9 + 0.02, 0.8, s, s * 0.8)
                });
                let r = rect(a.x + x.clamp(0.0, 1.0) * a.w, a.y + y.clamp(0.0, 1.0) * a.h, (w * a.w).max(40.0), (h * a.h).max(30.0));
                let r = rect(r.x.min(a.right() - r.w), r.y.min(a.bottom() - r.h), r.w.min(a.w), r.h.min(a.h)).inset(3.0, 3.0);
                map_tile(ui, i, r);
            }
            if let Some(win) = st.switch.get(st.selected).and_then(|h| st.wins.iter().find(|x| x.hwnd == *h)) {
                ui.center(&win.title, name.cut_bottom(24.0), 13.0, 600, c.text);
            }
        }
        SwitcherStyle::Icons => {
            let shown = n.min(((a.w) / ICON) as usize).max(1);
            let left = a.cx() - shown as f32 * ICON / 2.0;
            let mut name = a.cut_bottom(26.0);
            for (k, i) in window_of(n, shown, st.selected).enumerate() {
                let hwnd = st.switch[i];
                let Some(win) = st.wins.iter().find(|x| x.hwnd == hwnd) else { continue };
                let id = st.owner.get(&hwnd).cloned().unwrap_or_default();
                let r = rect(left + k as f32 * ICON, a.y, ICON, ICON).inset(5.0, 5.0);
                let on = i == st.selected;
                if on {
                    ui.p.fill(r, 18.0, c.accent.alpha(0.22));
                    ui.out.ring = Some((r, 18.0));
                }
                ui.picture(&IconRef::App(id), r.center(44.0, 44.0));
                let s = ui.spot(r, &win.title, 18.0, Act::Window(hwnd));
                s.role = Role::Radio(on);
                s.glow = None;
            }
            if let Some(win) = st.switch.get(st.selected).and_then(|h| st.wins.iter().find(|x| x.hwnd == *h)) {
                ui.center(&win.title, name.cut_top(24.0), 13.0, 600, c.text);
            }
        }
    }
}

/// One window: its icon, number and title above its live picture.
fn tile(ui: &mut Ui, i: usize, r: smooth_core::Rect, titled: bool) {
    let (st, c) = (ui.st, ui.c);
    let hwnd = st.switch[i];
    let Some(win) = st.wins.iter().find(|x| x.hwnd == hwnd) else { return };
    let id = st.owner.get(&hwnd).cloned().unwrap_or_default();
    let on = i == st.selected;
    if on {
        ui.out.ring = Some((r, 16.0));
    }
    let s = ui.spot(r, &win.title, 16.0, Act::Window(hwnd));
    s.role = Role::Radio(on);
    s.glow = None;
    let head = if titled { 30.0 } else { 7.0 };
    if titled {
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
    }
    let shot = rect(r.x + 7.0, r.y + head, r.w - 14.0, r.h - head - 7.0);
    ui.p.fill(shot, 11.0, c.card);
    if win.minimized || !titled {
        // The window manager keeps the last picture of it, which covers this. One that was never open has none.
        ui.picture(&IconRef::App(id), shot.center(40.0, 40.0));
    }
    ui.out.thumbs.push((hwnd, shot));
}

/// A window on the map: its picture where it is, its icon in a corner.
fn map_tile(ui: &mut Ui, i: usize, r: smooth_core::Rect) {
    let (st, c) = (ui.st, ui.c);
    let hwnd = st.switch[i];
    let id = st.owner.get(&hwnd).cloned().unwrap_or_default();
    let on = i == st.selected;
    ui.p.fill(r, 8.0, c.card);
    ui.picture(&IconRef::App(id.clone()), r.center(28.0, 28.0));
    ui.out.thumbs.push((hwnd, r));
    if on {
        ui.out.ring = Some((r, 8.0));
    }
    let title = st.wins.iter().find(|x| x.hwnd == hwnd).map_or(String::new(), |w| w.title.clone());
    let s = ui.spot(r, &title, 8.0, Act::Window(hwnd));
    s.role = Role::Radio(on);
    s.glow = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimized_windows_have_a_picture_too() {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for (hwnd, minimized) in [(1, false), (2, true)] {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.switch.push(hwnd);
        }
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(&st, ctx);
        let mut shown = vec![];
        let gfx = smooth_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                shown = ui.out.thumbs.iter().map(|t| t.0).collect();
            })
        })
        .unwrap();
        assert_eq!(shown, [1, 2]);
    }

    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
