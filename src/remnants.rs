//! Exact, bounded discovery. A product name is never a path. System-wide matches are
//! visible for inspection only. Every actionable match is revalidated by vault::store.
use crate::{
    hive,
    inventory::{Inventory, Program},
    uninstall::{self, Outcome},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs, io,
    os::windows::{ffi::OsStringExt, fs::MetadataExt},
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::{
    Win32::{
        Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT, System::Com::CoTaskMemFree, UI::Shell::*,
    },
    core::GUID,
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Area {
    Local,
    Roaming,
    Low,
    LocalPrograms,
    Menu,
    UserRegistry,
    ProgramData,
    ProgramFiles,
    ProgramFiles32,
    MachineRegistry,
    MachineRegistry32,
}
impl Area {
    pub fn registry(self) -> bool {
        matches!(
            self,
            Self::UserRegistry | Self::MachineRegistry | Self::MachineRegistry32
        )
    }
    pub fn user(self) -> bool {
        matches!(
            self,
            Self::Local
                | Self::Roaming
                | Self::Low
                | Self::LocalPrograms
                | Self::Menu
                | Self::UserRegistry
        )
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Roaming => "Roaming",
            Self::Low => "LocalLow",
            Self::LocalPrograms => "Lokala program",
            Self::Menu => "Startmeny",
            Self::UserRegistry => "HKCU",
            Self::ProgramData => "ProgramData",
            Self::ProgramFiles => "Program Files",
            Self::ProgramFiles32 => "Program Files (x86)",
            Self::MachineRegistry => "HKLM",
            Self::MachineRegistry32 => "HKLM · 32 bitar",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Address {
    pub area: Area,
    pub vendor: Option<String>,
    pub leaf: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Stamp {
    pub entries: u64,
    pub bytes: u64,
    pub mark: u64,
}
impl Stamp {
    pub fn feed(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.mark = self.mark.wrapping_mul(1099511628211) ^ u64::from(*b)
        }
    }
}
#[derive(Debug, Clone)]
pub struct Candidate {
    pub address: Address,
    pub display: String,
    pub stamp: Stamp,
    pub blocked: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Product {
    pub name: String,
    pub publisher: String,
}
impl Product {
    pub fn from(p: &Program) -> Self {
        Self {
            name: p.name.clone(),
            publisher: p.publisher.clone(),
        }
    }
    fn names(&self) -> BTreeSet<String> {
        let name = self.name.trim();
        let mut names = BTreeSet::new();
        if allowed(name) {
            names.insert(name.into());
        }
        let mut simple = name;
        for suffix in [
            " (x64)",
            " (x86)",
            " (64-bit)",
            " (32-bit)",
            " (64 bit)",
            " (32 bit)",
            " x64",
            " x86",
        ] {
            if simple.to_ascii_lowercase().ends_with(suffix) {
                simple = simple[..simple.len() - suffix.len()].trim_end();
                break;
            }
        }
        if allowed(simple) {
            names.insert(simple.into());
        }
        if let Some((base, end)) = simple.rsplit_once(' ') {
            let ver = end.trim_start_matches(['v', 'V']);
            if ver.contains('.')
                && ver
                    .split('.')
                    .all(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
                && allowed(base)
            {
                names.insert(base.into());
                if let Some(title) = base.strip_suffix(" version")
                    && allowed(title)
                {
                    names.insert(title.into());
                }
            }
        }
        names
    }
    pub fn valid(&self) -> bool {
        !self.names().is_empty()
    }
}
pub fn allowed(name: &str) -> bool {
    if name.trim() != name
        || !(3..=128).contains(&name.encode_utf16().count())
        || name.starts_with('.')
        || name.ends_with('.')
        || name.contains(['\\', '/', ':', '?', '*', '"', '<', '>', '|', '%', '~'])
        || !name.chars().any(|c| c.is_alphabetic())
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return false;
    }
    let s = name.to_lowercase();
    let first = s.split('.').next().unwrap_or("").trim_end();
    if matches!(first, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
        || first
            .strip_prefix("com")
            .or_else(|| first.strip_prefix("lpt"))
            .is_some_and(|suffix| {
                matches!(suffix, "¹" | "²" | "³")
                    || (suffix.len() == 1 && suffix.as_bytes()[0].is_ascii_digit())
            })
    {
        return false;
    }
    if s.starts_with("seebergvault-") || s.starts_with("seeberg uninstaller") {
        return false;
    }
    !matches!(
        s.as_str(),
        "windows"
            | "windows nt"
            | "windows defender"
            | "windows security"
            | "windows portable devices"
            | "windows kits"
            | "windows media player"
            | "windowsupdate"
            | "windows search"
            | "microsoft"
            | "microsoft shared"
            | "ms"
            | "classes"
            | "currentversion"
            | "system"
            | "system32"
            | "syswow64"
            | "appdata"
            | "local"
            | "locallow"
            | "roaming"
            | "users"
            | "public"
            | "desktop"
            | "default"
            | "application data"
            | "config"
            | "configuration"
            | "data"
            | "app data"
            | "settings"
            | "logs"
            | "apps"
            | "plugins"
            | "extensions"
            | "backup"
            | "backups"
            | "games"
            | "saved games"
            | "launcher"
            | "launchers"
            | "profiles"
            | "user data"
            | "valve"
            | "steam"
            | "steamapps"
            | "programs"
            | "programfiles"
            | "program files"
            | "program files (x86)"
            | "programdata"
            | "common"
            | "common files"
            | "shared"
            | "shared data"
            | "packages"
            | "package cache"
            | "temp"
            | "tmp"
            | "start menu"
            | "startup"
            | "software"
            | "policies"
            | "clients"
            | "registeredapplications"
            | "installer"
            | "internet explorer"
            | "cache"
            | "credentials"
            | "cryptneturlcache"
            | "crypto"
            | "protect"
            | "systemcertificates"
            | "services"
            | "environment"
            | "control panel"
            | "wow6432node"
            | "onedrive"
            | "documents"
            | "downloads"
            | "cloudstore"
            | "templates"
            | "fonts"
            | "history"
            | "publishers"
            | "connecteddevicesplatform"
            | "google"
            | "mozilla"
            | "nvidia"
            | "nvidia corporation"
            | "amd"
            | "intel"
            | "apple"
            | "apple computer"
            | "adobe"
            | "d3dscache"
            | "crashdumps"
            | "drivers"
            | "sdk"
            | "dotnet"
            | "windowsapps"
            | "microsoft.net"
            | "application"
            | "applications"
            | "systemapps"
            | "core"
            | "shared components"
    )
}
impl Address {
    pub fn validate(&self) -> Outcome<()> {
        if !allowed(self.leaf.trim_end_matches(".lnk"))
            || !allowed(&self.leaf)
            || self.vendor.as_deref().is_some_and(|s| !allowed(s))
        {
            return Err("Ogiltigt eller skyddat namn.".into());
        }
        if self.leaf.to_lowercase().ends_with(".lnk") && self.area != Area::Menu {
            return Err("Ogiltig genväg.".into());
        }
        Ok(())
    }
    pub fn parent(&self, roots: &Roots) -> Outcome<PathBuf> {
        self.validate()?;
        let mut path = roots
            .dirs
            .get(&self.area)
            .cloned()
            .ok_or("Okänd rotmapp.")?;
        if let Some(v) = &self.vendor {
            path.push(v);
        }
        Ok(path)
    }
    pub fn path(&self, roots: &Roots) -> Outcome<PathBuf> {
        Ok(self.parent(roots)?.join(&self.leaf))
    }
    pub fn display(&self, roots: &Roots) -> String {
        if self.area.registry() {
            let parent = self
                .vendor
                .as_ref()
                .map(|s| format!(r"{s}\"))
                .unwrap_or_default();
            let root = match self.area {
                Area::UserRegistry => r"HKCU\Software",
                Area::MachineRegistry32 => r"HKLM\Software\WOW6432Node",
                _ => r"HKLM\Software",
            };
            format!(r"{root}\{parent}{}", self.leaf)
        } else {
            self.path(roots)
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        }
    }
}
pub struct Roots {
    pub dirs: BTreeMap<Area, PathBuf>,
}
fn known(id: &GUID) -> Option<PathBuf> {
    let mut p = null_mut();
    unsafe {
        if SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY as u32, null_mut(), &mut p) < 0
            || p.is_null()
        {
            return None;
        }
        let mut len = 0;
        while *p.add(len) != 0 {
            len += 1
        }
        let name = OsString::from_wide(std::slice::from_raw_parts(p, len));
        CoTaskMemFree(p.cast());
        Some(PathBuf::from(name))
    }
}
impl Roots {
    pub fn system() -> Self {
        use Area::*;
        let mut dirs = BTreeMap::new();
        for (area, id) in [
            (Local, FOLDERID_LocalAppData),
            (Roaming, FOLDERID_RoamingAppData),
            (Low, FOLDERID_LocalAppDataLow),
            (Menu, FOLDERID_Programs),
            (ProgramData, FOLDERID_ProgramData),
            (ProgramFiles, FOLDERID_ProgramFiles),
            (ProgramFiles32, FOLDERID_ProgramFilesX86),
        ] {
            if let Some(path) = known(&id) {
                dirs.insert(area, path);
            }
        }
        if let Some(local) = dirs.get(&Local) {
            dirs.insert(LocalPrograms, local.join("Programs"));
        }
        Self { dirs }
    }
    pub fn vault(&self) -> Outcome<PathBuf> {
        Ok(self
            .dirs
            .get(&Area::Local)
            .ok_or("LocalAppData saknas.")?
            .join("Seeberg Uninstaller")
            .join("Karantän"))
    }
}
pub fn chain(path: &Path) -> io::Result<()> {
    if !uninstall::fixed_drive(path) {
        return Err(io::Error::other("Endast lokala, fasta enheter stöds."));
    }
    let mut p = PathBuf::new();
    for c in path.components() {
        p.push(c.as_os_str());
        if !p.is_absolute() {
            continue;
        }
        let m = fs::symlink_metadata(&p)?;
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other("Länkar och kopplingspunkter hoppas över."));
        }
    }
    Ok(())
}
pub fn inspect_file(path: &Path, shortcut: bool) -> io::Result<Stamp> {
    chain(path)?;
    if !shortcut && !path.is_dir() {
        return Err(io::Error::other("Inte en programmapp."));
    }
    if shortcut && !path.is_file() {
        return Err(io::Error::other("Inte en genväg."));
    }
    let mut stamp = Stamp::default();
    let mut todo = vec![(path.to_owned(), 0u32)];
    while let Some((current, depth)) = todo.pop() {
        let m = fs::symlink_metadata(&current)?;
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other("Innehåller länk eller kopplingspunkt."));
        }
        if depth > 40 || stamp.entries >= 50_000 {
            return Err(io::Error::other("Överstiger gränsen för säker granskning."));
        }
        if depth != 0 {
            stamp.feed(
                current
                    .strip_prefix(path)
                    .unwrap()
                    .as_os_str()
                    .as_encoded_bytes(),
            );
        }
        stamp.entries += 1;
        stamp.feed(&m.last_write_time().to_le_bytes());
        stamp.feed(&m.file_attributes().to_le_bytes());
        if m.is_file() {
            stamp.bytes = stamp.bytes.saturating_add(m.len());
            stamp.feed(&m.len().to_le_bytes());
        } else if m.is_dir() {
            let mut children = Vec::new();
            for entry in fs::read_dir(&current)? {
                if children.len() + todo.len() + stamp.entries as usize >= 50_000 {
                    return Err(io::Error::other("För många filer för säker granskning."));
                }
                children.push(entry?.path());
            }
            children.sort();
            todo.extend(children.into_iter().map(|p| (p, depth + 1)));
        } else {
            return Err(io::Error::other("Okänd filtyp."));
        }
    }
    Ok(stamp)
}
pub fn inspect(roots: &Roots, address: &Address) -> io::Result<Stamp> {
    address.validate().map_err(io::Error::other)?;
    if address.area.registry() {
        hive::inspect(address, None)
    } else {
        inspect_file(
            &address.path(roots).map_err(io::Error::other)?,
            address.area == Area::Menu && address.leaf.ends_with(".lnk"),
        )
    }
}
pub fn conflict(a: &Address, roots: &Roots, inventory: &Inventory) -> Option<String> {
    if inventory.errors != 0 {
        return Some("Alla programposter kunde inte verifieras.".into());
    }
    if !a.area.user() {
        return Some("Delad systemplats. Endast granskning.".into());
    }
    let name = a.leaf.trim_end_matches(".lnk").to_lowercase();
    let path = a
        .path(roots)
        .ok()
        .map(|p| p.to_string_lossy().to_lowercase());
    for p in &inventory.all {
        let product = p.name.to_lowercase();
        let shares_name = product == name
            || product
                .strip_prefix(&name)
                .is_some_and(|tail| tail.starts_with([' ', '.', '-', '_', '(']))
            || p.publisher.to_lowercase() == name
            || p.id.key.to_lowercase() == name;
        let shares_path = path.as_ref().is_some_and(|base| {
            let base = Path::new(base);
            p.dir.as_ref().is_some_and(|d| {
                let s = d.to_string_lossy().to_lowercase();
                let dir = Path::new(&s);
                dir.starts_with(base) || base.starts_with(dir)
            }) || p
                .command
                .to_lowercase()
                .contains(&(base.to_string_lossy().to_string() + r"\"))
        });
        if shares_name || shares_path {
            return Some("Kan användas av ett installerat program.".into());
        }
    }
    None
}
#[derive(Default, Debug)]
pub struct Scan {
    pub matches: Vec<Candidate>,
    pub skipped: usize,
}
pub fn scan(product: &Product, roots: &Roots, inventory: &Inventory) -> Scan {
    use Area::*;
    let mut report = Scan::default();
    let mut targets = BTreeSet::new();
    let mut publishers = BTreeSet::new();
    let vendor = product.publisher.trim_end_matches('.');
    if allowed(vendor) {
        publishers.insert(vendor.to_owned());
    }
    for suffix in [
        " Inc",
        ", Inc",
        " LLC",
        " Ltd",
        " AB",
        " GmbH",
        " Corporation",
        " Studios",
        " Software",
    ] {
        if let Some(short) = vendor.strip_suffix(suffix) {
            let short = short.trim_end_matches(',');
            if allowed(short) {
                publishers.insert(short.to_owned());
            }
        }
    }
    for name in product.names() {
        for area in
            roots
                .dirs
                .keys()
                .copied()
                .chain([UserRegistry, MachineRegistry, MachineRegistry32])
        {
            let mut leaves = vec![name.clone()];
            if area == Menu {
                leaves.push(format!("{name}.lnk"));
            }
            let mut vendors = vec![None];
            vendors.extend(
                publishers
                    .iter()
                    .filter(|v| !v.eq_ignore_ascii_case(&name))
                    .cloned()
                    .map(Some),
            );
            for vendor in vendors {
                for leaf in &leaves {
                    targets.insert(Address {
                        area,
                        vendor: vendor.clone(),
                        leaf: leaf.clone(),
                    });
                }
            }
        }
    }
    for address in targets {
        match inspect(roots, &address) {
            Ok(stamp) => {
                let display = address.display(roots);
                let blocked = conflict(&address, roots, inventory);
                report.matches.push(Candidate {
                    address,
                    stamp,
                    display,
                    blocked,
                });
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => report.skipped += 1,
        }
    }
    report
}

/// Supplement an exact-name scan with the product's registered installation folder.
/// Only dedicated, validated paths inside known software locations are considered.
/// A mismatch between folder and product is visible but cannot be moved.
pub fn after_removal(p: &Program, exe: &Path, roots: &Roots, inventory: &Inventory) -> Scan {
    let product = Product::from(p);
    let mut report = scan(&product, roots, inventory);
    let Some(dir) = p.dir.as_ref() else {
        return report;
    };
    let dir = PathBuf::from(dir.to_string_lossy().trim_end_matches('\\'));
    if !uninstall::local_path(&dir) {
        return report;
    }
    let normalize = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    for area in [
        Area::LocalPrograms,
        Area::Local,
        Area::Roaming,
        Area::ProgramFiles,
        Area::ProgramFiles32,
    ] {
        let Some(root) = roots.dirs.get(&area) else {
            continue;
        };
        let Ok(relative) = dir.strip_prefix(root) else {
            continue;
        };
        let pieces: Vec<_> = relative
            .iter()
            .map(|n| n.to_string_lossy().to_string())
            .collect();
        let (vendor, leaf) = match pieces.as_slice() {
            [leaf] => (None, leaf.clone()),
            [v, leaf] => (Some(v.clone()), leaf.clone()),
            _ => continue,
        };
        let address = Address { area, vendor, leaf };
        if address.validate().is_err() {
            continue;
        }
        let display = address.display(roots);
        if report
            .matches
            .iter()
            .any(|m| m.display.eq_ignore_ascii_case(&display))
        {
            break;
        }
        let owned = exe.starts_with(&dir)
            && product
                .names()
                .iter()
                .any(|n| normalize(n) == normalize(&address.leaf));
        match inspect(roots, &address) {
            Ok(stamp) => {
                let blocked = conflict(&address, roots, inventory)
                    .or_else(|| (!owned).then(|| "Registrerad mapp. Ägarskap är osäkert.".into()));
                report.matches.push(Candidate {
                    address,
                    stamp,
                    display,
                    blocked,
                });
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => report.skipped += 1,
        }
        break;
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_traversal_and_no_shared_roots() {
        for n in [
            "ab",
            "..",
            "Shared",
            "Microsoft",
            "NUL.exe",
            "TEMP",
            "C:",
            "Shared.",
            "one/two",
            "..\\thing",
            "example:stream",
            "CrashDumps",
            "Packages",
            "Data",
            "Games",
            "Config",
            "Windows NT",
            "Steam",
            "LPT³.txt",
            "COM¹",
            "Classes",
            "foo\u{202e}exe",
            "COM1",
            " One",
        ] {
            assert!(!allowed(n), "{n}");
        }
        assert!(allowed("Exempel 2.4"));
        assert!(allowed("Ångström"));
    }
    #[test]
    fn strips_only_known_suffixes() {
        let p = Product {
            name: "Demo 4.2 (x64)".to_owned(),
            publisher: "Studio".to_owned(),
        };
        assert_eq!(
            p.names().into_iter().collect::<Vec<_>>(),
            ["Demo", "Demo 4.2", "Demo 4.2 (x64)"]
        );
        assert!(
            Product {
                name: "Demo Tools".into(),
                publisher: String::new()
            }
            .names()
            .len()
                == 1
        );
    }
    #[test]
    fn dedicated_install_folder_must_be_owned_and_unshared() {
        let base = crate::test_space("registered");
        let local = base.join("Local");
        let folder = local.join("TinyEditor");
        let other = local.join("Unrelated");
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir(&other).unwrap();
        let roots = Roots {
            dirs: [(Area::Local, local)].into_iter().collect(),
        };
        let mut p = crate::inventory::fixture("Tiny Editor", "TestApp", "");
        p.dir = Some(folder.clone());
        let mut inv = Inventory::default();
        hive::isolated(&base.join("private.dat"), || {
            let exe = folder.join("remove.exe");
            let owned = after_removal(&p, &exe, &roots, &inv);
            assert_eq!(owned.matches.len(), 1);
            assert!(owned.matches[0].blocked.is_none());
            let outside = after_removal(&p, &base.join("elsewhere.exe"), &roots, &inv);
            assert!(outside.matches[0].blocked.is_some());
            let mut other_program = crate::inventory::fixture("Writer", "OtherApp", "");
            other_program.dir = Some(folder.join("addons"));
            inv.all.push(other_program);
            assert!(
                after_removal(&p, &exe, &roots, &inv).matches[0]
                    .blocked
                    .is_some()
            );
            p.dir = Some(other.clone());
            assert!(
                after_removal(&p, &other.join("remove.exe"), &roots, &inv).matches[0]
                    .blocked
                    .is_some()
            );
        });
        crate::clean_test_space(&base);
    }

    #[test]
    fn junctions_are_rejected_at_every_depth() {
        use std::{os::windows::process::CommandExt, process::Command};
        let dir = crate::test_space("junction");
        let root = dir.join("Editor");
        let link = root.join("redirect");
        let outside = dir.join("unrelated");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("keep.txt"), b"keep").unwrap();
        let ps = PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let created = Command::new(ps)
            .args(["-NoProfile", "-NonInteractive", "-Command",
             "$null = New-Item -ItemType Junction -Path $env:FIXTURE_LINK -Target $env:FIXTURE_TARGET -ErrorAction Stop"])
            .env("FIXTURE_LINK",&link).env("FIXTURE_TARGET", &outside)
            .creation_flags(0x0800_0000)
            .status().unwrap();
        assert!(created.success());
        assert!(inspect_file(&root, false).is_err());
        assert!(chain(&link.join("keep.txt")).is_err());
        fs::remove_dir(&link).unwrap();
        assert_eq!(fs::read(outside.join("keep.txt")).unwrap(), b"keep");
        crate::clean_test_space(&dir);
    }
    #[test]
    fn checks_other_programs_before_moving() {
        let roots = Roots {
            dirs: BTreeMap::new(),
        };
        let mut a = Address {
            area: Area::UserRegistry,
            vendor: None,
            leaf: "Demo".into(),
        };
        let mut data = Inventory::default();
        data.all
            .push(crate::inventory::fixture("Demo Studio", "ABC", ""));
        assert!(conflict(&a, &roots, &data).is_some());
        a.leaf = "Different".into();
        assert!(conflict(&a, &roots, &data).is_none());
        a.area = Area::ProgramFiles;
        assert!(conflict(&a, &roots, &data).is_some());
    }
}
