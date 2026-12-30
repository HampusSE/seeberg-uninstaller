//! Small, double-buffered Win32 canvas shared by the two desktop apps.
//! All layout is in DIPs. Text uses private, in-memory fonts that live for the process.
#![allow(dead_code)]
use std::{
    cell::RefCell,
    collections::HashMap,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HANDLE, RECT, SIZE},
    Graphics::{Gdi::*, GdiPlus as gp},
};
pub type Color = u32;
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn bgr(c: Color) -> u32 {
    (c & 0xff00) | ((c & 255) << 16) | ((c >> 16) & 255)
}
pub fn mix(a: Color, b: Color, p: u32) -> Color {
    let f = |k: u32| ((((a >> k) & 255) * (100 - p) + ((b >> k) & 255) * p) / 100) << k;
    f(0) | f(8) | f(16)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub const fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
    pub fn inset(self, x: i32, y: i32) -> Self {
        r(self.x + x, self.y + y, self.w - 2 * x, self.h - 2 * y)
    }
    pub fn shift(self, x: i32, y: i32) -> Self {
        r(self.x + x, self.y + y, self.w, self.h)
    }
}
#[derive(Clone, Copy)]
pub struct Palette {
    pub light: bool,
    pub bg: Color,
    pub card: Color,
    pub field: Color,
    pub line: Color,
    pub weak: Color,
    pub ink: Color,
    pub body: Color,
    pub muted: Color,
    pub brand: Color,
    pub on_brand: Color,
    pub hover: Color,
    pub selected: Color,
    pub mint: Color,
    pub amber: Color,
    pub red: Color,
    pub violet: Color,
}
pub fn palette(light: bool) -> Palette {
    if light {
        Palette {
            light,
            bg: 0xf8f8f4,
            card: 0xffffff,
            field: 0xf2f3f5,
            line: 0xd9dce1,
            weak: 0xe9eaed,
            ink: 0x171a20,
            body: 0x343d4c,
            muted: 0x606a7b,
            brand: 0x214bce,
            on_brand: 0xffffff,
            hover: 0xeff3fa,
            selected: 0xe5edff,
            mint: 0x087b64,
            amber: 0x986000,
            red: 0xb33442,
            violet: 0x7555c6,
        }
    } else {
        Palette {
            light,
            bg: 0x10151d,
            card: 0x141b25,
            field: 0x1c2532,
            line: 0x2a3646,
            weak: 0x222d3b,
            ink: 0xf1f6ff,
            body: 0xd0def1,
            muted: 0x99acc5,
            brand: 0xa6c9ff,
            on_brand: 0x101d30,
            hover: 0x1b2838,
            selected: 0x1e324b,
            mint: 0x6ed9ba,
            amber: 0xf0c078,
            red: 0xff9b9f,
            violet: 0xc2adff,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Sans,
    Bold,
    Serif,
    Mono,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Font(Face, i32);
pub const fn regular(px: i32) -> Font {
    Font(Face::Sans, px)
}
pub const fn bold(px: i32) -> Font {
    Font(Face::Bold, px)
}
pub const fn serif(px: i32) -> Font {
    Font(Face::Serif, px)
}
pub const fn mono(px: i32) -> Font {
    Font(Face::Mono, px)
}
pub struct Graphics {
    token: usize,
    fonts: Vec<HANDLE>,
}
impl Graphics {
    pub fn start() -> Self {
        let mut token = 0;
        let input = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        // SAFETY: GDI+ and the fonts are kept alive for the entire window lifetime.
        unsafe {
            assert_eq!(gp::GdiplusStartup(&mut token, &input, null_mut()), 0);
            let mut fonts = vec![];
            for data in [
                include_bytes!("../assets/sans.ttf").as_slice(),
                include_bytes!("../assets/strong.ttf").as_slice(),
                include_bytes!("../assets/serif.ttf").as_slice(),
            ] {
                let mut count = 0u32;
                let handle = AddFontMemResourceEx(
                    data.as_ptr().cast(),
                    data.len() as u32,
                    null(),
                    &raw mut count,
                );
                if !handle.is_null() {
                    fonts.push(handle)
                }
            }
            Self { token, fonts }
        }
    }
}
impl Drop for Graphics {
    fn drop(&mut self) {
        unsafe {
            for font in &self.fonts {
                RemoveFontMemResourceEx(*font);
            }
            gp::GdiplusShutdown(self.token);
        }
    }
}
pub fn create_font(f: Font, scale: f32) -> HFONT {
    let face = match f.0 {
        Face::Sans => "Seeberg Sans",
        Face::Bold => "Seeberg Bold",
        Face::Serif => "Seeberg Serif",
        Face::Mono => "Consolas",
    };
    unsafe {
        CreateFontW(
            -((f.1 as f32 * scale).round() as i32),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET.into(),
            0,
            0,
            CLEARTYPE_QUALITY.into(),
            0,
            wide(face).as_ptr(),
        )
    }
}
#[derive(Clone, Debug)]
pub struct Hit {
    pub rect: Rect,
    pub id: usize,
    pub hint: String,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Plain,
    Solid,
    Soft,
    Danger,
    Ghost,
    Off,
}
pub struct Frame {
    pub w: i32,
    pub h: i32,
    pub p: Palette,
    pub mx: i32,
    pub my: i32,
    pub focus: usize,
    pub pressed: usize,
    pub scale: f32,
    pub hits: Vec<Hit>,
    pub search: Option<Rect>,
    pub maxed: bool,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    gfx: *mut gp::GpGraphics,
    fonts: RefCell<HashMap<Font, HFONT>>,
    pw: i32,
    ph: i32,
}
impl Frame {
    #[cfg(test)]
    pub fn device(&self) -> HDC {
        self.dc
    }
    pub fn resource_icon(
        &self,
        handle: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
        a: Rect,
    ) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DrawIconEx};
        unsafe {
            DrawIconEx(
                self.dc,
                self.px(a.x),
                self.px(a.y),
                handle,
                self.px(a.w),
                self.px(a.h),
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
    }
    #[cfg(test)]
    pub fn write_bitmap(&self, screen: HDC, name: &str) {
        let out = std::path::PathBuf::from(std::env::var_os("SEEBERG_TEST_PREVIEW").unwrap());
        std::fs::create_dir_all(&out).unwrap();
        let size = self.pw * self.ph * 4;
        let mut data = vec![0u8; size as usize + 54];
        data[0..2].copy_from_slice(b"BM");
        for (off, n) in [
            (2, size + 54),
            (10, 54),
            (14, 40),
            (18, self.pw),
            (22, -self.ph),
            (26, 1 + 32 * 65536),
            (34, size),
        ] {
            data[off..off + 4].copy_from_slice(&n.to_le_bytes());
        }
        unsafe {
            gp::GdipFlush(self.gfx, gp::FlushIntentionSync);
            SelectObject(self.dc, self.old);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: 40,
                    biWidth: self.pw,
                    biHeight: -self.ph,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let rows = GetDIBits(
                screen,
                self.bitmap,
                0,
                self.ph as u32,
                data[54..].as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            SelectObject(self.dc, self.bitmap);
            assert_eq!(rows, self.ph);
        }
        std::fs::write(out.join(format!("{name}.bmp")), data).unwrap();
    }
    /// The caller owns a valid device context for the duration of this frame.
    pub unsafe fn new(target: HDC, pw: i32, ph: i32, scale: f32, p: Palette) -> Option<Self> {
        if pw <= 0 || ph <= 0 {
            return None;
        }
        unsafe {
            let dc = CreateCompatibleDC(target);
            if dc.is_null() {
                return None;
            }
            let bitmap = CreateCompatibleBitmap(target, pw, ph);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT as i32);
            let mut gfx = null_mut();
            if gp::GdipCreateFromHDC(dc, &mut gfx) != 0 {
                SelectObject(dc, old);
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            gp::GdipSetSmoothingMode(gfx, gp::SmoothingModeAntiAlias);
            let w = (pw as f32 / scale).round() as i32;
            let h = (ph as f32 / scale).round() as i32;
            let f = Self {
                w,
                h,
                p,
                mx: -1,
                my: -1,
                focus: 0,
                pressed: 0,
                scale,
                hits: vec![],
                search: None,
                maxed: false,
                dc,
                bitmap,
                old,
                gfx,
                fonts: RefCell::new(HashMap::new()),
                pw,
                ph,
            };
            f.fill(r(0, 0, w + 1, h + 1), p.bg);
            Some(f)
        }
    }
    pub unsafe fn show(&self, target: HDC) {
        unsafe {
            gp::GdipFlush(self.gfx, gp::FlushIntentionSync);
            BitBlt(target, 0, 0, self.pw, self.ph, self.dc, 0, 0, SRCCOPY);
        }
    }
    pub fn px(&self, n: i32) -> i32 {
        (n as f32 * self.scale).round() as i32
    }
    pub fn area(&self, a: Rect) -> RECT {
        RECT {
            left: self.px(a.x),
            top: self.px(a.y),
            right: self.px(a.right()),
            bottom: self.px(a.bottom()),
        }
    }
    pub fn fill(&self, a: Rect, c: Color) {
        if a.w <= 0 || a.h <= 0 {
            return;
        }
        unsafe {
            let br = CreateSolidBrush(bgr(c));
            FillRect(self.dc, &self.area(a), br);
            DeleteObject(br);
        }
    }
    pub fn hline(&self, x: i32, y: i32, w: i32, c: Color) {
        let mut area = self.area(r(x, y, w, 1));
        area.bottom = area.top + 1;
        unsafe {
            let br = CreateSolidBrush(bgr(c));
            FillRect(self.dc, &area, br);
            DeleteObject(br);
        }
    }
    fn font(&self, f: Font) -> HFONT {
        *self
            .fonts
            .borrow_mut()
            .entry(f)
            .or_insert_with(|| create_font(f, self.scale))
    }
    pub fn measure(&self, s: &str, f: Font) -> i32 {
        let units: Vec<_> = s.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            let old = SelectObject(self.dc, self.font(f));
            GetTextExtentPoint32W(self.dc, units.as_ptr(), units.len() as i32, &mut size);
            SelectObject(self.dc, old);
        }
        (size.cx as f32 / self.scale).ceil() as i32
    }
    /// Exact display-width wrapping for commands, including long unbroken arguments.
    /// Keep every code unit and never split a UTF-16 surrogate pair.
    pub fn lines(&self, s: &str, f: Font, width: i32) -> Vec<String> {
        let text: Vec<_> = s.encode_utf16().collect();
        let mut lines = Vec::new();
        let mut rest = text.as_slice();
        unsafe {
            let old = SelectObject(self.dc, self.font(f));
            while !rest.is_empty() {
                let mut count = 0;
                let mut size = SIZE::default();
                GetTextExtentExPointW(
                    self.dc,
                    rest.as_ptr(),
                    rest.len().min(256) as i32,
                    self.px(width - 3),
                    &mut count,
                    std::ptr::null_mut(),
                    &mut size,
                );
                let mut n = (count.max(1) as usize).min(rest.len());
                if (0xd800..=0xdbff).contains(&rest[n - 1]) {
                    n = if n > 1 { n - 1 } else { 2 };
                }
                lines.push(String::from_utf16_lossy(&rest[..n]));
                rest = &rest[n..];
            }
            SelectObject(self.dc, old);
        }
        lines
    }
    fn label(&self, a: Rect, s: &str, f: Font, c: Color, flags: u32) {
        if a.w <= 0 || a.h <= 0 || s.is_empty() {
            return;
        }
        let mut area = self.area(a);
        let letters: Vec<_> = s.encode_utf16().collect();
        unsafe {
            let old = SelectObject(self.dc, self.font(f));
            SetTextColor(self.dc, bgr(c));
            DrawTextW(
                self.dc,
                letters.as_ptr(),
                letters.len() as i32,
                &mut area,
                flags | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
            SelectObject(self.dc, old);
        }
    }
    pub fn text(&self, a: Rect, s: &str, f: Font, c: Color) {
        self.label(a, s, f, c, DT_SINGLELINE | DT_VCENTER | DT_LEFT)
    }
    pub fn center(&self, a: Rect, s: &str, f: Font, c: Color) {
        self.label(a, s, f, c, DT_SINGLELINE | DT_VCENTER | DT_CENTER)
    }
    pub fn right(&self, a: Rect, s: &str, f: Font, c: Color) {
        self.label(a, s, f, c, DT_SINGLELINE | DT_VCENTER | DT_RIGHT)
    }
    pub fn wrap(&self, a: Rect, s: &str, f: Font, c: Color) {
        self.label(a, s, f, c, DT_WORDBREAK | DT_EDITCONTROL)
    }
    fn pen(&self, c: Color, width: f32) -> *mut gp::GpPen {
        unsafe {
            let mut pen = null_mut();
            gp::GdipCreatePen1(0xff000000 | c, width * self.scale, gp::UnitPixel, &mut pen);
            gp::GdipSetPenLineCap197819(pen, gp::LineCapRound, gp::LineCapRound, gp::DashCapRound);
            gp::GdipSetPenLineJoin(pen, gp::LineJoinRound);
            pen
        }
    }
    pub fn round(&self, a: Rect, radius: i32, fill: Color, edge: Option<Color>) {
        if a.w <= 0 || a.h <= 0 {
            return;
        }
        let (x, y, w, h) = (
            self.px(a.x) as f32,
            self.px(a.y) as f32,
            (self.px(a.right()) - self.px(a.x) - 1) as f32,
            (self.px(a.bottom()) - self.px(a.y) - 1) as f32,
        );
        let d = (2.0 * radius as f32 * self.scale).min(w).min(h);
        if d < 1.0 {
            self.fill(a, fill);
            return;
        }
        unsafe {
            let mut path = null_mut();
            let mut brush = null_mut();
            gp::GdipCreatePath(gp::FillModeWinding, &mut path);
            for (px, py, angle) in [
                (x, y, 180.),
                (x + w - d, y, 270.),
                (x + w - d, y + h - d, 0.),
                (x, y + h - d, 90.),
            ] {
                gp::GdipAddPathArc(path, px, py, d, d, angle, 90.);
            }
            gp::GdipClosePathFigure(path);
            gp::GdipCreateSolidFill(0xff000000 | fill, &mut brush);
            gp::GdipFillPath(self.gfx, brush.cast(), path);
            gp::GdipDeleteBrush(brush.cast());
            if let Some(color) = edge {
                let pen = self.pen(color, 1.0);
                gp::GdipDrawPath(self.gfx, pen, path);
                gp::GdipDeletePen(pen);
            }
            gp::GdipDeletePath(path);
        }
    }
    pub fn line(&self, pts: &[(f32, f32)], color: Color, width: f32) {
        if pts.len() < 2 {
            return;
        }
        let points: Vec<_> = pts
            .iter()
            .map(|(x, y)| gp::PointF {
                X: x * self.scale,
                Y: y * self.scale,
            })
            .collect();
        unsafe {
            let pen = self.pen(color, width);
            gp::GdipDrawLines(self.gfx, pen, points.as_ptr(), points.len() as i32);
            gp::GdipDeletePen(pen);
        }
    }
    pub fn polygon(&self, pts: &[(f32, f32)], c: Color, alpha: u8) {
        if pts.len() < 3 {
            return;
        }
        let points: Vec<_> = pts
            .iter()
            .map(|(x, y)| gp::PointF {
                X: x * self.scale,
                Y: y * self.scale,
            })
            .collect();
        unsafe {
            let mut brush = null_mut();
            gp::GdipCreateSolidFill((u32::from(alpha) << 24) | c, &mut brush);
            gp::GdipFillPolygon(
                self.gfx,
                brush.cast(),
                points.as_ptr(),
                points.len() as i32,
                gp::FillModeWinding,
            );
            gp::GdipDeleteBrush(brush.cast());
        }
    }
    pub fn circle(&self, x: f32, y: f32, radius: f32, c: Color, width: f32) {
        let s = self.scale;
        let (x, y, d) = ((x - radius) * s, (y - radius) * s, radius * 2. * s);
        unsafe {
            if width > 0.0 {
                let pen = self.pen(c, width);
                gp::GdipDrawEllipse(self.gfx, pen, x, y, d, d);
                gp::GdipDeletePen(pen);
            } else {
                let mut brush = null_mut();
                gp::GdipCreateSolidFill(0xff000000 | c, &mut brush);
                gp::GdipFillEllipse(self.gfx, brush.cast(), x, y, d, d);
                gp::GdipDeleteBrush(brush.cast());
            }
        }
    }
    pub fn dot(&self, x: i32, y: i32, size: f32, c: Color) {
        self.circle(x as f32, y as f32, size, c, 0.)
    }
    pub fn hot(&self, a: Rect) -> bool {
        a.has(self.mx, self.my)
    }
    pub fn hit(&mut self, id: usize, a: Rect, hint: &str) -> bool {
        if id == 0 {
            return false;
        }
        let hot = self.hot(a);
        self.hits.push(Hit {
            rect: a,
            id,
            hint: hint.into(),
        });
        hot || self.focus == id
    }
    pub fn panel(&self, a: Rect) {
        self.round(a, 8, self.p.card, Some(self.p.line))
    }
    pub fn button(&mut self, id: usize, a: Rect, label: &str, style: Style) {
        let p = self.p;
        let hot = style != Style::Off && self.hit(id, a, "");
        let (mut bg, fg, edge) = match style {
            Style::Ghost => (
                if hot { p.hover } else { p.card },
                if hot { p.brand } else { p.body },
                None,
            ),
            Style::Solid => (p.brand, p.on_brand, None),
            Style::Soft => (p.selected, p.brand, None),
            Style::Danger => (mix(p.card, p.red, 12), p.red, Some(mix(p.card, p.red, 36))),
            Style::Off => (p.field, p.muted, Some(p.weak)),
            Style::Plain => (if hot { p.hover } else { p.field }, p.body, Some(p.line)),
        };
        if hot {
            bg = mix(bg, fg, if self.pressed == id { 17 } else { 7 })
        }
        if style != Style::Ghost || hot {
            self.round(
                a,
                6,
                bg,
                if self.focus == id {
                    Some(p.brand)
                } else {
                    edge
                },
            )
        }
        self.center(a, label, bold(13), fg);
    }
    pub fn scroll_bar(&self, a: Rect, total: usize, visible: usize, start: usize) {
        if total <= visible || a.h <= 0 {
            return;
        }
        let thumb = (a.h * visible as i32 / total as i32).max(22).min(a.h);
        let y = a.y + (a.h - thumb) * start.min(total - visible) as i32 / (total - visible) as i32;
        self.round(
            r(a.x, y, 4, thumb),
            2,
            mix(self.p.card, self.p.muted, 56),
            None,
        );
    }
    pub fn tooltip(&self) {
        let Some(hit) = self.hits.iter().rev().find(|h| self.hot(h.rect)) else {
            return;
        };
        if hit.hint.is_empty() {
            return;
        }
        let w = (self.measure(&hit.hint, regular(12)) + 24).min(self.w - 24);
        let y = if hit.rect.bottom() + 42 > self.h {
            hit.rect.y - 37
        } else {
            hit.rect.bottom() + 5
        };
        let area = r((self.mx - w / 2).clamp(10, self.w - w - 10), y, w, 30);
        self.round(area, 5, self.p.ink, None);
        self.center(area.inset(7, 0), &hit.hint, regular(12), self.p.bg);
    }
}
impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDeleteGraphics(self.gfx);
            for font in self.fonts.get_mut().values() {
                DeleteObject(*font);
            }
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
