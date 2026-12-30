//! Read Add/Remove Programs without WMI Win32_Product, which can run MSI consistency checks.
use std::{cmp::Ordering, io, path::PathBuf};
use winreg::{RegKey, enums::*};
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
#[cfg(test)]
thread_local! {pub static TEST_FILE:std::cell::RefCell<Option<PathBuf>>=const{std::cell::RefCell::new(None)};}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    User,
    Machine64,
    Machine32,
}
impl Scope {
    fn root(self) -> io::Result<RegKey> {
        #[cfg(test)]
        if let Some(path) = TEST_FILE.with(|f| f.borrow().clone()) {
            if self != Self::User {
                return Err(io::ErrorKind::NotFound.into());
            }
            return RegKey::load_app_key(path, true)?.open_subkey(UNINSTALL);
        }
        let (key, view) = match self {
            Self::Machine64 => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
            Self::Machine32 => (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
            Self::User => (HKEY_CURRENT_USER, 0),
        };
        RegKey::predef(key).open_subkey_with_flags(UNINSTALL, KEY_READ | view)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::User => "Ditt konto",
            Self::Machine64 => "Alla användare",
            Self::Machine32 => "Alla användare · 32 bitar",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id {
    pub scope: Scope,
    pub key: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub id: Id,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub size: Option<u64>,
    pub date: Option<String>,
    pub dir: Option<PathBuf>,
    pub command: String,
    pub icon: String,
    pub msi: bool,
    pub locked: bool,
}
fn string(k: &RegKey, name: &str) -> String {
    k.get_value::<String, _>(name)
        .unwrap_or_default()
        .trim_matches('\0')
        .trim()
        .to_owned()
}
fn flag(k: &RegKey, name: &str) -> bool {
    k.get_value::<u32, _>(name)
        .map_or_else(|_| string(k, name) == "1", |n| n != 0)
}
fn date(input: &str) -> Option<String> {
    if input.len() != 8 || !input.bytes().all(|n| n.is_ascii_digit()) {
        return None;
    }
    let month = input[4..6].parse::<usize>().ok()?;
    let year = input[..4].parse::<u32>().ok()?;
    let days = if year.is_multiple_of(400) || (year.is_multiple_of(4) && !year.is_multiple_of(100))
    {
        29
    } else {
        28
    };
    let d = input[6..8].parse::<u32>().ok()?;
    if year < 1980
        || month == 0
        || month > 12
        || d == 0
        || d > [31, days, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1]
    {
        return None;
    }
    Some(format!("{}-{}-{}", &input[..4], &input[4..6], &input[6..8]))
}
impl Program {
    fn read(id: Id, k: &RegKey) -> Self {
        let location = string(k, "InstallLocation").trim_matches('"').to_owned();
        let size = k
            .get_value::<u32, _>("EstimatedSize")
            .ok()
            .map(u64::from)
            .or_else(|| k.get_value::<u64, _>("EstimatedSize").ok())
            .and_then(|v| v.checked_mul(1024))
            .filter(|n| *n > 0);
        let kind = string(k, "ReleaseType").to_ascii_lowercase();
        let locked = flag(k, "NoRemove")
            || flag(k, "SystemComponent")
            || !string(k, "ParentKeyName").is_empty()
            || matches!(
                kind.as_str(),
                "security update" | "hotfix" | "update" | "update rollup" | "service pack"
            );
        let name = string(k, "DisplayName");
        Self {
            id,
            name,
            publisher: string(k, "Publisher"),
            version: string(k, "DisplayVersion"),
            date: date(&string(k, "InstallDate")),
            dir: (!location.is_empty()).then(|| PathBuf::from(location)),
            size,
            command: string(k, "UninstallString"),
            icon: string(k, "DisplayIcon"),
            msi: flag(k, "WindowsInstaller"),
            locked,
        }
    }
    pub fn visible(&self) -> bool {
        !self.locked && !self.name.is_empty()
    }
    pub fn matches(&self, q: &str) -> bool {
        if q.is_empty() {
            return true;
        }
        let hay = format!("{} {} {}", self.name, self.publisher, self.version).to_lowercase();
        q.split_whitespace()
            .all(|term| hay.contains(&term.to_lowercase()))
    }
    pub fn description(&self) -> String {
        [self.publisher.as_str(), self.version.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("  ·  ")
    }
}
pub fn find(id: &Id) -> io::Result<Option<Program>> {
    match id.scope.root().and_then(|k| k.open_subkey(&id.key)) {
        Ok(k) => Ok(Some(Program::read(id.clone(), &k))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
#[derive(Default, Debug)]
pub struct Inventory {
    pub all: Vec<Program>,
    pub errors: usize,
}
pub fn load() -> Inventory {
    let mut list = Inventory::default();
    for scope in [Scope::User, Scope::Machine64, Scope::Machine32] {
        let root = match scope.root() {
            Ok(k) => k,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                list.errors += 1;
                continue;
            }
        };
        for key in root.enum_keys() {
            let Ok(key) = key else {
                list.errors += 1;
                continue;
            };
            match root.open_subkey(&key) {
                Ok(k) => list.all.push(Program::read(Id { scope, key }, &k)),
                Err(_) => list.errors += 1,
            }
        }
    }
    list
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Name,
    Size,
    Date,
    Publisher,
}
fn cmp_opt<T: Ord>(a: &Option<T>, b: &Option<T>, reverse: bool) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            if reverse {
                a.cmp(b)
            } else {
                b.cmp(a)
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}
impl Inventory {
    pub fn view(&self, q: &str, sort: Sort, reverse: bool) -> Vec<usize> {
        let mut keys: Vec<_> = self
            .all
            .iter()
            .enumerate()
            .filter(|(_, p)| p.visible() && p.matches(q))
            .map(|(i, p)| (i, p, p.name.to_lowercase(), p.publisher.to_lowercase()))
            .collect();
        keys.sort_by(|(_, a, an, ap), (_, b, bn, bp)| {
            let asc = |order: Ordering| if reverse { order.reverse() } else { order };
            let primary = match sort {
                Sort::Size => cmp_opt(&a.size, &b.size, reverse),
                Sort::Date => cmp_opt(&a.date, &b.date, reverse),
                Sort::Name => asc(an.cmp(bn)),
                Sort::Publisher => asc(ap.cmp(bp)),
            };
            primary.then(an.cmp(bn)).then(a.id.cmp(&b.id))
        });
        keys.into_iter().map(|(i, ..)| i).collect()
    }
}
pub fn bytes(n: u64) -> String {
    let mut count = n as f64;
    let mut unit = "B";
    for u in ["kB", "MB", "GB", "TB"] {
        if count < 1024.0 {
            break;
        }
        unit = u;
        count /= 1024.;
    }
    if unit == "B" || count >= 100.0 {
        format!("{count:.0} {unit}")
    } else {
        format!("{count:.1} {unit}").replace('.', ",")
    }
}

#[cfg(test)]
pub fn fixture(name: &str, key: &str, cmd: &str) -> Program {
    Program {
        id: Id {
            scope: Scope::User,
            key: key.into(),
        },
        name: name.into(),
        publisher: "Studio".into(),
        version: "1.2".into(),
        size: None,
        date: None,
        dir: None,
        command: cmd.into(),
        icon: String::new(),
        msi: false,
        locked: false,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_id_and_unknown_size_last() {
        let mut a = fixture("Same", "b", "");
        a.size = Some(48000);
        let mut b = a.clone();
        b.id.key = "a".into();
        let c = fixture("Other", "c", "");
        let mut d = fixture("Hidden", "d", "");
        d.locked = true;
        let list = Inventory {
            all: vec![a, b, c, d],
            errors: 0,
        };
        for r in [true, false] {
            assert_eq!(list.view("", Sort::Size, r), [1, 0, 2]);
        }
        assert_eq!(list.view("studio SAM", Sort::Name, false), [1, 0]);
        assert_eq!(list.view("other", Sort::Name, false), [2]);
    }
    #[test]
    fn validates_service_dates() {
        assert_eq!(date("20240229").as_deref(), Some("2024-02-29"));
        assert!(date("20230229").is_none());
        assert!(date("20241300").is_none());
        assert!(date("????????").is_none());
    }
    #[test]
    fn real_inventory_read_only() {
        let before = std::time::Instant::now();
        let data = load();
        let view = data.view("", Sort::Name, false);
        println!(
            "{} shown, {} protected/unnamed, {} inaccessible, {} ms",
            view.len(),
            data.all.len() - view.len(),
            data.errors,
            before.elapsed().as_millis()
        );
        let keys: std::collections::BTreeSet<_> = data.all.iter().map(|p| &p.id).collect();
        assert_eq!(data.all.len(), keys.len());
    }
}
