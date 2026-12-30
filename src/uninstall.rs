//! Only launch a reviewed executable or a validated MSI product code. Never use a shell
//! command string, quiet-uninstall override, search path, remote executable or guessed GUID.
use crate::inventory::{self, Program};
use std::{
    ffi::OsStr,
    io,
    os::windows::{ffi::OsStrExt, fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    ptr::null_mut,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, GetDriveTypeW},
    System::{
        Com::*,
        SystemInformation::GetSystemDirectoryW,
        Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    },
    UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
};
pub type Outcome<T> = Result<T, String>;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub exe: PathBuf,
    pub args: String,
    pub msi: bool,
    pub file: Option<[u64; 5]>,
}
fn identity(path: &Path) -> io::Result<[u64; 5]> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let file = std::fs::File::open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let pair = |high: u32, low: u32| (u64::from(high) << 32) | u64::from(low);
    Ok([
        u64::from(info.dwVolumeSerialNumber),
        pair(info.nFileIndexHigh, info.nFileIndexLow),
        pair(info.nFileSizeHigh, info.nFileSizeLow),
        pair(
            info.ftCreationTime.dwHighDateTime,
            info.ftCreationTime.dwLowDateTime,
        ),
        pair(
            info.ftLastWriteTime.dwHighDateTime,
            info.ftLastWriteTime.dwLowDateTime,
        ),
    ])
}
impl Plan {
    pub fn display(&self) -> String {
        let text = format!("\"{}\" {}", self.exe.display(), self.args);
        text.trim_end().into()
    }
}
pub fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}
fn system_exe(file: &str) -> Outcome<PathBuf> {
    let mut buffer = [0u16; 32768];
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err("Hittade inte Windows systemmapp.".into());
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..len])).join(file))
}
pub fn local_path(path: &Path) -> bool {
    let Some(s) = path.to_str() else { return false };
    let b = s.as_bytes();
    if b.len() < 4
        || !b[0].is_ascii_alphabetic()
        || b[1..3] != *b":\\"
        || s[3..].contains([':', '/', '"', '\0'])
    {
        return false;
    }
    !s[3..].split('\\').any(|p| {
        p.is_empty()
            || p == "."
            || p == ".."
            || p.ends_with(['.', ' '])
            || p.chars().any(|c| c.is_control())
    })
}
pub fn fixed_drive(path: &Path) -> bool {
    if !local_path(path) {
        return false;
    }
    let Some(root) = path.ancestors().last() else {
        return false;
    };
    unsafe { GetDriveTypeW(wide(root.as_os_str()).as_ptr()) == 3 }
}
pub fn plain_file(path: &Path) -> bool {
    if !fixed_drive(path) {
        return false;
    }
    let mut current = PathBuf::new();
    for piece in path.components() {
        current.push(piece.as_os_str());
        if !current.is_absolute() {
            continue;
        }
        let Ok(m) = std::fs::symlink_metadata(&current) else {
            return false;
        };
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return false;
        }
    }
    path.is_file()
}
fn product_code(code: &str) -> bool {
    code.len() == 38
        && code.bytes().enumerate().all(|(i, b)| match i {
            0 => b == b'{',
            37 => b == b'}',
            9 | 14 | 19 | 24 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}
fn split(command: &str) -> Option<(&str, &str)> {
    let s = command.trim();
    if s.is_empty()
        || s.len() > 32766
        || s.chars().any(|c| {
            (c.is_control() && c != '\t')
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
    {
        return None;
    }
    if let Some(after) = s.strip_prefix('"') {
        let (file, args) = after.split_once('"')?;
        if !args.is_empty() && !args.starts_with([' ', '\t']) {
            return None;
        }
        return Some((file, args.trim_start()));
    }
    if s.to_ascii_lowercase().starts_with("msiexec ") {
        return Some(("msiexec", s[8..].trim_start()));
    }
    let low = s.to_ascii_lowercase();
    let end = low.match_indices(".exe").find_map(|(i, _)| {
        let end = i + 4;
        (end == s.len() || s[end..].starts_with([' ', '\t'])).then_some(end)
    })?;
    Some((&s[..end], s[end..].trim_start()))
}
pub fn plan(p: &Program) -> Outcome<Plan> {
    if !p.visible() {
        return Err("Skyddad programpost.".into());
    }
    let (path, args) = split(&p.command).unwrap_or_default();
    let exe = PathBuf::from(path);
    let name = exe
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if p.msi || matches!(name.as_str(), "msiexec" | "msiexec.exe") {
        if !product_code(&p.id.key) {
            return Err("Windows Installer har ingen verifierbar produktkod.".into());
        }
        return Ok(Plan {
            file: None,
            exe: system_exe("msiexec.exe")?,
            args: format!("/x {} /norestart", p.id.key),
            msi: true,
        });
    }
    if !name.ends_with(".exe")
        || !local_path(&exe)
        || name.contains('~')
        || matches!(
            name.as_str(),
            "cmd.exe"
                | "powershell.exe"
                | "powershell_ise.exe"
                | "pwsh.exe"
                | "wscript.exe"
                | "cscript.exe"
                | "wmic.exe"
                | "rundll32.exe"
                | "reg.exe"
                | "regsvr32.exe"
                | "mshta.exe"
                | "explorer.exe"
                | "msbuild.exe"
                | "control.exe"
                | "installutil.exe"
                | "wsl.exe"
                | "bash.exe"
                | "schtasks.exe"
                | "curl.exe"
                | "python.exe"
                | "pythonw.exe"
                | "java.exe"
                | "node.exe"
                | "dotnet.exe"
        )
    {
        return Err("Avinstallationen behöver hanteras i Windows.".into());
    }
    Ok(Plan {
        file: None,
        exe,
        args: args.into(),
        msi: false,
    })
}
pub fn review(p: &Program) -> Outcome<Plan> {
    if unsafe { IsUserAnAdmin() } != 0 {
        return Err("Starta Seeberg Uninstaller som vanlig användare.".into());
    }
    let mut action = plan(p)?;
    if !plain_file(&action.exe) {
        return Err("Hittade ingen lokal avinstallerare med en säker sökväg.".into());
    }
    if std::env::current_exe().ok().as_deref() == Some(&action.exe) {
        return Err("Appen kan inte avinstallera sig själv.".into());
    }
    action.file = Some(
        identity(&action.exe)
            .map_err(|e| format!("Kunde inte kontrollera avinstalleraren. {e}"))?,
    );
    Ok(action)
}

fn shell_open(action: &Plan) -> Outcome<u32> {
    // Windows may need its standard UAC dialog for a vendor EXE. The parent stays unelevated.
    let exe = wide(action.exe.as_os_str());
    let args = wide(OsStr::new(&action.args));
    let verb = wide(OsStr::new("open"));
    let dir = wide(action.exe.parent().ok_or("Ogiltig mapp.")?.as_os_str());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb.as_ptr(),
        lpFile: exe.as_ptr(),
        lpParameters: args.as_ptr(),
        lpDirectory: dir.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    unsafe {
        let init = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32);
        if init < 0 {
            return Err("Kunde inte initiera Windows-skalet.".into());
        }
        let started = ShellExecuteExW(&mut info) != 0;
        let error = io::Error::last_os_error();
        CoUninitialize();
        if !started {
            return Err(format!("Start avbruten. {error}"));
        }
        if info.hProcess.is_null() {
            return Err("Windows lämnade inget processhandtag. Kontrollera programlistan.".into());
        }
        let mut code = 0;
        let ok = WaitForSingleObject(info.hProcess, INFINITE) == WAIT_OBJECT_0
            && GetExitCodeProcess(info.hProcess, &mut code) != 0;
        CloseHandle(info.hProcess);
        if ok {
            Ok(code)
        } else {
            Err("Avinstallationen kunde inte följas till slutet.".into())
        }
    }
}
fn run(action: &Plan) -> Outcome<u32> {
    let mut cmd = Command::new(&action.exe);
    if !action.args.is_empty() {
        cmd.raw_arg(&action.args);
    }
    if let Some(parent) = action.exe.parent() {
        cmd.current_dir(parent);
    }
    match cmd.status() {
        Ok(s) => s.code().map(|n| n as u32).ok_or("Saknar slutkod.".into()),
        Err(e) if e.raw_os_error() == Some(740) => shell_open(action),
        Err(e) => Err(format!("Kunde inte starta avinstalleraren. {e}")),
    }
}
fn confirm_exit(
    code: u32,
    mut present: impl FnMut() -> Outcome<bool>,
    mut wait: impl FnMut(),
) -> Outcome<()> {
    match code {
        0 => {}
        1602 | 1223 => return Err("Avinstallationen avbröts. Inga rester har flyttats.".into()),
        1641 | 3010 => {
            return Err(
                "Windows behöver startas om. Sök efter rester när du har startat om.".into(),
            );
        }
        _ => {
            return Err(format!(
                "Avinstalleraren avslutades med kod {code}. Ingen rensning utfördes."
            ));
        }
    }
    for _ in 0..15 {
        if !present()? {
            return Ok(());
        }
        wait();
    }
    if present()? {
        Err(
            "Programmet är fortfarande registrerat. Uppdatera listan när avinstallationen är klar."
                .into(),
        )
    } else {
        Ok(())
    }
}
pub fn execute(program: &Program, reviewed: &Plan) -> Outcome<()> {
    let current = inventory::find(&program.id).map_err(|e| e.to_string())?;
    if current.as_ref() != Some(program) || &review(program)? != reviewed {
        return Err(
            "Programposten eller avinstalleraren har ändrats. Uppdatera och granska igen.".into(),
        );
    }
    let code = run(reviewed)?;
    confirm_exit(
        code,
        || {
            inventory::find(&program.id)
                .map(|p| p.is_some())
                .map_err(|e| e.to_string())
        },
        || std::thread::sleep(Duration::from_millis(500)),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::fixture;
    const GUID: &str = "{5F765BDD-80A6-4EF5-BEC6-109E1F7D841A}";
    #[test]
    fn msi_uses_only_validated_registry_code() {
        let mut p = fixture("Demo", GUID, "MsiExec.exe /I{ignored} /quiet");
        let a = plan(&p).unwrap();
        assert_eq!(a.args, format!("/x {GUID} /norestart"));
        assert!(a.msi);
        p.id.key = "bad".into();
        assert!(plan(&p).is_err());
    }
    #[test]
    fn respects_quoted_and_full_unquoted_executables() {
        for s in [
            r#""C:\My Tools\uninstall.exe" /remove "a b""#,
            r#"C:\My Tools\uninstall.exe /remove "a b""#,
        ] {
            let a = plan(&fixture("Demo", "id", s)).unwrap();
            assert_eq!(a.exe, PathBuf::from(r"C:\My Tools\uninstall.exe"));
            assert_eq!(a.args, r#"/remove "a b""#);
        }
    }
    #[test]
    fn rejects_ambiguous_network_and_indirect_targets() {
        for s in [
            r"relative.exe",
            r"\\somewhere\share\tool.exe",
            r"C:\a\..\tool.exe",
            r"C:\x\CMD.EXE /c echo test",
            r"C:\evil.cmd",
            r"C:\windows\system32\rundll32.exe foo",
            r#""C:\file.exe"more"#,
            r"C:\a.exe:file.exe",
            r"C:\test.exe\bad.cmd",
            "C:\\a.exe\nother",
        ] {
            assert!(plan(&fixture("Demo", "id", s)).is_err(), "{s}");
        }
    }
    #[test]
    fn never_offers_cleanup_on_cancel_restart_or_stale_registration() {
        for code in [1, 1602, 3010, 1641, 1223] {
            assert!(confirm_exit(code, || panic!(), || panic!()).is_err())
        }
        assert!(confirm_exit(0, || Ok(true), || {}).is_err());
        assert!(confirm_exit(0, || Err("åtkomst nekad".into()), || {}).is_err());
        let mut calls = 0;
        assert!(
            confirm_exit(
                0,
                || {
                    calls += 1;
                    Ok(calls < 3)
                },
                || {}
            )
            .is_ok()
        );
    }
    #[test]
    fn coverage_is_read_only() {
        let list = inventory::load();
        let visible = list.all.iter().filter(|p| p.visible()).collect::<Vec<_>>();
        let supported = visible.iter().filter(|p| review(p).is_ok()).count();
        println!(
            "{} reviewed out of {}, {} use Settings",
            supported,
            visible.len(),
            visible.len() - supported
        );
    }
}
