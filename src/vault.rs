//! Each move has its own durable receipt. Originals are never overwritten, even if a
//! program recreates its data while a confirmation view is open.
use crate::{
    hive,
    inventory::Inventory,
    remnants::{self, Address, Area, Candidate, Roots, Stamp},
    uninstall::{Outcome, wide},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};
use windows_sys::{
    Win32::{
        Storage::FileSystem::MoveFileExW,
        System::{Com::CoCreateGuid, SystemInformation::GetLocalTime},
    },
    core::GUID,
};
const MANIFEST: &str = "item.json";
const PAYLOAD: &str = "saved";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub id: String,
    pub when: String,
    pub address: Address,
    pub stamp: Stamp,
}
fn unique() -> Outcome<String> {
    let mut guid = GUID::from_u128(0);
    if unsafe { CoCreateGuid(&mut guid) } < 0 {
        return Err("Kunde inte skapa ett karantän-ID.".into());
    }
    Ok(format!(
        "{:08x}{:04x}{:04x}{:016x}",
        guid.data1,
        guid.data2,
        guid.data3,
        u64::from_be_bytes(guid.data4)
    ))
}
fn now() -> String {
    let mut time = Default::default();
    unsafe {
        GetLocalTime(&mut time);
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
    )
}
fn eligible(a: &Address) -> Outcome<()> {
    a.validate()?;
    if !a.area.user() {
        return Err("Systemplatser är skrivskyddade.".into());
    }
    #[cfg(not(test))]
    if unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() } != 0 {
        return Err("Öppna appen utan administratörsrättigheter.".into());
    }
    Ok(())
}
fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit())
}
fn checked_dir(p: &Path) -> Outcome<()> {
    remnants::chain(p).map_err(|e| e.to_string())?;
    if !p.is_dir() {
        return Err("Karantänmappen är inte tillgänglig.".into());
    }
    Ok(())
}
fn make_dir(path: &Path) -> Outcome<()> {
    match fs::create_dir(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.to_string()),
    }
    checked_dir(path)
}
fn move_exact(from: &Path, to: &Path) -> io::Result<()> {
    // Zero flags intentionally disallow replacement and cross-volume copy/delete.
    let src = wide(from.as_os_str());
    let dest = wide(to.as_os_str());
    if unsafe { MoveFileExW(src.as_ptr(), dest.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn discard_receipt(folder: &Path) -> Outcome<()> {
    fs::remove_file(folder.join(MANIFEST)).map_err(|e| e.to_string())?;
    fs::remove_dir(folder).map_err(|e| e.to_string())
}
pub fn store(roots: &Roots, item: &Candidate, inventory: &Inventory) -> Outcome<Receipt> {
    let address = &item.address;
    eligible(address)?;
    if let Some(reason) = &item.blocked {
        return Err(reason.clone());
    }
    if let Some(reason) = remnants::conflict(address, roots, inventory) {
        return Err(reason);
    }
    let stamp = remnants::inspect(roots, address).map_err(|e| e.to_string())?;
    if stamp != item.stamp {
        return Err("Innehållet har ändrats sedan granskningen. Sök igen.".into());
    }
    let vault = roots.vault()?;
    let parent = vault.parent().ok_or("Ogiltig lagringsplats.")?;
    checked_dir(parent.parent().ok_or("Ogiltig lagringsplats.")?)?;
    make_dir(parent)?;
    make_dir(&vault)?;
    let receipt = Receipt {
        id: unique()?,
        when: now(),
        address: address.clone(),
        stamp,
    };
    let slot = vault.join(&receipt.id);
    fs::create_dir(&slot).map_err(|e| e.to_string())?;
    checked_dir(&slot)?;
    let save = || -> Outcome<()> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(slot.join(MANIFEST))
            .map_err(|e| e.to_string())?;
        let text = serde_json::to_vec(&receipt).map_err(|e| e.to_string())?;
        f.write_all(&text)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        drop(f);
        if address.area.registry() {
            hive::rename(address, &receipt.id, false).map_err(|e| e.to_string())?;
        } else {
            let original = address.path(roots)?;
            remnants::chain(&original).map_err(|e| e.to_string())?;
            move_exact(&original, &slot.join(PAYLOAD)).map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    if let Err(e) = save() {
        let _ = discard_receipt(&slot);
        return Err(e);
    }
    Ok(receipt)
}
fn read(roots: &Roots, id: &str) -> Outcome<Receipt> {
    if !valid_id(id) {
        return Err("Ogiltigt ID.".into());
    }
    let slot = roots.vault()?.join(id);
    checked_dir(&slot)?;
    let file = slot.join(MANIFEST);
    remnants::chain(&file).map_err(|e| e.to_string())?;
    let f = fs::File::open(&file).map_err(|e| e.to_string())?;
    let receipt: Receipt = serde_json::from_reader(f.take(16384)).map_err(|e| e.to_string())?;
    if receipt.id != id {
        return Err("Karantänposten stämmer inte.".into());
    }
    eligible(&receipt.address)?;
    if receipt.address.area.registry() {
        hive::inspect(&receipt.address, Some(id)).map_err(|e| e.to_string())?;
    } else {
        remnants::chain(&slot.join(PAYLOAD)).map_err(|e| e.to_string())?;
    }
    Ok(receipt)
}
#[derive(Default)]
pub struct Contents {
    pub items: Vec<Receipt>,
    pub unreadable: usize,
}
pub fn list(roots: &Roots) -> Outcome<Contents> {
    let vault = roots.vault()?;
    let mut report = Contents::default();
    if !vault.try_exists().map_err(|e| e.to_string())? {
        return Ok(report);
    }
    checked_dir(&vault)?;
    for item in fs::read_dir(&vault).map_err(|e| e.to_string())? {
        let entry = item.map_err(|e| e.to_string())?;
        let id = entry.file_name().to_string_lossy().to_string();
        if !valid_id(&id) {
            continue;
        }
        match read(roots, &id) {
            Ok(m) => report.items.push(m),
            Err(_) => report.unreadable += 1,
        }
    }
    report
        .items
        .sort_by(|a, b| b.when.cmp(&a.when).then(a.id.cmp(&b.id)));
    Ok(report)
}
pub fn finish(roots: &Roots, receipt: &Receipt, purge: bool) -> Outcome<()> {
    let id = &receipt.id;
    if &read(roots, id)? != receipt {
        return Err("Posten har ändrats. Uppdatera listan.".into());
    }
    let a = &receipt.address;
    let slot = roots.vault()?.join(id);
    if a.area.registry() {
        if purge {
            hive::purge(a, id, &receipt.stamp)
        } else {
            hive::rename(a, id, true)
        }
        .map_err(|e| e.to_string())?;
    } else {
        let saved = slot.join(PAYLOAD);
        let shortcut = a.area == Area::Menu && a.leaf.ends_with(".lnk");
        let stamp = remnants::inspect_file(&saved, shortcut).map_err(|e| e.to_string())?;
        if purge {
            if stamp != receipt.stamp {
                return Err("Innehållet i karantänen har ändrats. Inget raderades.".into());
            }
            if shortcut {
                fs::remove_file(&saved)
            } else {
                fs::remove_dir_all(&saved)
            }
            .map_err(|e| e.to_string())?;
        } else {
            let parent = a.parent(roots)?;
            checked_dir(&parent)?;
            let target = a.path(roots)?;
            if target.try_exists().map_err(|e| e.to_string())? {
                return Err(
                    "En ny fil eller mapp finns på ursprungsplatsen. Inget skrevs över.".into(),
                );
            }
            move_exact(&saved, &target).map_err(|e| e.to_string())?;
        }
    }
    discard_receipt(&slot)
        .map_err(|e| format!("Åtgärden är klar men kvittot kunde inte tas bort. {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remnants::{Product, scan};
    fn setup(test: &str) -> (std::path::PathBuf, Roots) {
        let dir = crate::test_space(test);
        let local = dir.join("Local");
        fs::create_dir(&local).unwrap();
        let roots = Roots {
            dirs: [(Area::Local, local)].into_iter().collect(),
        };
        (dir, roots)
    }
    fn sample(roots: &Roots) -> Candidate {
        let a = Address {
            area: Area::Local,
            vendor: None,
            leaf: "Editor".into(),
        };
        let p = a.path(roots).unwrap();
        fs::create_dir(&p).unwrap();
        fs::write(p.join("data.txt"), "test").unwrap();
        Candidate {
            stamp: remnants::inspect(roots, &a).unwrap(),
            address: a,
            display: String::new(),
            blocked: None,
        }
    }
    #[test]
    fn file_quarantine_is_reversible_and_never_overwrites() {
        let (dir, roots) = setup("restore");
        let item = sample(&roots);
        let original = item.address.path(&roots).unwrap();
        let receipt = store(&roots, &item, &Inventory::default()).unwrap();
        assert!(!original.exists());
        assert_eq!(list(&roots).unwrap().items, std::slice::from_ref(&receipt));
        fs::create_dir(&original).unwrap();
        assert!(finish(&roots, &receipt, false).is_err());
        assert!(original.is_dir());
        fs::remove_dir(&original).unwrap();
        finish(&roots, &receipt, false).unwrap();
        assert_eq!(fs::read(original.join("data.txt")).unwrap(), b"test");
        assert!(finish(&roots, &receipt, true).is_err());
        assert!(list(&roots).unwrap().items.is_empty());
        crate::clean_test_space(&dir);
    }
    #[test]
    fn explicit_purge_only_touches_staged_payload() {
        let (dir, roots) = setup("purge");
        let c = sample(&roots);
        let r = store(&roots, &c, &Inventory::default()).unwrap();
        let other = dir.join("keep.txt");
        fs::write(&other, "preserve").unwrap();
        finish(&roots, &r, true).unwrap();
        assert!(other.is_file());
        assert!(list(&roots).unwrap().items.is_empty());
        crate::clean_test_space(&dir);
    }
    #[test]
    fn refuses_changed_payload_but_allows_restore() {
        let (dir, roots) = setup("changed");
        let c = sample(&roots);
        let r = store(&roots, &c, &Inventory::default()).unwrap();
        let saved = roots.vault().unwrap().join(&r.id).join(PAYLOAD);
        fs::write(saved.join("new.txt"), b"new").unwrap();
        assert!(finish(&roots, &r, true).is_err());
        assert_eq!(fs::read(saved.join("new.txt")).unwrap(), b"new");
        finish(&roots, &r, false).unwrap();
        assert_eq!(
            fs::read(c.address.path(&roots).unwrap().join("new.txt")).unwrap(),
            b"new"
        );
        crate::clean_test_space(&dir);
    }
    #[test]
    fn stale_and_untrusted_inputs_refused() {
        let (dir, roots) = setup("stale");
        let mut item = sample(&roots);
        fs::write(item.address.path(&roots).unwrap().join("later"), b"x").unwrap();
        assert!(store(&roots, &item, &Inventory::default()).is_err());
        item.address.leaf = r"..\other".into();
        assert!(store(&roots, &item, &Inventory::default()).is_err());
        assert!(read(&roots, "../../other").is_err());
        assert!(list(&roots).unwrap().items.is_empty());
        crate::clean_test_space(&dir);
    }
    #[test]
    fn full_scan_and_restore_of_private_hive_and_files() {
        let (dir, roots) = setup("private");
        let _c = sample(&roots);
        let item = Product {
            name: "Editor".into(),
            publisher: "Demo Studio".into(),
        };
        let inventory = Inventory::default();
        hive::isolated(&dir.join("isolated.dat"), || {
            let report = scan(&item, &roots, &inventory);
            assert_eq!(report.matches.len(), 2, "{report:?}");
            let saved: Vec<_> = report
                .matches
                .iter()
                .map(|m| store(&roots, m, &inventory).unwrap())
                .collect();
            assert!(scan(&item, &roots, &inventory).matches.is_empty());
            assert_eq!(list(&roots).unwrap().items.len(), 2);
            for r in &saved {
                finish(&roots, r, false).unwrap();
            }
            assert_eq!(scan(&item, &roots, &inventory).matches.len(), 2);
        });
        crate::clean_test_space(&dir);
    }
}
