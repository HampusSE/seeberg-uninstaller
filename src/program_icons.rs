use crate::{draw::*, inventory::Program, uninstall};
use std::{cell::RefCell, collections::BTreeMap, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::UI::{
    Shell::SHDefExtractIconW,
    WindowsAndMessaging::{DestroyIcon, HICON},
};

struct Resource(HICON);
impl Drop for Resource {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.0);
        }
    }
}
#[derive(Default)]
pub struct Cache(RefCell<BTreeMap<usize, Option<Resource>>>);
fn local_resource(program: &Program) -> Option<Resource> {
    let s = program.icon.trim();
    let (path, index) = s
        .rsplit_once(',')
        .and_then(|(file, n)| Some((file, n.trim().parse::<i32>().ok()?)))
        .unwrap_or((s, 0));
    let mut path = PathBuf::from(path.trim().trim_matches('"'));
    if path.as_os_str().is_empty() {
        let action = uninstall::plan(program).ok()?;
        if action.msi {
            return None;
        }
        path = action.exe;
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "exe" | "dll" | "ico") || !uninstall::plain_file(&path) {
        return None;
    }
    let mut handle = null_mut();
    let wide = uninstall::wide(path.as_os_str());
    let ok = unsafe { SHDefExtractIconW(wide.as_ptr(), index, 0, &mut handle, null_mut(), 48) };
    if ok != 0 || handle.is_null() {
        return None;
    }
    Some(Resource(handle))
}
impl Cache {
    pub fn draw(&self, f: &Frame, idx: usize, p: &Program, a: Rect) {
        let mut map = self.0.borrow_mut();
        if map.len() > 192 {
            map.clear()
        }
        if let Some(res) = map.entry(idx).or_insert_with(|| local_resource(p)) {
            f.resource_icon(res.0, a);
            return;
        }
        let ch = p.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?');
        let t = f.p;
        let color = [t.brand, t.mint, t.amber, t.violet][ch as usize % 4];
        f.round(a, 5, mix(t.card, color, 14), Some(mix(t.card, color, 27)));
        f.center(
            a,
            &ch.to_uppercase().collect::<String>(),
            bold((a.h * 6 / 10).clamp(13, 25)),
            color,
        );
    }
}
