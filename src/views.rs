use crate::{
    app::*,
    draw::*,
    icons::Icon,
    inventory::{Sort, bytes},
    tweaks::EFFECTS,
    ui::{self, BOTTOM, TOP},
};
const PAD: i32 = 21;
fn counted(n: u64, one: &str, many: &str) -> String {
    let word = if n == 1 { one } else { many };
    format!("{n} {word}")
}

#[test]
fn swedish_counts_in_review() {
    assert_eq!(counted(0, "vald", "valda"), "0 valda");
    assert_eq!(counted(1, "skyddad", "skyddade"), "1 skyddad");
    assert_eq!(counted(2, "träff", "träffar"), "2 träffar");
}
fn editor(f: &mut Frame, a: Rect, has_text: bool) {
    let p = f.p;
    let active = f.hit(ui::SEARCH, a, "");
    f.round(a, 6, p.field, Some(if active { p.brand } else { p.line }));
    f.icon(Icon::Search, a.x + 19, a.y + a.h / 2, 17, p.muted);
    f.search = Some(r(a.x + 35, a.y + (a.h - 19) / 2, a.w - 90, 20));
    if has_text {
        f.tool(
            ui::CLEAR,
            r(a.right() - 32, a.y + (a.h - 26) / 2, 26, 26),
            Icon::X,
            "Rensa",
            false,
        );
    } else {
        let keys = r(a.right() - 49, a.y + (a.h - 20) / 2, 41, 20);
        f.round(keys, 4, p.bg, Some(p.line));
        f.center(keys, "Ctrl F", regular(11), p.muted);
    }
}
fn panel(f: &Frame) -> Rect {
    r(PAD, PANEL_Y, f.w - 2 * PAD, f.h - PANEL_Y - BOTTOM - 14)
}
fn detail(f: &Frame) -> Rect {
    let w = (f.w - 2 * PAD).min(790);
    r(
        (f.w - w) / 2,
        PANEL_Y,
        w,
        (f.h - BOTTOM - PANEL_Y - 14).min(475),
    )
}
fn muted(f: &Frame, a: Rect, title: &str, body: &str) {
    let p = f.p;
    let y = a.y + a.h / 2;
    f.icon(Icon::Box, a.x + a.w / 2, y - 46, 30, p.muted);
    f.center(r(a.x + 16, y - 20, a.w - 32, 32), title, bold(18), p.ink);
    f.center(
        r(a.x + 16, y + 14, a.w - 32, 26),
        body,
        regular(14),
        p.muted,
    );
}
fn heading(f: &Frame, a: Rect, title: &str, subtitle: &str) {
    f.text(
        r(a.x + 21, a.y + 12, a.w - 215, 32),
        title,
        bold(22),
        f.p.ink,
    );
    f.text(
        r(a.x + 21, a.y + 44, a.w - 50, 25),
        subtitle,
        regular(13),
        f.p.muted,
    );
    f.hline(a.x + 1, a.y + 79, a.w - 2, f.p.line);
}
fn step(f: &mut Frame, a: Rect, title: &str, sub: &str) {
    f.tool(
        BACK,
        r(a.x + 16, a.y + 16, 35, 35),
        Icon::Left,
        "Tillbaka · Esc",
        false,
    );
    f.text(
        r(a.x + 62, a.y + 10, a.w - 90, 33),
        title,
        bold(22),
        f.p.ink,
    );
    f.text(
        r(a.x + 62, a.y + 41, a.w - 90, 23),
        sub,
        regular(13),
        f.p.muted,
    );
    f.hline(a.x + 1, a.y + 75, a.w - 2, f.p.line);
}
fn action(f: &mut Frame, a: Rect, title: &str, style: Style) {
    let y = a.bottom() - 58;
    f.hline(a.x + 1, y - 15, a.w - 2, f.p.line);
    let w = (f.measure(title, bold(13)) + 38).max(125);
    let x = a.right() - 22 - w;
    f.button(CANCEL, r(x - 109, y, 100, 36), "Avbryt", Style::Plain);
    f.button(CONFIRM, r(x, y, w, 36), title, style);
}
fn line_item(f: &Frame, x: i32, y: i32, w: i32, key: &str, text: &str) {
    f.text(r(x, y, 133, 26), key, regular(13), f.p.muted);
    f.text(r(x + 138, y, w - 138, 26), text, bold(14), f.p.body);
}
fn name_or_dash(s: &str) -> &str {
    if s.is_empty() { "–" } else { s }
}
impl Installer {
    pub fn paint(&self, f: &mut Frame) {
        let running = matches!(self.view, View::Busy(_));
        if self.tab == Tab::Programs && matches!(self.view, View::List) {
            let w = (f.w * 35 / 100).clamp(280, 480);
            editor(f, r((f.w - w) / 2, 8, w, 33), !self.search.is_empty());
        }
        let p = f.p;
        let mut x = PAD;
        for (i, (ic, label)) in [
            (Icon::Grid, "Program"),
            (Icon::Windows, "Windows-appar"),
            (Icon::Sliders, "Optimering"),
            (Icon::Archive, "Karantän"),
        ]
        .iter()
        .enumerate()
        {
            let width = f.measure(label, bold(14)) + 52;
            let a = r(x, TOP + 12, width, 36);
            let active = self.tab == SECTIONS[i];
            let hot = !running && f.hit(TABS + i, a, "");
            if active || hot {
                f.round(a, 6, if active { p.selected } else { p.hover }, None);
            }
            let c = if active {
                p.brand
            } else if hot {
                p.ink
            } else {
                p.muted
            };
            f.icon(*ic, x + 20, a.y + 18, 17, c);
            f.text(r(x + 36, a.y, a.w - 40, a.h), label, bold(14), c);
            x += width + 5;
        }
        if matches!(self.view, View::List) {
            if self.tab != Tab::Vault {
                let b = r(f.w - PAD - 184, TOP + 14, 138, 32);
                let hot = f.hit(WINDOWS, b, "Öppna Installerade appar i Windows");
                let color = if hot { p.brand } else { p.muted };
                f.right(
                    r(b.x, b.y, b.w - 24, b.h),
                    "Installerade appar",
                    regular(13),
                    color,
                );
                f.icon(Icon::Open, b.right() - 9, b.y + 16, 14, color);
            }
            f.tool(
                REFRESH,
                r(f.w - PAD - 34, TOP + 13, 34, 34),
                Icon::Refresh,
                "Uppdatera · F5",
                false,
            );
        }
        match &self.view {
            View::List => match self.tab {
                Tab::Programs => self.programs(f),
                Tab::Inbox => self.inbox(f),
                Tab::Optimize => self.optimize(f),
                Tab::Vault => self.stored(f),
            },
            View::Manual => self.manual(f),
            View::Found(review) => self.found(f, *review),
            View::Busy(label) => self.message(f, label, "", None),
            View::Notice(title, detail, ok) => self.message(f, title, detail, Some(*ok)),
            _ => self.review(f),
        }
        self.footer(f);
    }
    fn programs(&self, f: &mut Frame) {
        let p = f.p;
        let a = panel(f);
        f.panel(a);
        let x = a.x + 19;
        let right = a.right() - 20;
        let title = if self.search.is_empty() {
            "Installerade program"
        } else {
            "Sökresultat"
        };
        f.text(r(x, a.y + 7, 309, 44), title, bold(22), p.ink);
        let n = self.programs.len().to_string();
        let badge = r(
            x + f.measure(title, bold(22)) + 12,
            a.y + 18,
            f.measure(&n, bold(12)) + 17,
            23,
        );
        f.round(badge, 5, p.field, Some(p.line));
        f.center(badge, &n, bold(12), p.muted);
        let scan = r(right - 127, a.y + 13, 127, 33);
        let hot = f.hit(MANUAL, scan, "Leta efter rester av ett borttaget program");
        f.round(scan, 6, if hot { p.hover } else { p.field }, Some(p.line));
        f.icon(Icon::Search, scan.x + 19, scan.y + 16, 15, p.brand);
        f.center(
            r(scan.x + 25, scan.y, 94, scan.h),
            "Sök rester",
            bold(13),
            p.body,
        );
        let y = a.y + 58;
        f.fill(r(a.x + 1, y, a.w - 2, 36), mix(p.card, p.bg, 55));
        f.hline(a.x + 1, y, a.w - 2, p.line);
        f.hline(a.x + 1, y + 36, a.w - 2, p.line);
        let size = right - 35;
        let date = right - 236;
        let publisher = a.x + (a.w * 42 / 100).min(a.w - 435);
        for (id, key, col, left, width, align) in [
            (NAME, "Program", Sort::Name, x, publisher - x - 8, false),
            (
                PUBLISHER,
                "Utgivare",
                Sort::Publisher,
                publisher,
                date - publisher - 10,
                false,
            ),
            (DATE, "Datum", Sort::Date, date, 111, false),
            (SIZE, "Storlek", Sort::Size, size - 92, 92, true),
        ] {
            let area = r(left, y, width, 36);
            let hint = if id == DATE {
                "Senaste installation eller service enligt Windows"
            } else if id == SIZE {
                "Uppskattning från utgivaren"
            } else {
                ""
            };
            let hot = f.hit(id, area, hint);
            let active = col == self.sort;
            let color = if hot || active { p.brand } else { p.muted };
            if align {
                f.right(area, key, bold(13), color)
            } else {
                f.text(area, key, bold(13), color)
            }
            if active {
                let dx = f.measure(key, bold(13)) + 13;
                let up = matches!(col, Sort::Name | Sort::Publisher) != self.reverse;
                f.icon(
                    if up { Icon::Up } else { Icon::Down },
                    if align { area.right() - dx } else { left + dx },
                    area.y + 18,
                    12,
                    color,
                );
            }
        }
        if self.programs.is_empty() {
            muted(
                f,
                a,
                "Inga program hittades",
                "Kontrollera sökningen eller öppna Installerade appar i Windows.",
            )
        }
        for (n, idx) in self
            .programs
            .iter()
            .copied()
            .enumerate()
            .skip(self.start)
            .take(self.visible())
        {
            let app = &self.catalog.all[idx];
            let b = r(
                a.x + 5,
                y + 39 + (n - self.start) as i32 * ROW_H,
                a.w - 10,
                ROW_H - 2,
            );
            let name = r(x + 39, b.y, publisher - x - 54, b.h);
            let hint = if f.measure(&app.name, bold(14)) > name.w {
                app.name.as_str()
            } else {
                ""
            };
            let hot = f.hit(ROW + n, b, hint) || self.cursor == Some(n);
            if hot {
                f.round(b, 5, p.selected, None);
            } else if n > self.start {
                f.hline(x, b.y - 1, right - x, p.weak);
            }
            self.cache.draw(f, idx, app, r(x, b.y + 11, 24, 24));
            if app.version.is_empty() {
                f.text(name, &app.name, bold(14), p.ink);
            } else {
                f.text(r(name.x, b.y + 3, name.w, 21), &app.name, bold(14), p.ink);
                f.text(
                    r(name.x, b.y + 23, name.w, 18),
                    &app.version,
                    regular(12),
                    p.muted,
                );
            }
            f.text(
                r(publisher, b.y, date - publisher - 14, b.h),
                name_or_dash(&app.publisher),
                regular(14),
                p.body,
            );
            f.text(
                r(date, b.y, 112, b.h),
                app.date.as_deref().unwrap_or("–"),
                regular(13),
                p.muted,
            );
            let text = app.size.map_or_else(|| "–".into(), bytes);
            f.right(r(size - 108, b.y, 108, b.h), &text, regular(14), p.body);
            f.icon(
                Icon::Right,
                right - 6,
                b.y + 23,
                14,
                if hot { p.brand } else { p.muted },
            );
        }
        f.scroll_bar(
            r(a.right() - 7, y + 42, 4, a.h - 109),
            self.rows(),
            self.visible(),
            self.start,
        );
    }
    fn inbox(&self, f: &mut Frame) {
        let p = f.p;
        let a = panel(f);
        f.panel(a);
        heading(
            f,
            a,
            if self.more {
                "Microsoft Store"
            } else {
                "Valfria Windows-appar"
            },
            if self.more {
                "Öppna en apps sida i Microsoft Store. Utbudet kan variera."
            } else {
                "Du väljer en app åt gången. Ändringen gäller bara ditt användarkonto."
            },
        );
        f.button(
            MORE,
            r(a.right() - 170, a.y + 14, 149, 32),
            if self.more {
                "Visa installerade"
            } else {
                "Hämta fler appar"
            },
            Style::Plain,
        );
        if let Some(e) = &self.error {
            muted(f, a, "Listan kunde inte laddas", e);
            return;
        }
        let missing = self.missing();
        if self.rows() == 0 {
            muted(
                f,
                a,
                "Inga fler appar här",
                "Andra appar hittar du i Windows inställningar.",
            );
        }
        for n in (self.start..self.rows()).take(self.visible()) {
            let (title, subtitle) = if self.more {
                let (t, k) = missing[n];
                (t, k.to_owned())
            } else {
                let app = &self.packages[n];
                (app.title, format!("{}  ·  {}", app.family, app.version))
            };
            let b = r(
                a.x + 6,
                a.y + 82 + (n - self.start) as i32 * 59,
                a.w - 12,
                57,
            );
            let hot = f.hit(ROW + n, b, "") || self.cursor == Some(n);
            if hot {
                f.round(b, 5, p.hover, None);
            } else if n > self.start {
                f.hline(b.x + 14, b.y - 1, b.w - 28, p.weak);
            }
            f.icon(Icon::Windows, b.x + 28, b.y + 28, 21, p.brand);
            f.text(r(b.x + 52, b.y + 6, b.w - 208, 24), title, bold(15), p.ink);
            f.text(
                r(b.x + 52, b.y + 29, b.w - 208, 20),
                &subtitle,
                regular(12),
                p.muted,
            );
            f.right(
                r(b.right() - 161, b.y, 115, b.h),
                if self.more { "Öppna Store" } else { "Granska" },
                bold(13),
                p.brand,
            );
            f.icon(
                if self.more { Icon::Open } else { Icon::Right },
                b.right() - 24,
                b.y + 28,
                15,
                p.brand,
            );
        }
        f.scroll_bar(
            r(a.right() - 7, a.y + 86, 4, a.h - 96),
            self.rows(),
            self.visible(),
            self.start,
        );
    }
    fn optimize(&self, f: &mut Frame) {
        let p = f.p;
        let a = panel(f);
        f.panel(a);
        heading(
            f,
            a,
            "Visuella effekter",
            "Minska rörelser i Windows. Välj en rad för att granska ändringen.",
        );
        let height = ((a.h - 196) / 3).clamp(57, 77);
        for (i, e) in EFFECTS.iter().enumerate() {
            let b = r(a.x + 6, a.y + 83 + i as i32 * height, a.w - 12, height - 2);
            let hot = self.effects[i].is_some() && f.hit(ROW + i, b, "");
            if hot || self.cursor == Some(i) {
                f.round(b, 5, p.hover, None);
            } else if i > 0 {
                f.hline(b.x + 15, b.y - 1, b.w - 30, p.weak);
            }
            let y = b.y + b.h / 2;
            f.icon(
                [Icon::Monitor, Icon::Grid, Icon::Sliders][i],
                b.x + 30,
                y,
                21,
                p.brand,
            );
            f.text(
                r(b.x + 55, y - 24, b.w - 200, 24),
                e.title(),
                bold(15),
                p.ink,
            );
            f.text(
                r(b.x + 55, y, b.w - 200, 21),
                e.detail(),
                regular(13),
                p.muted,
            );
            let on = self.effects[i];
            f.right(
                r(b.right() - 133, b.y, 85, b.h),
                match on {
                    Some(true) => "På",
                    Some(false) => "Av",
                    None => "Otillgänglig",
                },
                bold(14),
                if on == Some(true) { p.mint } else { p.muted },
            );
            f.icon(Icon::Right, b.right() - 24, y, 16, p.muted);
        }
        let y = a.y + 83 + height * 3;
        f.hline(a.x + 1, y, a.w - 2, p.line);
        f.text(
            r(a.x + 21, y + 9, a.w - 42, 27),
            "Öppna i Windows",
            bold(15),
            p.body,
        );
        for (i, (name, _)) in SHORTCUTS.iter().enumerate() {
            let b = r(a.x + 21 + i as i32 * 152, y + 42, 140, 35);
            let hot = f.hit(SHORTCUT + i, b, "");
            f.round(b, 6, if hot { p.hover } else { p.field }, Some(p.line));
            f.center(r(b.x, b.y, b.w - 19, b.h), name, bold(13), p.body);
            f.icon(Icon::Open, b.right() - 19, b.y + 17, 14, p.brand);
        }
    }
    fn stored(&self, f: &mut Frame) {
        let p = f.p;
        let a = panel(f);
        f.panel(a);
        heading(
            f,
            a,
            "Karantän",
            "Återställ flyttade rester eller radera dem permanent. Programmet återinstalleras inte.",
        );
        if let Some(e) = &self.error {
            muted(f, a, "Karantänen kunde inte läsas", e);
            return;
        }
        if self.vault.items.is_empty() {
            muted(
                f,
                a,
                if self.vault.unreadable == 0 {
                    "Karantänen är tom"
                } else {
                    "Inga läsbara poster"
                },
                "Här hamnar de filer och registernycklar som du väljer att flytta.",
            );
        }
        for (n, item) in self
            .vault
            .items
            .iter()
            .enumerate()
            .skip(self.start)
            .take(self.visible())
        {
            let b = r(
                a.x + 6,
                a.y + 82 + (n - self.start) as i32 * 59,
                a.w - 12,
                57,
            );
            let path = item.address.display(&self.roots);
            let hot = f.hit(ROW + n, b, &path) || self.cursor == Some(n);
            if hot {
                f.round(b, 5, p.hover, None);
            } else if n > self.start {
                f.hline(b.x + 14, b.y - 1, b.w - 28, p.weak);
            }
            f.icon(
                if item.address.area.registry() {
                    Icon::Grid
                } else {
                    Icon::Folder
                },
                b.x + 28,
                b.y + 28,
                21,
                p.brand,
            );
            f.text(
                r(b.x + 52, b.y + 6, b.w - 305, 24),
                &item.address.leaf,
                bold(15),
                p.ink,
            );
            f.text(
                r(b.x + 52, b.y + 29, b.w - 305, 20),
                &path,
                regular(12),
                p.muted,
            );
            f.right(
                r(b.right() - 245, b.y, 192, b.h),
                &item.when,
                regular(13),
                p.body,
            );
            f.icon(Icon::Right, b.right() - 24, b.y + 28, 15, p.brand);
        }
        f.scroll_bar(
            r(a.right() - 7, a.y + 86, 4, a.h - 96),
            self.rows(),
            self.visible(),
            self.start,
        );
    }

