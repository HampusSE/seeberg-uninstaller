//! Registry quarantine keeps the original value types and ACLs. We rename exactly one
//! HKCU product subkey in place. Machine keys can be inspected but never modified.
use crate::remnants::{Address, Area, Stamp};
use std::{
    io,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::*, System::Registry::*};

const DELETE_KEY: u32 = 0x10000;
const MAX_DEPTH: usize = 32;
const MAX_KEYS: u64 = 5000;
const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_VALUE: u32 = 2 * 1024 * 1024;
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn check(e: u32) -> io::Result<()> {
    if e == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(e as i32))
    }
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
impl Key {
    fn open(root: HKEY, part: &str, rights: u32) -> io::Result<Self> {
        let mut key = null_mut();
        unsafe {
            check(RegOpenKeyExW(
                root,
                w(part).as_ptr(),
                REG_OPTION_OPEN_LINK,
                rights,
                &mut key,
            ))?;
            let k = Self(key);
            let mut ty = 0;
            let e = RegQueryValueExW(
                k.0,
                w("SymbolicLinkValue").as_ptr(),
                null(),
                &mut ty,
                null_mut(),
                null_mut(),
            );
            if e != ERROR_FILE_NOT_FOUND {
                check(e)?;
                if ty == REG_LINK {
                    return Err(io::Error::other("Registret innehåller en länk."));
                }
            }
            Ok(k)
        }
    }
    fn walk(&self, depth: usize, stamp: &mut Stamp) -> io::Result<()> {
        if stamp.entries >= MAX_KEYS || depth > MAX_DEPTH {
            return Err(io::Error::other("För stor registergren."));
        }
        let (mut count, mut values, mut max_name, mut max_data) = (0u32, 0u32, 0u32, 0u32);
        unsafe {
            check(RegQueryInfoKeyW(
                self.0,
                null_mut(),
                null_mut(),
                null(),
                &mut count,
                null_mut(),
                null_mut(),
                &mut values,
                &mut max_name,
                &mut max_data,
                null_mut(),
                null_mut(),
            ))?;
        }
        stamp.entries += 1;
        if max_name > 16383 || max_data > MAX_VALUE || values > 50_000 {
            return Err(io::Error::other("För stora registervärden för granskning."));
        }
        stamp.feed(&values.to_le_bytes());
        stamp.feed(&count.to_le_bytes());
        // RegRenameKey may change LastWriteTime even without any value changes.
        // Compare bounded names, types and bytes instead. The receipt contains only
        // the summary, never the underlying strings or value data.
        if values != 0 {
            let mut name = vec![0u16; max_name as usize + 1];
            let mut data = vec![0u8; max_data.max(1) as usize];
            for i in 0..values {
                let (mut len, mut ty, mut bytes) = (name.len() as u32, 0u32, data.len() as u32);
                unsafe {
                    check(RegEnumValueW(
                        self.0,
                        i,
                        name.as_mut_ptr(),
                        &mut len,
                        null(),
                        &mut ty,
                        data.as_mut_ptr(),
                        &mut bytes,
                    ))?;
                }
                stamp.bytes += u64::from(bytes) + u64::from(len) * 2 + 12;
                if stamp.bytes > MAX_BYTES {
                    return Err(io::Error::other(
                        "Registergrenen är för stor för granskning.",
                    ));
                }
                stamp.feed(&len.to_le_bytes());
                for unit in &name[..len as usize] {
                    stamp.feed(&unit.to_le_bytes());
                }
                stamp.feed(&ty.to_le_bytes());
                stamp.feed(&bytes.to_le_bytes());
                stamp.feed(&data[..bytes as usize]);
            }
        }
        for i in 0..count {
            let mut name = [0u16; 257];
            let mut len = name.len() as u32;
            unsafe {
                check(RegEnumKeyExW(
                    self.0,
                    i,
                    name.as_mut_ptr(),
                    &mut len,
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                ))?;
            }
            let n = String::from_utf16(&name[..len as usize]).map_err(io::Error::other)?;
            if n.contains(['\\', '\0']) {
                return Err(io::Error::other("Ogiltigt nyckelnamn."));
            }
            stamp.feed(&len.to_le_bytes());
            stamp.feed(n.as_bytes());
            Key::open(self.0, &n, KEY_READ)?.walk(depth + 1, stamp)?;
        }
        Ok(())
    }
}
#[cfg(test)]
thread_local! {static TEST_ROOT:std::cell::Cell<HKEY>=const {std::cell::Cell::new(null_mut())};}
fn parent(address: &Address, write: bool) -> io::Result<Key> {
    address.validate().map_err(io::Error::other)?;
    if write && address.area != Area::UserRegistry {
        return Err(io::Error::other("Skyddad plats."));
    }
    let (root, view) = match address.area {
        Area::UserRegistry => (HKEY_CURRENT_USER, 0),
        Area::MachineRegistry => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        Area::MachineRegistry32 => (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
        _ => return Err(io::Error::other("Ogiltig registerplats.")),
    };
    #[cfg(test)]
    let root = if !TEST_ROOT.get().is_null() {
        if address.area != Area::UserRegistry {
            return Err(io::ErrorKind::NotFound.into());
        }
        TEST_ROOT.get()
    } else {
        assert!(!write, "Tests must never write to the real registry.");
        root
    };
    let rights = if write {
        KEY_READ | KEY_WRITE
    } else {
        KEY_READ
    };
    let software = Key::open(
        root,
        "Software",
        if address.vendor.is_some() {
            KEY_READ | view
        } else {
            rights | view
        },
    )?;
    if let Some(v) = &address.vendor {
        Key::open(software.0, v, rights | view)
    } else {
        Ok(software)
    }
}
fn stored(id: &str) -> io::Result<String> {
    if id.len() != 32 || !id.bytes().all(|n| n.is_ascii_hexdigit()) {
        return Err(io::Error::other("Ogiltigt karantän-ID."));
    }
    Ok(format!("SeebergVault-{id}"))
}
pub fn inspect(a: &Address, saved: Option<&str>) -> io::Result<Stamp> {
    let p = parent(a, false)?;
    let name = if let Some(id) = saved {
        stored(id)?
    } else {
        a.leaf.clone()
    };
    let key = Key::open(p.0, &name, KEY_READ)?;
    let mut stamp = Stamp::default();
    key.walk(0, &mut stamp)?;
    Ok(stamp)
}
pub fn rename(a: &Address, id: &str, restore: bool) -> io::Result<()> {
    let p = parent(a, true)?;
    let saved = stored(id)?;
    let (from, to) = if restore {
        (&saved, &a.leaf)
    } else {
        (&a.leaf, &saved)
    };
    let key = Key::open(p.0, from, KEY_READ | KEY_WRITE | DELETE_KEY)?;
    key.walk(0, &mut Stamp::default())?;
    // The target key must not exist. RegRenameKey fails atomically on a collision.
    unsafe { check(RegRenameKey(key.0, null(), w(to).as_ptr())) }
}
pub fn purge(a: &Address, id: &str, expected: &Stamp) -> io::Result<()> {
    let p = parent(a, true)?;
    let saved = stored(id)?;
    let key = Key::open(p.0, &saved, KEY_READ | KEY_WRITE | DELETE_KEY)?;
    let mut actual = Stamp::default();
    key.walk(0, &mut actual)?;
    if &actual != expected {
        return Err(io::Error::other(
            "Registerposten har ändrats i karantänen. Inget raderades.",
        ));
    }
    // Only the generated, staged name may be permanently removed.
    unsafe {
        check(RegDeleteTreeW(key.0, null()))?;
        check(RegDeleteKeyW(p.0, w(&saved).as_ptr()))
    }
}

#[cfg(test)]
pub fn isolated(file: &std::path::Path, exercise: impl FnOnce()) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_ROOT.set(null_mut());
        }
    }
    let mut handle = null_mut();
    let path = crate::uninstall::wide(file.as_os_str());
    assert!(!file.exists());
    unsafe {
        check(RegLoadAppKeyW(
            path.as_ptr(),
            &mut handle,
            KEY_ALL_ACCESS,
            REG_PROCESS_APPKEY,
            0,
        ))
        .unwrap();
    }
    let hive = Key(handle);
    TEST_ROOT.set(hive.0);
    let _reset = Reset;
    let mut sub = null_mut();
    unsafe {
        check(RegCreateKeyExW(
            hive.0,
            w(r"Software\Demo Studio\Editor\Profiles").as_ptr(),
            0,
            null(),
            0,
            KEY_ALL_ACCESS,
            null(),
            &mut sub,
            null_mut(),
        ))
        .unwrap();
        let data = 421u32.to_le_bytes();
        check(RegSetValueExW(
            sub,
            w("Test").as_ptr(),
            0,
            REG_DWORD,
            data.as_ptr(),
            4,
        ))
        .unwrap();
        RegCloseKey(sub);
    }
    exercise();
}
#[cfg(test)]
pub fn isolated_existing(file: &std::path::Path, exercise: impl FnOnce()) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_ROOT.set(null_mut());
        }
    }
    let private = winreg::RegKey::load_app_key(file, true).unwrap();
    TEST_ROOT.set(private.raw_handle());
    let _reset = Reset;
    exercise();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_in_private_file() {
        let folder = crate::test_space("hive");
        isolated(&folder.join("private.dat"), || {
            let a = Address {
                area: Area::UserRegistry,
                vendor: Some("Demo Studio".into()),
                leaf: "Editor".into(),
            };
            let id = "00000000000000000000000000000011";
            let before = inspect(&a, None).unwrap();
            assert_eq!(before.entries, 2);
            rename(&a, id, false).unwrap();
            assert!(inspect(&a, None).is_err());
            assert_eq!(inspect(&a, Some(id)).unwrap(), before);
            rename(&a, id, true).unwrap();
            assert!(inspect(&a, Some(id)).is_err());
            let k = Key::open(parent(&a, false).unwrap().0, "Editor", KEY_READ).unwrap();
            let child = Key::open(k.0, "Profiles", KEY_READ).unwrap();
            let mut data = [0u8; 4];
            let mut n = 4;
            unsafe {
                check(RegQueryValueExW(
                    child.0,
                    w("Test").as_ptr(),
                    null(),
                    null_mut(),
                    data.as_mut_ptr(),
                    &mut n,
                ))
                .unwrap();
            }
            assert_eq!(u32::from_le_bytes(data), 421);
            drop(child);
            drop(k);
            rename(&a, id, false).unwrap();
            let saved = inspect(&a, Some(id)).unwrap();
            let root =
                Key::open(parent(&a, false).unwrap().0, &stored(id).unwrap(), KEY_READ).unwrap();
            let sub = Key::open(root.0, "Profiles", KEY_READ | KEY_WRITE).unwrap();
            let edit = |value: u32| unsafe {
                check(RegSetValueExW(
                    sub.0,
                    w("Test").as_ptr(),
                    0,
                    REG_DWORD,
                    value.to_le_bytes().as_ptr(),
                    4,
                ))
                .unwrap();
            };
            edit(422);
            assert!(purge(&a, id, &saved).is_err());
            edit(421);
            drop(sub);
            drop(root);
            assert_eq!(inspect(&a, Some(id)).unwrap(), saved);
            purge(&a, id, &before).unwrap();
            assert!(inspect(&a, Some(id)).is_err());
            assert!(purge(&a, "Editor", &before).is_err());
        });
        crate::clean_test_space(&folder);
    }
}
