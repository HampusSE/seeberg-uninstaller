//! Optional inbox packages only. Always scope deployment to the signed-in user and
//! verify the exact package family (including publisher ID) and full name again.
use crate::uninstall::Outcome;
use windows::{
    Management::Deployment::PackageManager,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Optional {
    pub title: &'static str,
    pub family: &'static str,
    pub full: String,
    pub version: String,
}

pub const CATALOG: &[(&str, &str)] = &[
    ("Bing Nyheter", "Microsoft.BingNews_8wekyb3d8bbwe"),
    ("Bing Väder", "Microsoft.BingWeather_8wekyb3d8bbwe"),
    ("Clipchamp", "Clipchamp.Clipchamp_yxz26nhyzhsrt"),
    (
        "Feedbackhubben",
        "Microsoft.WindowsFeedbackHub_8wekyb3d8bbwe",
    ),
    ("Få hjälp", "Microsoft.GetHelp_8wekyb3d8bbwe"),
    ("Kartor", "Microsoft.WindowsMaps_8wekyb3d8bbwe"),
    ("Mediespelaren", "Microsoft.ZuneMusic_8wekyb3d8bbwe"),
    ("Film och TV", "Microsoft.ZuneVideo_8wekyb3d8bbwe"),
    (
        "Microsoft 365 Copilot",
        "Microsoft.MicrosoftOfficeHub_8wekyb3d8bbwe",
    ),
    ("Microsoft Copilot", "Microsoft.Copilot_8wekyb3d8bbwe"),
    (
        "Microsoft Solitaire Collection",
        "Microsoft.MicrosoftSolitaireCollection_8wekyb3d8bbwe",
    ),
    ("Microsoft To Do", "Microsoft.Todos_8wekyb3d8bbwe"),
    (
        "Mixed Reality-portalen",
        "Microsoft.MixedReality.Portal_8wekyb3d8bbwe",
    ),
    ("Mobilanslutning", "Microsoft.YourPhone_8wekyb3d8bbwe"),
    (
        "Outlook för Windows",
        "Microsoft.OutlookForWindows_8wekyb3d8bbwe",
    ),
    ("Paint 3D", "Microsoft.MSPaint_8wekyb3d8bbwe"),
    (
        "Power Automate",
        "Microsoft.PowerAutomateDesktop_8wekyb3d8bbwe",
    ),
    ("Skype", "Microsoft.SkypeApp_kzf8qxf38zg5c"),
    (
        "Spelfältet Xbox Game Bar",
        "Microsoft.XboxGamingOverlay_8wekyb3d8bbwe",
    ),
    ("Tips", "Microsoft.Getstarted_8wekyb3d8bbwe"),
    ("Xbox", "Microsoft.GamingApp_8wekyb3d8bbwe"),
];
struct Runtime;
impl Runtime {
    fn start() -> Outcome<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
        Ok(Self)
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

fn lookup(family: &str) -> Option<(&'static str, &'static str)> {
    CATALOG
        .iter()
        .copied()
        .find(|(_, id)| id.eq_ignore_ascii_case(family))
}
fn installed(manager: &PackageManager) -> windows::core::Result<Vec<Optional>> {
    let mut list = vec![];
    for p in manager.FindPackagesByUserSecurityId(&HSTRING::new())? {
        let id = p.Id()?;
        let Some((title, family)) = lookup(&id.FamilyName()?.to_string()) else {
            continue;
        };
        if p.IsFramework()?
            || p.IsResourcePackage()?
            || p.IsBundle()?
            || p.IsOptional().unwrap_or(true)
        {
            continue;
        }
        let full = id.FullName()?.to_string();
        let v = id.Version()?;
        let version = format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision);
        list.push(Optional {
            title,
            family,
            full,
            version,
        })
    }
    list.sort_by(|a, b| a.title.cmp(b.title).then(a.full.cmp(&b.full)));
    list.dedup_by(|a, b| a.full == b.full);
    Ok(list)
}
pub fn list() -> Outcome<Vec<Optional>> {
    let _runtime = Runtime::start()?;
    let manager = PackageManager::new().map_err(|e| e.to_string())?;
    installed(&manager).map_err(|e| format!("Windows kunde inte läsa appaketen. {e}"))
}
pub fn remove(app: &Optional) -> Outcome<()> {
    let _runtime = Runtime::start()?;
    let manager = PackageManager::new().map_err(|e| e.to_string())?;
    let current = installed(&manager).map_err(|e| e.to_string())?;
    if !current.contains(app) {
        return Err("Appen har ändrats. Uppdatera listan.".into());
    }
    let op = manager
        .RemovePackageAsync(&HSTRING::from(&app.full))
        .map_err(|e| e.to_string())?;
    let deployment = op
        .join()
        .map_err(|e| format!("Windows avbröt borttagningen. {e}"))?;
    let status = deployment.ExtendedErrorCode().map_err(|e| e.to_string())?;
    if status.is_err() {
        return Err(format!(
            "Windows kunde inte ta bort appen. {}",
            deployment.ErrorText().unwrap_or_default()
        ));
    }
    if installed(&manager)
        .map_err(|e| e.to_string())?
        .iter()
        .any(|a| a.family == app.family)
    {
        return Err("Appen är fortfarande registrerad. Uppdatera listan.".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowlist_bound_to_publisher_and_unique() {
        let mut ids = std::collections::BTreeSet::new();
        for (_, fam) in CATALOG {
            assert!(ids.insert(fam.to_ascii_lowercase()));
        }
        for name in [
            "Microsoft.WindowsStore_8wekyb3d8bbwe",
            "Microsoft.Windows.ShellExperienceHost_cw5n1h2txyewy",
            "Microsoft.GetHelp_evil",
            "Microsoft.DesktopAppInstaller_8wekyb3d8bbwe",
            "Microsoft.SecHealthUI_8wekyb3d8bbwe",
        ] {
            assert!(lookup(name).is_none());
        }
    }
    #[test]
    fn only_read_installed() {
        let apps = list().unwrap();
        println!(
            "{} optional families installed ({} allowed)",
            apps.len(),
            CATALOG.len()
        );
        assert!(apps.iter().all(|p| lookup(p.family).is_some()));
    }
}