    fn manual(&self, f: &mut Frame) {
        let p = f.p;
        let mut a = detail(f);
        a.h = a.h.min(347);
        f.panel(a);
        step(
            f,
            a,
            "Sök efter rester",
            "För ett program som redan är avinstallerat.",
        );
        let x = a.x + 27;
        let w = a.w - 54;
        f.text(r(x, a.y + 94, w, 23), "Exakt programnamn", bold(14), p.ink);
        editor(f, r(x, a.y + 123, w, 40), !self.manual.is_empty());
        let valid = self.typed().valid();
        let explanation = if !valid && !self.manual.is_empty() {
            "Ange minst tre tecken. Använd ett programnamn utan sökväg eller jokertecken."
        } else {
            "Sökningen kontrollerar vanliga programmappar och registernycklar. Inget flyttas utan att du först har valt och bekräftat posterna."
        };
        f.wrap(
            r(x, a.y + 186, w, 54),
            explanation,
            regular(15),
            if valid || self.manual.is_empty() {
                p.body
            } else {
                p.amber
            },
        );
        action(
            f,
            a,
            "Sök efter rester",
            if valid { Style::Solid } else { Style::Off },
        );
    }
    fn review(&self, f: &mut Frame) {
        let p = f.p;
        let a = detail(f);
        f.panel(a);
        let x = a.x + 27;
        let w = a.w - 54;
        let y = a.y + 96;
        match &self.view {
            View::Program(i, action_plan) => {
                let app = &self.catalog.all[*i];
                step(
                    f,
                    a,
                    "Avinstallera program",
                    "Kontrollera program och sökväg innan du fortsätter.",
                );
                self.cache.draw(f, *i, app, r(x, y + 5, 37, 37));
                f.text(r(x + 54, y - 1, w - 62, 26), &app.name, bold(19), p.ink);
                f.text(
                    r(x + 54, y + 24, w - 62, 22),
                    &app.description(),
                    regular(13),
                    p.muted,
                );
                line_item(f, x, y + 57, w, "Omfattning", app.id.scope.label());
                let b = r(x, y + 92, w, (a.h - 316).clamp(68, 96));
                f.round(b, 6, p.bg, Some(p.line));
                let text = match action_plan {
                    Ok(plan) => plan.display(),
                    Err(reason) => reason.clone(),
                };
                if action_plan.is_ok() {
                    let a = b.inset(13, 8);
                    let font = mono(14);
                    let per_page = (a.h / 19).max(1) as usize;
                    let text = text.replace('\t', "    ");
                    let mut lines = f.lines(&text, font, a.w);
                    let mut width = a.w;
                    if lines.len() > per_page {
                        width -= 116;
                        lines = f.lines(&text, font, width);
                    }
                    let pages = lines.len().div_ceil(per_page).max(1);
                    self.command_pages.set(pages);
                    let page = self.command_page.min(pages - 1);
                    for (n, line) in lines
                        .iter()
                        .skip(page * per_page)
                        .take(per_page)
                        .enumerate()
                    {
                        f.text(r(a.x, a.y + 19 * n as i32, width, 19), line, font, p.body);
                    }
                    if pages > 1 {
                        let cx = a.right() - 52;
                        let cy = a.y + a.h / 2;
                        f.center(
                            r(cx - 41, cy - 28, 82, 24),
                            &format!("{} / {pages}", page + 1),
                            regular(12),
                            p.muted,
                        );
                        if page > 0 {
                            f.tool(
                                COMMAND_LEFT,
                                r(cx - 38, cy - 2, 32, 28),
                                Icon::Left,
                                "Föregående del · ←",
                                false,
                            );
                        }
                        if page + 1 < pages {
                            f.tool(
                                COMMAND_RIGHT,
                                r(cx + 6, cy - 2, 32, 28),
                                Icon::Right,
                                "Nästa del · →",
                                false,
                            );
                        }
                    }
                } else {
                    f.wrap(b.inset(13, 10), &text, regular(15), p.amber);
                }
                let explanation = match action_plan {
                    Ok(_) => {
                        "Programmets egen avinstallerare startar. När den är klar får du själv välja vilka rester som ska flyttas till karantän."
                    }
                    Err(_) => {
                        "Du kan hantera programmet i Windows. Använd Sök rester när avinstallationen är klar."
                    }
                };
                f.wrap(
                    r(x, b.bottom() + 12, w, a.bottom() - b.bottom() - 91),
                    explanation,
                    regular(14),
                    p.muted,
                );
                action(
                    f,
                    a,
                    if action_plan.is_ok() {
                        "Avinstallera"
                    } else {
                        "Öppna Windows"
                    },
                    if action_plan.is_ok() {
                        Style::Danger
                    } else {
                        Style::Solid
                    },
                );
                if app
                    .dir
                    .as_ref()
                    .is_some_and(|d| crate::remnants::chain(d).is_ok() && d.is_dir())
                {
                    f.button(
                        FOLDER,
                        r(x, a.bottom() - 58, 133, 36),
                        "Öppna mapp",
                        Style::Ghost,
                    );
                }
            }
            View::Package(n) => {
                let item = &self.packages[*n];
                step(
                    f,
                    a,
                    "Ta bort Windows-app",
                    "Ändringen påverkar bara ditt konto.",
                );
                f.icon(Icon::Windows, x + 12, y + 17, 24, p.brand);
                f.text(r(x + 37, y, w - 40, 34), item.title, bold(21), p.ink);
                line_item(f, x, y + 52, w, "Version", &item.version);
                f.wrap(r(x, y + 95, w, 55), &item.full, mono(14), p.body);
                f.wrap(r(x,y+158,w,65),"Windows tar bort appen och kan även radera lokala appdata. Det här går inte att ångra i Karantän. Spara det du behöver först.",regular(15),p.amber);
                action(f, a, "Ta bort för mitt konto", Style::Danger);
            }
            View::Effect(i, old) => {
                let e = EFFECTS[*i];
                step(
                    f,
                    a,
                    "Ändra visuell effekt",
                    "Visuella effekter påverkar hur övergångar visas.",
                );
                f.icon(Icon::Sliders, x + 12, y + 17, 24, p.brand);
                f.text(r(x + 37, y, w - 40, 34), e.title(), bold(21), p.ink);
                f.text(r(x, y + 50, w, 28), e.detail(), regular(15), p.body);
                line_item(f, x, y + 93, w, "Nu", if *old { "På" } else { "Av" });
                line_item(
                    f,
                    x,
                    y + 126,
                    w,
                    "Efter ändringen",
                    if *old { "Av" } else { "På" },
                );
                f.wrap(r(x,y+175,w,50),"Inställningen sparas i Windows för ditt konto. Du kan ändra tillbaka den på samma ställe.",regular(14),p.muted);
                action(f, a, if *old { "Stäng av" } else { "Slå på" }, Style::Solid);
            }
            View::Stored(i, delete) => {
                let rec = &self.vault.items[*i];
                step(
                    f,
                    a,
                    if *delete {
                        "Radera permanent?"
                    } else {
                        "Post i karantän"
                    },
                    "Gäller endast den här posten.",
                );
                f.text(r(x, y, w, 30), &rec.address.leaf, bold(20), p.ink);
                line_item(f, x, y + 40, w, "Flyttades", &rec.when);
                line_item(
                    f,
                    x,
                    y + 72,
                    w,
                    "Typ",
                    if rec.address.area.registry() {
                        "Registernyckel"
                    } else {
                        "Filer och mappar"
                    },
                );
                f.wrap(
                    r(x, y + 110, w, 53),
                    &rec.address.display(&self.roots),
                    mono(14),
                    p.body,
                );
                f.wrap(r(x,y+170,w,54),if *delete{"Det här kan inte ångras. Den sparade kopian raderas permanent."}else{"Återställning flyttar tillbaka posten till ursprungsplatsen. Befintliga filer och nycklar skrivs aldrig över."},
                    regular(14),if *delete{p.red}else{p.muted});
                if *delete {
                    action(f, a, "Radera permanent", Style::Danger);
                } else {
                    action(f, a, "Återställ", Style::Solid);
                    f.button(
                        PERMANENT,
                        r(x, a.bottom() - 58, 170, 36),
                        "Radera permanent …",
                        Style::Danger,
                    );
                }
            }
            _ => {}
        }
    }
    fn found(&self, f: &mut Frame, review: bool) {
        let p = f.p;
        let a = panel(f);
        f.panel(a);
        let name = self.product.as_ref().map_or("", |v| v.name.as_str());
        let title = if review {
            format!("Flytta till karantän · {name}")
        } else {
            format!("Rester efter {name}")
        };
        let count = self.report.matches.len();
        let protected = self
            .report
            .matches
            .iter()
            .filter(|item| item.blocked.is_some())
            .count();
        let hint = if review {
            "Kontrollera alla sökvägar. Filer kan innehålla sparade projekt eller inställningar."
                .into()
        } else {
            format!(
                "{}    ·    {}    ·    {}",
                counted(count as u64, "träff", "träffar"),
                counted(protected as u64, "skyddad", "skyddade"),
                counted(
                    self.report.skipped as u64,
                    "överhoppad plats",
                    "överhoppade platser"
                )
            )
        };
        step(f, a, &title, &hint);
        if count == 0 {
            muted(
                f,
                a,
                "Inga exakta träffar",
                "Sökningen omfattar vanliga mappar och registernycklar.",
            );
        }
        let rows = if review {
            self.picked.iter().copied().collect::<Vec<_>>()
        } else {
            (0..count).collect()
        };
        for (row, n) in rows
            .into_iter()
            .enumerate()
            .skip(self.start)
            .take(self.visible())
        {
            let item = &self.report.matches[n];
            let checked = self.picked.contains(&n);
            let reg = item.address.area.registry();
            let b = r(
                a.x + 6,
                a.y + 81 + (row - self.start) as i32 * 57,
                a.w - 12,
                55,
            );
            let active = item.blocked.is_none();
            let hot = f.hit(
                ROW + row,
                b,
                item.blocked.as_deref().unwrap_or(&item.display),
            );
            if checked || hot || self.cursor == Some(row) {
                f.round(b, 5, if checked { p.selected } else { p.hover }, None);
            }
            let cy = b.y + 27;
            let left = b.x + 24;
            if active {
                f.round(
                    r(left - 8, cy - 8, 17, 17),
                    4,
                    if checked { p.brand } else { p.bg },
                    Some(if checked { p.brand } else { p.muted }),
                );
                if checked {
                    f.icon(Icon::Check, left, cy, 14, p.on_brand);
                }
            } else {
                f.icon(Icon::Shield, left, cy, 18, p.muted);
            }
            f.icon(
                if reg { Icon::Grid } else { Icon::Folder },
                left + 34,
                cy,
                19,
                if active { p.brand } else { p.muted },
            );
            f.text(
                r(left + 56, cy - 23, b.w - 237, 22),
                &item.display,
                bold(13),
                if active { p.ink } else { p.body },
            );
            let subtitle = item.blocked.as_ref().cloned().unwrap_or_else(|| {
                if reg {
                    format!(
                        "{}  ·  {}",
                        item.address.area.label(),
                        counted(item.stamp.entries, "nyckel", "nycklar")
                    )
                } else {
                    format!(
                        "{}  ·  {} objekt",
                        item.address.area.label(),
                        item.stamp.entries
                    )
                }
            });
            f.text(
                r(left + 56, cy, b.w - 237, 20),
                &subtitle,
                regular(12),
                p.muted,
            );
            let meta = if !active {
                "Skyddad".into()
            } else if reg {
                "Register".into()
            } else {
                bytes(item.stamp.bytes)
            };
            if !reg && !item.address.leaf.ends_with(".lnk") {
                f.tool(
                    BROWSE + n,
                    r(b.right() - 43, cy - 15, 30, 30),
                    Icon::Open,
                    "Öppna mappen i Utforskaren",
                    false,
                );
            }
            f.right(
                r(b.right() - 152, b.y, 94, b.h),
                &meta,
                regular(13),
                p.muted,
            );
        }
        f.scroll_bar(
            r(a.right() - 6, a.y + 84, 4, a.h - 164),
            self.rows(),
            self.visible(),
            self.start,
        );
        let y = a.bottom() - 58;
        f.hline(a.x + 1, y - 15, a.w - 2, p.line);
        if !review && count > protected {
            f.button(
                CHOOSE,
                r(a.x + 18, y, 147, 35),
                if self.picked.len() == count - protected {
                    "Avmarkera alla"
                } else {
                    "Välj alla tillåtna"
                },
                Style::Plain,
            );
        }
        let size = self
            .picked
            .iter()
            .map(|n| self.report.matches[*n].stamp.bytes)
            .sum();
        if !self.picked.is_empty() {
            f.text(
                r(a.x + 183, y, a.w - 521, 35),
                &format!(
                    "{}   ·   {}",
                    counted(self.picked.len() as u64, "vald", "valda"),
                    bytes(size)
                ),
                bold(13),
                p.body,
            );
        }
        if count > protected {
            f.button(
                CANCEL,
                r(a.right() - 317, y, 103, 35),
                if review { "Tillbaka" } else { "Klar" },
                Style::Plain,
            );
            f.button(
                CONFIRM,
                r(a.right() - 202, y, 181, 35),
                if review {
                    "Flytta till karantän"
                } else {
                    "Granska valda"
                },
                if self.picked.is_empty() {
                    Style::Off
                } else if review {
                    Style::Danger
                } else {
                    Style::Solid
                },
            );
        } else {
            f.button(CANCEL, r(a.right() - 133, y, 112, 35), "Klar", Style::Solid);
        }
    }
    fn message(&self, f: &mut Frame, title: &str, body: &str, ok: Option<bool>) {
        let p = f.p;
        let a = detail(f);
        f.panel(a);
        let y = a.y + a.h / 2 - 22;
        let color = match ok {
            None => p.brand,
            Some(true) => p.mint,
            Some(false) => p.amber,
        };
        f.icon(
            match ok {
                None => Icon::Clock,
                Some(true) => Icon::Check,
                Some(false) => Icon::Warn,
            },
            f.w / 2,
            y - 64,
            34,
            color,
        );
        f.center(r(a.x + 24, y - 26, a.w - 48, 39), title, bold(23), p.ink);
        if ok.is_some() {
            f.wrap(r(a.x + 49, y + 30, a.w - 98, 90), body, regular(15), p.body);
            if self.staged {
                f.button(
                    GO_VAULT,
                    r(f.w / 2 - 148, a.bottom() - 63, 146, 36),
                    "Visa karantän",
                    Style::Soft,
                );
                f.button(
                    BACK,
                    r(f.w / 2 + 12, a.bottom() - 63, 130, 36),
                    "Klar",
                    Style::Solid,
                );
            } else {
                f.button(
                    BACK,
                    r(f.w / 2 - 66, a.bottom() - 63, 132, 36),
                    "Tillbaka",
                    Style::Solid,
                );
            }
        } else if title == "Väntar på avinstalleraren" {
            f.center(
                r(a.x + 30, y + 22, a.w - 60, 30),
                "Följ instruktionerna i programmet. Du kan växla fönster med Alt + Tab.",
                regular(14),
                p.muted,
            );
        }
    }
    fn footer(&self, f: &mut Frame) {
        let p = f.p;
        let y = f.h - BOTTOM;
        f.hline(0, y, f.w, p.line);
        let label = match &self.view {
            View::List => match self.tab {
                Tab::Programs => {
                    if self.catalog.errors > 0 {
                        format!(
                            "{} kunde inte läsas",
                            counted(self.catalog.errors as u64, "post", "poster")
                        )
                    } else {
                        "Storlek är uppskattad. Datum kan avse en uppdatering.".into()
                    }
                }
                Tab::Inbox => "Bara ditt konto".into(),
                Tab::Optimize => "En inställning åt gången".into(),
                Tab::Vault if self.vault.unreadable != 0 => {
                    format!(
                        "{} kunde inte läsas",
                        counted(self.vault.unreadable as u64, "post", "poster")
                    )
                }
                Tab::Vault => "Ingen automatisk radering".into(),
            },
            View::Busy(_) => "Arbetar …".into(),
            View::Found(_) => "Endast exakta träffar".into(),
            View::Notice(_, _, true) => "Klart".into(),
            View::Notice(_, _, false) => "Kontrollera resultatet".into(),
            _ => "Granska innan du fortsätter".into(),
        };
        f.dot(
            PAD + 3,
            y + 16,
            3.3,
            if !matches!(self.view, View::Busy(_)) {
                p.mint
            } else {
                p.amber
            },
        );
        f.text(
            r(PAD + 16, y, f.w - 329, BOTTOM),
            &label,
            regular(12),
            p.muted,
        );
        let n = self.rows();
        let end = (self.start + self.visible()).min(n);
        if n > self.visible() {
            f.right(
                r(f.w - PAD - 241, y, 170, BOTTOM),
                &format!("{}–{} av {n}", self.start + 1, end),
                regular(12),
                p.muted,
            );
            if self.start > 0 {
                f.tool(
                    PREVIOUS,
                    r(f.w - PAD - 59, y + 2, 26, 26),
                    Icon::Left,
                    "Föregående sida",
                    false,
                );
            }
            if end < n {
                f.tool(
                    NEXT,
                    r(f.w - PAD - 28, y + 2, 26, 26),
                    Icon::Right,
                    "Nästa sida",
                    false,
                );
            }
        } else if !matches!(self.view, View::Busy(_)) {
            f.right(
                r(f.w - PAD - 183, y, 183, BOTTOM),
                if matches!(self.view, View::List) {
                    "Uppdatera   F5"
                } else {
                    "Tillbaka   Esc"
                },
                regular(12),
                p.muted,
            );
        }
    }
}
