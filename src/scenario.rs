use crate::{
    hive, inventory,
    remnants::{self, Area, Product, Roots},
    uninstall, vault,
};
use std::fs;
use winreg::RegKey;
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\SeebergFixture";
struct ScopeGuard;
impl Drop for ScopeGuard {
    fn drop(&mut self) {
        inventory::TEST_FILE.with(|f| *f.borrow_mut() = None)
    }
}

#[test]
fn vendor_to_verified_remnants_and_undo() {
    let base = crate::test_space("scenario");
    let file = base.join("fixture.dat");
    let exe = base.join("Vendor Mock.exe");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let build = std::process::Command::new(rustc)
        .args(["--edition=2024", "tests/fixtures/vendor.rs", "-o"])
        .arg(&exe)
        .status()
        .unwrap();
    assert!(build.success());
    fs::write(base.join("payload.test"), "pretend installed payload").unwrap();
    let local = base.join("Local");
    let leftovers = local.join("Demo Studio").join("Editor");
    fs::create_dir_all(&leftovers).unwrap();
    fs::write(leftovers.join("notes.txt"), "bevara åäö").unwrap();
    let roots = Roots {
        dirs: [(Area::Local, local)].into_iter().collect(),
    };
    {
        let reg = RegKey::load_app_key(&file, true).unwrap();
        let k = reg.create_subkey(KEY).unwrap().0;
        k.set_value("DisplayName", &"Editor").unwrap();
        k.set_value("Publisher", &"Demo Studio").unwrap();
        k.set_value(
            "UninstallString",
            &format!("\"{}\" --simulate \"two words\"", exe.display()),
        )
        .unwrap();
        let data = reg
            .create_subkey(r"Software\Demo Studio\Editor\Profiles")
            .unwrap()
            .0;
        data.set_value("Test", &421u32).unwrap();
    }
    inventory::TEST_FILE.with(|f| *f.borrow_mut() = Some(file.clone()));
    let _guard = ScopeGuard;
    let list = inventory::load();
    assert_eq!(list.errors, 0);
    assert_eq!(list.all.len(), 1);
    let p = &list.all[0];
    let plan = uninstall::review(p).unwrap();
    let replacement = base.join("replacement.exe");
    fs::copy(&exe, &replacement).unwrap();
    fs::rename(&exe, base.join("old.exe")).unwrap();
    fs::rename(&replacement, &exe).unwrap();
    assert!(
        uninstall::execute(p, &plan).is_err(),
        "replaced executable must force a new review"
    );
    let plan = uninstall::review(p).unwrap();
    let mut wrong = plan.clone();
    wrong.args = "obsolete".into();
    assert!(uninstall::execute(p, &wrong).is_err());
    assert!(base.join("payload.test").exists());
    uninstall::execute(p, &plan).unwrap();
    assert!(!base.join("payload.test").exists());
    let after = inventory::load();
    assert_eq!(after.errors, 0);
    assert!(after.all.is_empty());
    assert!(uninstall::execute(p, &plan).is_err());
    let product = Product::from(p);
    hive::isolated_existing(&file, || {
        let report = remnants::scan(&product, &roots, &after);
        assert_eq!(report.matches.len(), 2, "{report:?}");
        let receipts: Vec<_> = report
            .matches
            .iter()
            .map(|m| vault::store(&roots, m, &after).unwrap())
            .collect();
        assert!(!leftovers.exists());
        assert_eq!(vault::list(&roots).unwrap().items.len(), 2);
        for r in &receipts {
            vault::finish(&roots, r, false).unwrap();
        }
        assert_eq!(
            fs::read_to_string(leftovers.join("notes.txt")).unwrap(),
            "bevara åäö"
        );
    });
    let hive = RegKey::load_app_key(&file, true).unwrap();
    let v: u32 = hive
        .open_subkey(r"Software\Demo Studio\Editor\Profiles")
        .unwrap()
        .get_value("Test")
        .unwrap();
    assert_eq!(v, 421);
    drop(hive);
    crate::clean_test_space(&base);
}
