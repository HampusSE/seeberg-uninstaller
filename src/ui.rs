//! Single-window Win32 shell. Window callbacks never keep a mutable reference across
//! a synchronous event into another window. Long-running jobs belong on workers.
use crate::{draw::*, icons::Icon};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const THEME: usize = usize::MAX - 1;
#[cfg(test)]
#[path = "window_test.rs"]
mod window_test;
const MIN: usize = usize::MAX - 2;
const MAX: usize = usize::MAX - 3;
const CLOSE: usize = usize::MAX - 4;
pub const SEARCH: usize = usize::MAX - 5;
pub const CLEAR: usize = usize::MAX - 6;
const CONNECT_EDIT: u32 = WM_APP + 12;
const EDIT_CHANGED: u32 = WM_APP + 13;
const SELECT_SEARCH: u32 = WM_APP + 14;
pub const TOP: i32 = 50;
pub const BOTTOM: i32 = 31;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum Event {
    Click(usize),
    Key(u16, bool),
    Wheel(i32),
    Search(String),
    Resize(i32, i32),
    Tick,
    Minimize(bool),
    Close,
}
pub trait App {
    fn product(&self) -> &'static str;
    fn dimensions(&self) -> (i32, i32, i32, i32);
    fn render(&self, f: &mut Frame);
    fn event(&mut self, event: Event) -> bool;
    fn tick_ms(&self) -> u32 {
        0
    }
    fn pinned(&self) -> bool {
        false
    }
    fn close_ok(&self) -> bool {
        true
    }
    fn input(&self) -> &str {
        ""
    }
    fn hover_updates(&self, _x: i32, _y: i32) -> bool {
        false
    }
}
struct Host {
    app: Box<dyn App>,
    hits: Vec<Hit>,
    mx: i32,
    my: i32,
    pressed: usize,
    focus: usize,
    light: bool,
    edit_area: Option<Rect>,
    shown: String,
    visible: bool,
    tip: bool,
}
impl Host {
    fn hit(&self, x: i32, y: i32) -> usize {
        self.hits
            .iter()
            .rev()
            .find(|h| h.rect.has(x, y))
            .map_or(0, |h| h.id)
    }
    fn step_focus(&mut self, reverse: bool) {
        let ids: Vec<usize> = self
            .hits
            .iter()
            .map(|h| h.id)
            .filter(|id| *id < MIN)
            .collect();
        if ids.is_empty() {
            return;
        }
        let current = ids.iter().position(|v| *v == self.focus);
        let next = if reverse {
            current.map_or(ids.len() - 1, |i| (i + ids.len() - 1) % ids.len())
        } else {
            current.map_or(0, |i| (i + 1) % ids.len())
        };
        self.focus = ids[next];
    }
}
thread_local! {
    static HOST:RefCell<Option<Host>>=const{RefCell::new(None)};
    static DIMS:Cell<(i32,i32)>=const{Cell::new((600,450))};
    static EDIT:Cell<HWND>=const{Cell::new(null_mut())};
    static SCALE:Cell<f32>=const{Cell::new(1.)};
    static EDIT_FONT:Cell<HFONT>=const{Cell::new(null_mut())};
    static LIGHT:Cell<bool>=const{Cell::new(false)};
    static HAS_INPUT:Cell<bool>=const{Cell::new(false)};
    static WHEEL:Cell<i32>=const{Cell::new(0)};
    static INTERVAL:Cell<u32>=const{Cell::new(0)};
    static LAST_SIZE:Cell<Option<(i32,i32,bool)>>=const{Cell::new(None)};
}
fn with_host<T: Default>(f: impl FnOnce(&mut Host) -> T) -> T {
    HOST.with(|h| {
        h.try_borrow_mut()
            .ok()
            .and_then(|mut slot| slot.as_mut().map(f))
    })
    .unwrap_or_default()
}
fn invalidate(hwnd: HWND) {
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}
fn dispatch(hwnd: HWND, event: Event) {
    let (dirty, previous, next, was_pinned, pinned, interval) = with_host(|h| {
        let previous = h.app.dimensions();
        let was_pinned = h.app.pinned();
        let dirty = h.app.event(event);
        (
            dirty,
            previous,
            h.app.dimensions(),
            was_pinned,
            h.app.pinned(),
            h.app.tick_ms(),
        )
    });
    if next.0 == 0 {
        return;
    }
    sync_timer(hwnd, interval);
    if previous != next {
        set_dimensions(hwnd, next);
    }
    if pinned != was_pinned {
        unsafe {
            SetWindowPos(
                hwnd,
                if pinned { HWND_TOPMOST } else { HWND_NOTOPMOST },
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    if dirty {
        invalidate(hwnd)
    }
}
fn sync_timer(hwnd: HWND, ms: u32) {
    if INTERVAL.replace(ms) == ms {
        return;
    }
    unsafe {
        if ms == 0 {
            KillTimer(hwnd, 1);
        } else {
            SetTimer(hwnd, 1, ms, None);
        }
    }
}
fn fit_scale(dpi: f32, work: RECT, min: (i32, i32)) -> f32 {
    let w = (work.right - work.left) as f32 / min.0 as f32;
    let h = (work.bottom - work.top) as f32 / min.1 as f32;
    dpi.min(w).min(h).max(0.7)
}
fn set_dimensions(hwnd: HWND, (w, h, mw, mh): (i32, i32, i32, i32)) {
    DIMS.set((mw, mh));
    unsafe {
        let maxed = IsZoomed(hwnd) != 0;
        if maxed {
            ShowWindow(hwnd, SW_RESTORE);
        }
        let mut a = RECT::default();
        GetWindowRect(hwnd, &mut a);
        let mut m = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m) == 0 {
            return;
        }
        let work = m.rcWork;
        let (w, h, restore_max) = if let Some(saved) = LAST_SIZE.take() {
            saved
        } else {
            LAST_SIZE.set(Some((dip(a.right - a.left), dip(a.bottom - a.top), maxed)));
            (w, h, false)
        };
        let next_scale = fit_scale(GetDpiForWindow(hwnd).max(96) as f32 / 96.0, work, (mw, mh));
        if SCALE.replace(next_scale) != next_scale {
            edit_font();
            with_host(|h| h.edit_area = None);
        }
        let width = scale(w.max(mw)).min(work.right - work.left);
        let height = scale(h.max(mh)).min(work.bottom - work.top);
        let x = a.left.clamp(work.left, work.right - width);
        let y = a.top.clamp(work.top, work.bottom - height);
        SetWindowPos(
            hwnd,
            null_mut(),
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        if restore_max {
            ShowWindow(hwnd, SW_MAXIMIZE);
        }
    }
}
fn scale(n: i32) -> i32 {
    (n as f32 * SCALE.get()).round() as i32
}
fn dip(n: i32) -> i32 {
    (n as f32 / SCALE.get()).floor() as i32
}
fn xy(lp: LPARAM) -> (i32, i32) {
    (lp as i16 as i32, (lp >> 16) as i16 as i32)
}
fn modifiers(key: u16) -> bool {
    unsafe { GetKeyState(key.into()) < 0 }
}
fn set_theme(hwnd: HWND) {
    let light = LIGHT.get();
    let dark = i32::from(!light);
    let border = bgr(palette(light).line);
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark).cast(),
            4,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&raw const border).cast(),
            4,
        );
        if !EDIT.get().is_null() {
            invalidate(EDIT.get());
        }
    }
}
fn activate(hwnd: HWND, id: usize) {
    unsafe {
        match id {
            0 => {}
            THEME => {
                LIGHT.set(!LIGHT.get());
                with_host(|h| h.light = LIGHT.get());
                set_theme(hwnd);
                invalidate(hwnd);
            }
            MIN => {
                ShowWindow(hwnd, SW_MINIMIZE);
            }
            MAX => {
                ShowWindow(
                    hwnd,
                    if IsZoomed(hwnd) != 0 {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
            }
            CLOSE => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            SEARCH => {
                if HAS_INPUT.get() {
                    SetFocus(EDIT.get());
                    SendMessageW(EDIT.get(), EM_SETSEL, 0, -1);
                }
            }
            CLEAR => {
                SetWindowTextW(EDIT.get(), wide("").as_ptr());
                SetFocus(EDIT.get());
            }
            _ => dispatch(hwnd, Event::Click(id)),
        }
    }
}
fn frame_top(f: &mut Frame, product: &str) {
    let c = f.p;
    f.logo(
        18,
        13,
        24,
        if product == "Temps" { c.mint } else { c.brand },
    );
    f.text(r(51, 1, 86, TOP - 1), "Seeberg", bold(19), c.ink);
    let x = 51 + f.measure("Seeberg", bold(19)) + 6;
    f.text(r(x, 3, 155, TOP - 3), product, serif(22), c.brand);
    let x = f.w - 3 * 44;
    f.tool(
        THEME,
        r(x - 48, 9, 32, 32),
        if c.light { Icon::Moon } else { Icon::Sun },
        if c.light {
            "Mörkt läge"
        } else {
            "Ljust läge"
        },
        false,
    );
    f.fill(r(x - 6, 16, 1, 18), c.line);
    for (i, id) in [MIN, MAX, CLOSE].into_iter().enumerate() {
        let a = r(x + 44 * i as i32, 0, 44, TOP - 1);
        let hot = f.hit(id, a, "");
        if hot {
            f.fill(a, if id == CLOSE { 0xc42b39 } else { c.hover });
        }
        let icon = if id == MIN {
            Icon::Minus
        } else if id == MAX {
            if f.maxed { Icon::Restore } else { Icon::Max }
        } else {
            Icon::Close
        };
        f.icon(
            icon,
            a.x + 22,
            25,
            16,
            if hot && id == CLOSE { 0xffffff } else { c.body },
        );
    }
    f.hline(0, TOP - 1, f.w, c.line);
}
fn render(hwnd: HWND, dc: HDC, pw: i32, ph: i32) {
    let maxed = unsafe { IsZoomed(hwnd) != 0 };
    with_host(|h| {
        let Some(mut f) = (unsafe { Frame::new(dc, pw, ph, SCALE.get(), palette(h.light)) }) else {
            return;
        };
        f.mx = h.mx;
        f.my = h.my;
        f.focus = h.focus;
        f.pressed = h.pressed;
        f.maxed = maxed;
        frame_top(&mut f, h.app.product());
        h.app.render(&mut f);
        if h.tip {
            f.tooltip();
        }
        if f.search != h.edit_area || h.app.input() != h.shown {
            h.edit_area = f.search;
            h.shown = h.app.input().into();
            unsafe {
                PostMessageW(hwnd, CONNECT_EDIT, 0, 0);
            }
        }
        h.hits = std::mem::take(&mut f.hits);
        if !h.hits.iter().any(|a| a.id == h.focus) {
            h.focus = 0
        }
        unsafe {
            f.show(dc);
        }
    });
}
fn edit_font() {
    unsafe {
        let font = create_font(regular(14), SCALE.get());
        SendMessageW(EDIT.get(), WM_SETFONT, font as usize, 1);
        let old = EDIT_FONT.replace(font);
        if !old.is_null() {
            DeleteObject(old);
        }
    }
}
fn connect_edit(hwnd: HWND) {
    let (a, query) = with_host(|h| (h.edit_area, h.shown.clone()));
    let edit = EDIT.get();
    if edit.is_null() {
        return;
    }
    unsafe {
        HAS_INPUT.set(a.is_some());
        if let Some(a) = a {
            if get_query() != query {
                SetWindowTextW(edit, wide(&query).as_ptr());
            }
            SetWindowPos(
                edit,
                null_mut(),
                scale(a.x),
                scale(a.y),
                scale(a.w),
                scale(a.h),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        } else {
            if GetFocus() == edit {
                SetFocus(hwnd);
            }
            ShowWindow(edit, SW_HIDE);
        }
    }
}
fn get_query() -> String {
    let mut buffer = [0u16; 257];
    let len = unsafe { GetWindowTextW(EDIT.get(), buffer.as_mut_ptr(), 257) }.max(0);
    String::from_utf16_lossy(&buffer[..len as usize])
}
unsafe extern "system" fn edit_proc(
    w: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    let parent = data as HWND;
    unsafe {
        if msg == WM_KEYDOWN {
            let key = wp as u16;
            if modifiers(VK_CONTROL) && key == VK_A {
                SendMessageW(w, EM_SETSEL, 0, -1);
                return 0;
            }
            if key == VK_ESCAPE && !get_query().is_empty() {
                SetWindowTextW(w, wide("").as_ptr());
                return 0;
            }
            if matches!(
                key,
                VK_ESCAPE | VK_DOWN | VK_UP | VK_RETURN | VK_TAB | VK_F5
            ) {
                SetFocus(parent);
                if key != VK_ESCAPE {
                    PostMessageW(parent, WM_KEYDOWN, wp, lp);
                }
                return 0;
            }
        }
        if msg == WM_CHAR && matches!(wp, 1 | 9 | 13 | 27) {
            return 0;
        }
        DefSubclassProc(w, msg, wp, lp)
    }
}
fn make_edit(hwnd: HWND) {
    unsafe {
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide("").as_ptr(),
            WS_CHILD | ES_AUTOHSCROLL as u32,
            0,
            0,
            1,
            1,
            hwnd,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if edit.is_null() {
            return;
        }
        EDIT.set(edit);
        SetWindowSubclass(edit, Some(edit_proc), 1, hwnd as usize);
        SendMessageW(edit, EM_SETLIMITTEXT, 256, 0);
        SendMessageW(
            edit,
            EM_SETCUEBANNER,
            1,
            wide("Sök efter program").as_ptr() as isize,
        );
        edit_font();
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: this is a registered window procedure. Message-specific pointers are used
    // only on the dispatching thread and only for the lifetime guaranteed by Win32.
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp != 0 => {
                if IsZoomed(hwnd) != 0 {
                    let p = &mut *(lp as *mut NCCALCSIZE_PARAMS);
                    let mut m = MONITORINFO {
                        cbSize: size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m)
                        != 0
                    {
                        p.rgrc[0] = m.rcWork;
                    }
                }
                0
            }
            WM_GETMINMAXINFO => {
                let mm = &mut *(lp as *mut MINMAXINFO);
                let dims = DIMS.get();
                mm.ptMinTrackSize = POINT {
                    x: scale(dims.0),
                    y: scale(dims.1),
                };
                0
            }
            WM_NCHITTEST => {
                let (x, y) = xy(lp);
                let mut pt = POINT { x, y };
                ScreenToClient(hwnd, &mut pt);
                let mut a = RECT::default();
                GetClientRect(hwnd, &mut a);
                let x = dip(pt.x);
                let y = dip(pt.y);
                if IsZoomed(hwnd) == 0 {
                    let (l, r, t, b) =
                        (x < 5, x >= dip(a.right) - 5, y < 5, y >= dip(a.bottom) - 5);
                    let zone = match (l, r, t, b) {
                        (true, _, true, _) => HTTOPLEFT,
                        (_, true, true, _) => HTTOPRIGHT,
                        (true, _, _, true) => HTBOTTOMLEFT,
                        (_, true, _, true) => HTBOTTOMRIGHT,
                        (true, _, _, _) => HTLEFT,
                        (_, true, _, _) => HTRIGHT,
                        (_, _, true, _) => HTTOP,
                        (_, _, _, true) => HTBOTTOM,
                        _ => 0,
                    };
                    if zone != 0 {
                        return zone as isize;
                    }
                }
                if y < TOP && with_host(|h| h.hit(x, y)) == 0 {
                    HTCAPTION as isize
                } else {
                    HTCLIENT as isize
                }
            }
            WM_CREATE => {
                make_edit(hwnd);
                sync_timer(hwnd, with_host(|h| h.app.tick_ms()));
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut area = RECT::default();
                GetClientRect(hwnd, &mut area);
                render(hwnd, dc, area.right, area.bottom);
                EndPaint(hwnd, &ps);
                0
            }
            WM_PRINTCLIENT => {
                let mut a = RECT::default();
                GetClientRect(hwnd, &mut a);
                render(hwnd, wp as HDC, a.right, a.bottom);
                0
            }
            WM_DPICHANGED => {
                let dpi = (wp & 65535) as f32 / 96.;
                let mut rect = *(lp as *const RECT);
                let mut m = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST), &mut m) != 0 {
                    let work = m.rcWork;
                    let (mw, mh) = DIMS.get();
                    SCALE.set(fit_scale(dpi, work, (mw, mh)));
                    let width = (rect.right - rect.left)
                        .max(scale(mw))
                        .min(work.right - work.left);
                    let height = (rect.bottom - rect.top)
                        .max(scale(mh))
                        .min(work.bottom - work.top);
                    rect.left = rect.left.clamp(work.left, work.right - width);
                    rect.top = rect.top.clamp(work.top, work.bottom - height);
                    rect.right = rect.left + width;
                    rect.bottom = rect.top + height;
                } else {
                    SCALE.set(dpi.max(0.7));
                }
                edit_font();
                with_host(|h| h.edit_area = None);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                invalidate(hwnd);
                0
            }
            WM_SIZE => {
                let minimized = wp == SIZE_MINIMIZED as usize;
                if with_host(|h| {
                    let old = h.visible;
                    h.visible = !minimized;
                    old == minimized
                }) {
                    dispatch(hwnd, Event::Minimize(minimized));
                }
                if !minimized {
                    dispatch(
                        hwnd,
                        Event::Resize(dip((lp & 65535) as i32), dip(((lp >> 16) & 65535) as i32)),
                    );
                    invalidate(hwnd);
                }
                0
            }
            WM_TIMER if wp == 1 => {
                dispatch(hwnd, Event::Tick);
                0
            }
            WM_TIMER if wp == 2 => {
                KillTimer(hwnd, 2);
                with_host(|h| h.tip = true);
                invalidate(hwnd);
                0
            }
            WM_MOUSEMOVE => {
                let (a, b) = xy(lp);
                let (x, y) = (dip(a), dip(b));
                let (dirty, hit, tip) = with_host(|h| {
                    let last = h.hit(h.mx, h.my);
                    let id = h.hit(x, y);
                    let tip = h.tip;
                    let moved = (h.mx, h.my) != (x, y);
                    h.mx = x;
                    h.my = y;
                    let has_hint =
                        id != 0 && h.hits.iter().any(|k| k.id == id && !k.hint.is_empty());
                    if moved {
                        h.tip = false;
                    }
                    (
                        moved && (last != id || tip || h.app.hover_updates(x, y)),
                        id,
                        has_hint && moved,
                    )
                });
                if dirty {
                    invalidate(hwnd);
                }
                if tip {
                    SetTimer(hwnd, 2, 550, None);
                } else if hit == 0 {
                    KillTimer(hwnd, 2);
                }
                SetCursor(LoadCursorW(
                    null_mut(),
                    if hit != 0 { IDC_HAND } else { IDC_ARROW },
                ));
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut t);
                0
            }
            WM_MOUSELEAVE => {
                KillTimer(hwnd, 2);
                with_host(|h| {
                    h.mx = -1;
                    h.my = -1;
                    h.tip = false;
                });
                invalidate(hwnd);
                0
            }
            WM_LBUTTONDOWN => {
                SetFocus(hwnd);
                let (x, y) = xy(lp);
                with_host(|h| {
                    h.pressed = h.hit(dip(x), dip(y));
                    h.focus = 0;
                    h.tip = false;
                });
                KillTimer(hwnd, 2);
                SetCapture(hwnd);
                invalidate(hwnd);
                0
            }
            WM_LBUTTONUP => {
                let (x, y) = xy(lp);
                let action = with_host(|h| {
                    let id = h.hit(dip(x), dip(y));
                    let was = h.pressed;
                    h.pressed = 0;
                    if was == id { id } else { 0 }
                });
                ReleaseCapture();
                activate(hwnd, action);
                invalidate(hwnd);
                0
            }
            WM_CAPTURECHANGED => {
                with_host(|h| h.pressed = 0);
                invalidate(hwnd);
                0
            }
            WM_MOUSEWHEEL => {
                let delta = (wp >> 16) as i16 as i32;
                let total = WHEEL.get() + delta;
                WHEEL.set(total % 120);
                if total.abs() >= 120 {
                    with_host(|h| {
                        h.tip = false;
                        h.focus = 0
                    });
                    dispatch(hwnd, Event::Wheel(-(total / 120).clamp(-8, 8)));
                }
                0
            }
            WM_KEYDOWN => {
                let key = wp as u16;
                let ctrl = modifiers(VK_CONTROL);
                if ctrl && matches!(key, VK_F | VK_K) {
                    PostMessageW(hwnd, SELECT_SEARCH, 0, 0);
                    return 0;
                }
                if key == VK_TAB {
                    with_host(|h| h.step_focus(modifiers(VK_SHIFT)));
                    invalidate(hwnd);
                    return 0;
                }
                if matches!(key, VK_RETURN | VK_SPACE) {
                    let id = with_host(|h| h.focus);
                    if id != 0 {
                        if lp & (1 << 30) == 0 {
                            with_host(|h| h.focus = 0);
                            activate(hwnd, id)
                        }
                        return 0;
                    }
                }
                if lp & (1 << 30) != 0 && !matches!(key, VK_UP | VK_DOWN | VK_NEXT | VK_PRIOR) {
                    return 0;
                }
                with_host(|h| h.focus = 0);
                dispatch(hwnd, Event::Key(key, ctrl));
                0
            }
            WM_COMMAND if lp as HWND == EDIT.get() && (wp >> 16) as u32 == EN_CHANGE => {
                PostMessageW(hwnd, EDIT_CHANGED, 0, 0);
                0
            }
            WM_CTLCOLOREDIT => {
                let dc = wp as HDC;
                let p = palette(LIGHT.get());
                SetTextColor(dc, bgr(p.ink));
                SetBkColor(dc, bgr(p.field));
                SetDCBrushColor(dc, bgr(p.field));
                GetStockObject(DC_BRUSH) as isize
            }
            SELECT_SEARCH => {
                activate(hwnd, SEARCH);
                0
            }
            CONNECT_EDIT => {
                connect_edit(hwnd);
                0
            }
            EDIT_CHANGED => {
                if HAS_INPUT.get() {
                    let s = get_query();
                    if with_host(|h| h.shown != s) {
                        with_host(|h| h.shown = s.clone());
                        dispatch(hwnd, Event::Search(s));
                    }
                }
                0
            }
            WM_CLOSE => {
                dispatch(hwnd, Event::Close);
                if with_host(|h| h.app.close_ok()) {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                KillTimer(hwnd, 1);
                KillTimer(hwnd, 2);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
pub fn run(app: impl App + 'static) {
    run_window(app, None);
}
fn run_window(app: impl App + 'static, check: Option<fn(HWND)>) {
    let _resources = Graphics::start();
    let (w, h, mw, mh) = app.dimensions();
    let title = format!("Seeberg {}", app.product());
    let class = wide(&title.replace(' ', ""));
    let instance = unsafe { GetModuleHandleW(null()) };
    DIMS.set((mw, mh));
    HOST.with(|c| {
        *c.borrow_mut() = Some(Host {
            app: Box::new(app),
            hits: vec![],
            mx: -1,
            my: -1,
            pressed: 0,
            focus: 0,
            light: false,
            edit_area: None,
            shown: String::new(),
            visible: true,
            tip: false,
        })
    });
    unsafe {
        SCALE.set(GetDpiForSystem() as f32 / 96.);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            // MAKEINTRESOURCEW(1) selects the icon embedded by winresource.
            hIcon: LoadIconW(instance, std::ptr::without_provenance::<u16>(1)),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let mut work = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0);
        SCALE.set(fit_scale(SCALE.get(), work, (mw, mh)));
        let width = scale(w).min(work.right - work.left).max(scale(mw));
        let height = scale(h).min(work.bottom - work.top).max(scale(mh));
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(&title).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            work.left + ((work.right - work.left - width) / 2).max(0),
            work.top + ((work.bottom - work.top - height) / 2).max(0),
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        set_theme(hwnd);
        if let Some(check) = check {
            check(hwnd);
            DestroyWindow(hwnd);
        } else {
            ShowWindow(hwnd, SW_SHOWNORMAL);
            UpdateWindow(hwnd);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let font = EDIT_FONT.replace(null_mut());
        if !font.is_null() {
            DeleteObject(font);
        }
        HOST.with(|h| *h.borrow_mut() = None);
        UnregisterClassW(class.as_ptr(), instance);
    }
}
pub fn launch(location: &str) -> bool {
    unsafe {
        (ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(location).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as usize)
            > 32
    }
}

#[cfg(test)]
pub fn preview(app: &impl App, name: &str, w: i32, h: i32, light: bool, scale: f32) {
    if std::env::var_os("SEEBERG_TEST_PREVIEW").is_none() {
        return;
    }
    let _graphics = Graphics::start();
    unsafe {
        let dc = GetDC(null_mut());
        let pw = (w as f32 * scale) as i32;
        let ph = (h as f32 * scale) as i32;
        let mut f = Frame::new(dc, pw, ph, scale, palette(light)).unwrap();
        frame_top(&mut f, app.product());
        app.render(&mut f);
        if let Some(a) = f.search {
            if app.input().is_empty() {
                f.text(a, "Sök efter program", regular(14), f.p.muted)
            } else {
                f.text(a, app.input(), regular(14), f.p.ink);
            }
        }
        let mut ids = std::collections::BTreeSet::new();
        for hit in &f.hits {
            assert!(ids.insert(hit.id), "duplicate target {} in {name}", hit.id);
            assert!(
                hit.rect.x >= 0
                    && hit.rect.y >= 0
                    && hit.rect.right() <= w
                    && hit.rect.bottom() <= h,
                "{name}: {hit:?}"
            );
        }
        f.write_bitmap(dc, name);
        drop(f);
        ReleaseDC(null_mut(), dc);
    }
}
