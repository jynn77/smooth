//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::SwitcherStyle;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;
const LIST_GAP: f32 = 10.0;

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

/// Card size and visible window range for the Windows-style horizontal list.
fn list_layout(st: &State, ctx: Ctx) -> (f32, f32, usize, usize) {
    let n = st.switch.len().max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.60 - 2.0 * PAD);
    let w = (room.0 / 4.0 - LIST_GAP).clamp(150.0, 240.0);
    let h = (w * 0.72 + HEAD).min(room.1);
    let visible = ((room.0 + LIST_GAP) / (w + LIST_GAP)).floor() as usize;
    let visible = visible.clamp(1, n.min(6));
    let first = if n <= visible {
        0
    } else {
        (st.selected as isize - visible as isize / 2).clamp(0, (n - visible) as isize) as usize
    };
    (w, h, visible, first)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    if st.cfg.general.switcher_style == SwitcherStyle::List {
        let (w, h, visible, _) = list_layout(st, ctx);
        let shown = n.min(visible);
        let total = shown as f32 * w + shown.saturating_sub(1) as f32 * LIST_GAP;
        return ((total + 2.0 * PAD).max(380.0), h + 2.0 * PAD + filter);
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
    if st.cfg.general.switcher_style == SwitcherStyle::List {
        return list(ui, a);
    }
    let (cols, w, h) = grid(st.switch.len(), ui.ctx);
    let left = a.cx() - cols as f32 * w / 2.0;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let r = rect(left + (i % cols) as f32 * w, a.y + (i / cols) as f32 * h, w, h).inset(4.0, 4.0);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.p.fill(shot, 11.0, c.card);
        if win.minimized {
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        } else {
            ui.out.thumbs.push((*hwnd, shot));
        }
    }
}

/// Windows-style Alt+Tab: one horizontal row of cards, centred on the selection.
fn list(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (w, h, visible, first) = list_layout(st, ui.ctx);
    let shown = st.switch.len().min(visible);
    let total = shown as f32 * w + shown.saturating_sub(1) as f32 * LIST_GAP;
    let x0 = a.cx() - total / 2.0;
    let y = a.cy() - h / 2.0;
    for k in 0..shown {
        let i = first + k;
        let hwnd = st.switch[i];
        let Some(win) = st.wins.iter().find(|x| x.hwnd == hwnd) else { continue };
        let id = st.owner.get(&hwnd).cloned().unwrap_or_default();
        let r = rect(x0 + k as f32 * (w + LIST_GAP), y, w, h);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 14.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut t = r.inset(10.0, 8.0).cut_top(24.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(20.0).center(18.0, 18.0));
        t.cut_left(6.0);
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 8.0, r.y + 34.0, w - 16.0, h - 42.0);
        ui.p.fill(shot, 10.0, c.card);
        if win.minimized {
            ui.picture(&IconRef::App(id), shot.center(44.0, 44.0));
        } else {
            ui.out.thumbs.push((hwnd, shot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
