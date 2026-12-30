use crate::{
    draw::Frame,
    inventory::{self, Inventory, Sort},
    jobs::{Job, Report},
    packages::{self, Optional},
    program_icons::Cache,
    remnants::{Product, Roots, Scan},
    tweaks::EFFECTS,
    ui::{self, App, BOTTOM, Event},
    uninstall::{self, Outcome, Plan},
    vault::{self, Contents},
};
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, TryRecvError};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub const TABS: usize = 10;
pub const REFRESH: usize = 20;
pub const MANUAL: usize = 21;
pub const BACK: usize = 22;
pub const CONFIRM: usize = 23;
pub const WINDOWS: usize = 24;
pub const PERMANENT: usize = 25;
pub const MORE: usize = 26;
pub const GO_VAULT: usize = 27;
pub const CHOOSE: usize = 28;
pub const PREVIOUS: usize = 29;
pub const NEXT: usize = 30;
pub const NAME: usize = 31;
pub const PUBLISHER: usize = 32;
pub const SIZE: usize = 33;
pub const DATE: usize = 34;
pub const FOLDER: usize = 35;
pub const CANCEL: usize = 36;
pub const COMMAND_LEFT: usize = 37;
pub const COMMAND_RIGHT: usize = 38;
pub const SHORTCUT: usize = 40;
pub const ROW: usize = 1000;
pub const BROWSE: usize = 500_000;
pub const PANEL_Y: i32 = 111;
pub const ROW_H: i32 = 48;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Programs,
    Inbox,
    Optimize,
    Vault,
}
pub const SECTIONS: [Tab; 4] = [Tab::Programs, Tab::Inbox, Tab::Optimize, Tab::Vault];
pub const SHORTCUTS: [(&str, &str); 3] = [
    ("Autostart", "ms-settings:startupapps"),
    ("Lagring", "ms-settings:storagesense"),
    ("Spelläge", "ms-settings:gaming-gamemode"),
];
#[derive(Clone, Debug)]
pub enum View {
    List,
    Manual,
    Program(usize, Outcome<Plan>),
    Package(usize),
    Effect(usize, bool),
    Stored(usize, bool),
    Found(bool),
    Busy(&'static str),
    Notice(String, String, bool),
}
pub struct Installer {
    pub tab: Tab,
    pub view: View,
    pub catalog: Inventory,
    pub programs: Vec<usize>,
    pub cache: Cache,
    pub sort: Sort,
    pub reverse: bool,
    pub search: String,
    pub manual: String,
    pub start: usize,
    pub cursor: Option<usize>,
    pub packages: Vec<Optional>,
    pub more: bool,
    pub vault: Contents,
    pub effects: [Option<bool>; 3],
    pub error: Option<String>,
    pub product: Option<Product>,
    pub report: Scan,
    pub picked: BTreeSet<usize>,
    pub roots: Roots,
    pub height: i32,
    pub command_page: usize,
    pub command_pages: std::cell::Cell<usize>,
    can_leave: bool,
    pub staged: bool,
    job: Option<Receiver<Outcome<Report>>>,
}
impl Installer {
    pub fn new() -> Self {
        Self::from(inventory::load())
    }
    pub fn from(catalog: Inventory) -> Self {
        let programs = catalog.view("", Sort::Name, false);
        Self {
            tab: Tab::Programs,
            view: View::List,
            catalog,
            programs,
            cache: Cache::default(),
            sort: Sort::Name,
            reverse: false,
            search: String::new(),
            manual: String::new(),
            start: 0,
            cursor: None,
            packages: vec![],
            more: false,
            vault: Contents::default(),
            effects: [None; 3],
            error: None,
            product: None,
            report: Scan::default(),
            picked: BTreeSet::new(),
            roots: Roots::system(),
            height: 718,
            command_page: 0,
            command_pages: std::cell::Cell::new(1),
            can_leave: true,
            staged: false,
            job: None,
        }
    }
    pub fn rows(&self) -> usize {
        match self.view {
            View::Found(true) => self.picked.len(),
            View::Found(false) => self.report.matches.len(),
            View::List => match self.tab {
                Tab::Programs => self.programs.len(),
                Tab::Inbox => {
                    if self.more {
                        self.missing().len()
                    } else {
                        self.packages.len()
                    }
                }
                Tab::Vault => self.vault.items.len(),
                Tab::Optimize => 3,
            },
            _ => 0,
        }
    }
    pub fn missing(&self) -> Vec<(&'static str, &'static str)> {
        packages::CATALOG
            .iter()
            .copied()
            .filter(|(_, id)| !self.packages.iter().any(|a| a.family == *id))
            .collect()
    }
    pub fn visible(&self) -> usize {
        let (header, row, tail) = match self.view {
            View::Found(_) => (95, 57, 79),
            View::List if self.tab == Tab::Programs => (97, ROW_H, 16),
            View::List if self.tab == Tab::Optimize => return 3,
            _ => (84, 59, 16),
        };
        ((self.height - BOTTOM - PANEL_Y - header - tail - 4) / row).max(1) as usize
    }
    fn reset_rows(&mut self) {
        self.start = 0;
        self.cursor = None;
    }
    fn reset_view(&mut self, v: View) {
        self.view = v;
        self.reset_rows();
    }
    fn filter(&mut self) {
        self.programs = self.catalog.view(&self.search, self.sort, self.reverse);
        self.reset_rows();
    }
    fn load(&mut self) {
        self.staged = false;
        self.error = None;
        self.reset_view(View::List);
        match self.tab {
            Tab::Programs => {
                self.catalog = inventory::load();
                self.cache = Cache::default();
                self.filter();
            }
            Tab::Inbox => {
                self.more = false;
                self.packages.clear();
                match packages::list() {
                    Ok(p) => self.packages = p,
                    Err(e) => self.error = Some(e),
                }
            }
            Tab::Optimize => self.effects = EFFECTS.map(|e| e.read()),
            Tab::Vault => {
                self.vault = Contents::default();
                match vault::list(&self.roots) {
                    Ok(v) => self.vault = v,
                    Err(e) => self.error = Some(e),
                }
            }
        }
    }
    fn select_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.load();
    }
    fn back(&mut self) {
        match self.view {
            View::Found(true) => self.reset_view(View::Found(false)),
            View::Stored(i, true) => self.reset_view(View::Stored(i, false)),
            View::List if !self.search.is_empty() && self.tab == Tab::Programs => {
                self.search.clear();
                self.filter()
            }
            View::List if self.more && self.tab == Tab::Inbox => {
                self.more = false;
                self.reset_rows();
            }
            View::List => self.cursor = None,
            View::Program(..)
            | View::Effect(..)
            | View::Stored(..)
            | View::Package(_)
            | View::Manual => self.view = View::List,
            _ => self.load(),
        }
    }
    fn start_job(&mut self, j: Job) {
        if self.job.is_some() {
            return;
        }
        self.reset_view(View::Busy(j.label()));
        self.can_leave = matches!(j, Job::Remove(..) | Job::Scan(_));
        self.staged = false;
        self.job = Some(j.start());
    }
    fn tick(&mut self) -> bool {
        let Some(rx) = &self.job else { return false };
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Err("Åtgärden avbröts. Uppdatera listan innan du försöker igen.".into())
            }
        };
        self.job = None;
        match result {
            Ok(Report::Scan(p, report)) => {
                self.product = Some(p);
                self.report = report;
                self.picked.clear();
                self.reset_view(View::Found(false));
            }
            Ok(Report::Notice(title, detail)) => self.reset_view(View::Notice(title, detail, true)),
            Ok(Report::Staged(count, total, text)) => {
                self.staged = count > 0;
                self.reset_view(View::Notice(
                    format!("{count} av {total} i karantän"),
                    text,
                    count == total,
                ));
            }
            Err(e) => self.reset_view(View::Notice(
                "Åtgärden kunde inte slutföras".into(),
                e,
                false,
            )),
        }
        true
    }
    fn enter_row(&mut self, n: usize) {
        if n >= self.rows() {
            return;
        }
        self.cursor = Some(n);
        match self.view {
            View::Found(false) => {
                if self.report.matches[n].blocked.is_none() && !self.picked.remove(&n) {
                    self.picked.insert(n);
                }
            }
            View::List => match self.tab {
                Tab::Programs => {
                    let i = self.programs[n];
                    let action = uninstall::review(&self.catalog.all[i]);
                    self.command_page = 0;
                    self.command_pages.set(1);
                    self.view = View::Program(i, action);
                }
                Tab::Inbox if self.more => {
                    let (_, family) = self.missing()[n];
                    self.open(&format!("ms-windows-store://pdp/?PFN={family}"));
                }
                Tab::Inbox => self.view = View::Package(n),
                Tab::Vault => self.view = View::Stored(n, false),
                Tab::Optimize => {
                    if let Some(current) = self.effects[n] {
                        self.view = View::Effect(n, current)
                    }
                }
            },
            _ => {}
        }
    }
    pub fn typed(&self) -> Product {
        Product {
            name: self.manual.trim().into(),
            publisher: String::new(),
        }
    }
    fn confirm(&mut self) {
        match &self.view {
            View::Manual if self.typed().valid() => self.start_job(Job::Scan(self.typed())),
            View::Program(i, Ok(plan)) => self.start_job(Job::Remove(
                Box::new(self.catalog.all[*i].clone()),
                plan.clone(),
            )),
            View::Program(_, Err(_)) => self.open("ms-settings:appsfeatures"),
            View::Package(n) => self.start_job(Job::Package(self.packages[*n].clone())),
            View::Effect(n, v) => self.start_job(Job::Change(EFFECTS[*n], *v)),
            View::Stored(n, delete) => {
                self.start_job(Job::Finish(self.vault.items[*n].clone(), *delete))
            }
            View::Found(false) if !self.picked.is_empty() => self.reset_view(View::Found(true)),
            View::Found(true) if !self.picked.is_empty() => {
                let items = self
                    .picked
                    .iter()
                    .map(|n| self.report.matches[*n].clone())
                    .collect();
                self.start_job(Job::Quarantine(items))
            }
            _ => {}
        }
    }
    fn open(&mut self, source: &str) {
        if !ui::launch(source) {
            self.reset_view(View::Notice(
                "Kunde inte öppna Windows".into(),
                "Försök igen från Start-menyn.".into(),
                false,
            ));
        }
    }
    fn scroll(&mut self, delta: i32) {
        self.start = (self.start as i32 + delta)
            .clamp(0, self.rows().saturating_sub(self.visible()) as i32)
            as usize;
        self.cursor = None;
    }
    fn move_row(&mut self, d: i32) {
        if self.rows() == 0 {
            return;
        }
        let old = self
            .cursor
            .map(|s| s as i32)
            .unwrap_or(self.start as i32 - d.signum());
        let next = (old + d).clamp(0, self.rows() as i32 - 1) as usize;
        self.cursor = Some(next);
        if next < self.start {
            self.start = next
        }
        if next >= self.start + self.visible() {
            self.start = next + 1 - self.visible();
        }
    }
    fn press(&mut self, id: usize) {
        match id {
            i if (TABS..TABS + 4).contains(&i) => self.select_tab(SECTIONS[i - TABS]),
            REFRESH => self.load(),
            MANUAL => {
                self.manual = self.search.clone();
                self.view = View::Manual;
            }
            BACK | CANCEL => self.back(),
            CONFIRM => self.confirm(),
            WINDOWS => self.open("ms-settings:appsfeatures"),
            PERMANENT => {
                if let View::Stored(n, false) = self.view {
                    self.view = View::Stored(n, true)
                }
            }
            MORE => {
                self.more = !self.more;
                self.reset_rows();
            }
            GO_VAULT => self.select_tab(Tab::Vault),
            CHOOSE if matches!(self.view, View::Found(false)) => {
                let available: BTreeSet<_> = self
                    .report
                    .matches
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| i.blocked.is_none())
                    .map(|(i, _)| i)
                    .collect();
                if available == self.picked {
                    self.picked.clear()
                } else {
                    self.picked = available;
                }
            }
            PREVIOUS => self.scroll(-(self.visible() as i32)),
            NEXT => self.scroll(self.visible() as i32),
            COMMAND_LEFT | COMMAND_RIGHT if matches!(self.view, View::Program(..)) => {
                let last = self.command_pages.get().saturating_sub(1);
                let page = self.command_page.min(last);
                self.command_page = if id == COMMAND_LEFT {
                    page.saturating_sub(1)
                } else {
                    (page + 1).min(last)
                };
            }
            NAME | PUBLISHER | SIZE | DATE => {
                let s = match id {
                    PUBLISHER => Sort::Publisher,
                    SIZE => Sort::Size,
                    DATE => Sort::Date,
                    _ => Sort::Name,
                };
                self.reverse = s == self.sort && !self.reverse;
                self.sort = s;
                self.filter();
            }
            FOLDER => {
                if let View::Program(i, _) = self.view
                    && let Some(path) = &self.catalog.all[i].dir
                    && crate::remnants::chain(path).is_ok()
                    && path.is_dir()
                {
                    let folder = path.to_string_lossy().to_string();
                    self.open(&folder);
                }
            }
            i if (SHORTCUT..SHORTCUT + 3).contains(&i) => self.open(SHORTCUTS[i - SHORTCUT].1),
            n if n >= BROWSE && matches!(self.view, View::Found(_)) => {
                if let Some(item) = self.report.matches.get(n - BROWSE)
                    && !item.address.area.registry()
                    && let Ok(path) = item.address.path(&self.roots)
                    && crate::remnants::chain(&path).is_ok()
                    && path.is_dir()
                {
                    self.open(&path.to_string_lossy());
                }
            }
            n if n >= ROW => self.enter_row(n - ROW),
            _ => {}
        }
    }
}
impl App for Installer {
    fn product(&self) -> &'static str {
        "Uninstaller"
    }
    fn dimensions(&self) -> (i32, i32, i32, i32) {
        (1056, 718, 820, 548)
    }
    fn render(&self, f: &mut Frame) {
        self.paint(f);
    }
    fn close_ok(&self) -> bool {
        // A running vendor process can continue independently. A vault write must finish first.
        self.job.is_none() || self.can_leave
    }
    fn input(&self) -> &str {
        if matches!(self.view, View::Manual) {
            &self.manual
        } else {
            &self.search
        }
    }
    fn tick_ms(&self) -> u32 {
        if self.job.is_some() { 125 } else { 0 }
    }
    fn event(&mut self, ev: Event) -> bool {
        if matches!(ev, Event::Tick) {
            return self.tick();
        }
        if let Event::Resize(_, h) = ev {
            self.height = h;
            self.start = self.start.min(self.rows().saturating_sub(self.visible()));
            return true;
        }
        if self.job.is_some() {
            return false;
        }
        match ev {
            Event::Click(i) => self.press(i),
            Event::Search(s) if matches!(self.view, View::Manual) => self.manual = s,
            Event::Search(s) if self.tab == Tab::Programs && matches!(self.view, View::List) => {
                self.search = s;
                self.filter();
            }
            Event::Wheel(d) if self.rows() > 0 => self.scroll(d * 3),
            Event::Wheel(d) if matches!(self.view, View::Program(..)) => {
                self.press(if d > 0 { COMMAND_RIGHT } else { COMMAND_LEFT })
            }
            Event::Key(VK_RIGHT | VK_NEXT, _) if matches!(self.view, View::Program(..)) => {
                self.press(COMMAND_RIGHT)
            }
            Event::Key(VK_LEFT | VK_PRIOR, _) if matches!(self.view, View::Program(..)) => {
                self.press(COMMAND_LEFT)
            }
            Event::Key(VK_ESCAPE, _) => self.back(),
            Event::Key(VK_F5, _) => self.load(),
            Event::Key(k, true) if (VK_1..=VK_4).contains(&k) => {
                self.select_tab(SECTIONS[(k - VK_1) as usize])
            }
            Event::Key(VK_RETURN, _) if matches!(self.view, View::Manual) => self.confirm(),
            Event::Key(VK_RETURN | VK_SPACE, _) if self.rows() > 0 => {
                self.enter_row(self.cursor.unwrap_or(self.start))
            }
            Event::Key(VK_UP, _) => self.move_row(-1),
            Event::Key(VK_DOWN, _) => self.move_row(1),
            Event::Key(VK_NEXT, _) => self.move_row(self.visible() as i32),
            Event::Key(VK_PRIOR, _) => self.move_row(-(self.visible() as i32)),
            Event::Key(VK_HOME, _) => self.move_row(-(self.rows() as i32)),
            Event::Key(VK_END, _) => {
                self.cursor = Some(0);
                self.move_row(self.rows() as i32);
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        inventory::fixture,
        remnants::{Address, Area, Candidate, Stamp},
        vault::Receipt,
    };
    fn sample() -> Installer {
        let mut inventory = Inventory::default();
        for (i, (name, publi)) in [
            ("Atlas Studio", "Nordform"),
            ("Berg Editor", "Berg"),
            ("Daylight", "Kurva Labs"),
            ("Fjäll Notes", "Verkstad"),
            ("Fyr", "Nordform"),
            ("Hamn", "Hamn Software"),
            ("Karta", "Länsdata"),
            ("Kompassen", "Verkstad"),
            ("Ljus", "Studio AB"),
            ("Mikro", "Nordform"),
            ("Norden", "Nordform"),
            ("Sol", "Studio AB"),
            ("Vind", "Studio AB"),
        ]
        .iter()
        .enumerate()
        {
            let mut item = fixture(name, name, "");
            item.publisher = publi.to_string();
            item.version = format!("{}.{}.0", i % 3 + 1, i + 1);
            item.date = Some(format!("2026-{:02}-{:02}", 1 + i % 12, i + 3));
            item.size = Some((i as u64 + 1) * 32 * 1024 * 1024);
            inventory.all.push(item);
        }
        Installer::from(inventory)
    }
    #[test]
    fn no_action_on_first_selection_or_enter() {
        let mut app = sample();
        app.event(Event::Click(ROW));
        assert!(matches!(app.view, View::Program(..)));
        app.event(Event::Key(VK_RETURN, false));
        assert!(app.job.is_none());
        app.event(Event::Click(CANCEL));
        assert!(matches!(app.view, View::List));
        app.event(Event::Search("Studio Nordform".into()));
        assert_eq!(app.rows(), 1);
        app.event(Event::Key(VK_ESCAPE, false));
        assert_eq!(app.rows(), 13);
        app.event(Event::Click(SIZE));
        assert_eq!(app.programs[0], 12);
        app.event(Event::Click(SIZE));
        assert_eq!(app.programs[0], 0);
    }
    #[test]
    fn update_and_selection_are_separate_from_changes() {
        let mut app = sample();
        app.event(Event::Click(TABS + 2));
        if app.effects[0].is_some() {
            app.event(Event::Click(ROW));
            assert!(matches!(app.view, View::Effect(..)));
        }
        assert!(app.job.is_none());
        app.event(Event::Key(VK_ESCAPE, false));
        assert!(matches!(app.view, View::List));
    }
    fn matches() -> Vec<Candidate> {
        [
            Area::Local,
            Area::Roaming,
            Area::UserRegistry,
            Area::ProgramFiles,
        ]
        .into_iter()
        .map(|area| {
            let address = Address {
                area,
                vendor: None,
                leaf: "Atlas Studio".into(),
            };
            Candidate {
                address,
                stamp: Stamp {
                    entries: 5,
                    bytes: 10240,
                    mark: 0,
                },
                display: format!(r"{}\Atlas Studio", area.label()),
                blocked: (!area.user()).then(|| "Delad systemplats. Endast granskning.".into()),
            }
        })
        .collect()
    }
    #[test]
    fn no_preselection_and_explicit_review() {
        let mut app = sample();
        app.report.matches = matches();
        app.view = View::Found(false);
        app.press(CONFIRM);
        assert!(app.picked.is_empty());
        app.press(ROW + 3);
        assert!(app.picked.is_empty());
        app.press(CHOOSE);
        assert_eq!(app.picked.len(), 3);
        app.press(CONFIRM);
        assert!(matches!(app.view, View::Found(true)));
        assert!(app.job.is_none());
        app.press(CANCEL);
        assert!(matches!(app.view, View::Found(false)));
    }
    #[test]
    fn snapshots() {
        let mut app = sample();
        ui::preview(&app, "uninstaller-demo", 1056, 718, false, 1.);
        app.height = 548;
        ui::preview(&app, "uninstaller-small", 820, 548, true, 1.);
        app.view = View::Program(
            0,
            Ok(Plan {
                file: None,
                exe: r"C:\Program Files\Atlas Studio\uninstall.exe".into(),
                args: "/remove".into(),
                msi: false,
            }),
        );
        ui::preview(&app, "uninstaller-review", 820, 548, false, 1.);
        if let View::Program(_, Ok(plan)) = &mut app.view {
            plan.args = format!("--profil {} --slut", "Övning123".repeat(75));
        }
        ui::preview(&app, "uninstaller-command", 820, 548, false, 1.);
        if std::env::var_os("SEEBERG_TEST_PREVIEW").is_some() {
            assert!(app.command_pages.get() > 1);
            for _ in 0..app.command_pages.get() {
                app.event(Event::Key(VK_RIGHT, false));
            }
            assert_eq!(app.command_page, app.command_pages.get() - 1);
            ui::preview(&app, "uninstaller-command-end", 820, 548, false, 1.);
        }
        app.view = View::Manual;
        ui::preview(&app, "uninstaller-manual", 820, 548, true, 1.);
        app.view = View::Found(false);
        app.report.matches = matches();
        app.product = Some(Product {
            name: "Atlas Studio".into(),
            publisher: "Nordform".into(),
        });
        app.picked.insert(1);
        app.picked.insert(2);
        ui::preview(&app, "uninstaller-found", 820, 548, false, 1.);
        app.tab = Tab::Optimize;
        app.effects = [Some(false), Some(true), Some(true)];
        app.view = View::List;
        ui::preview(&app, "uninstaller-effects", 820, 548, false, 1.);
        app.view = View::Effect(1, true);
        ui::preview(&app, "uninstaller-toggle", 820, 548, true, 1.);
        app.tab = Tab::Vault;
        app.view = View::List;
        app.vault.items.push(Receipt {
            id: "demo".into(),
            address: app.report.matches[2].address.clone(),
            when: "2026-12-29 17:20".into(),
            stamp: Stamp::default(),
        });
        ui::preview(&app, "uninstaller-vault", 820, 548, true, 1.);
        app.view = View::Stored(0, true);
        ui::preview(&app, "uninstaller-purge", 820, 548, true, 1.);
    }
    #[test]
    fn actual_read_only_views() {
        if std::env::var_os("SEEBERG_TEST_PREVIEW").is_none() {
            return;
        }
        let mut app = Installer::new();
        ui::preview(&app, "uninstaller-live", 1056, 718, false, 1.);
        app.select_tab(Tab::Inbox);
        ui::preview(&app, "uninstaller-inbox", 1056, 718, false, 1.);
        app.more = true;
        ui::preview(&app, "uninstaller-extra", 1056, 718, false, 1.25);
    }
}
