#![windows_subsystem = "windows"]
mod app;
mod draw;
mod icons;
mod inventory;
mod jobs;
mod program_icons;
mod ui;
mod views;
fn main() {
    ui::run(app::Installer::new());
}
mod hive;
mod packages;
mod remnants;
#[cfg(test)]
mod scenario;
mod tweaks;
mod uninstall;
#[cfg(test)]
fn test_space(name: &str) -> std::path::PathBuf {
    let root = std::env::var_os("SEEBERG_TEST_SPACE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("target")
                .join("fixtures")
        });
    std::fs::create_dir_all(&root).unwrap();
    let folder = root.join(format!(
        "seeberg-{}-{}-{}",
        name,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&folder).unwrap();
    folder
}
#[cfg(test)]
fn clean_test_space(path: &std::path::Path) {
    let root = std::env::var_os("SEEBERG_TEST_SPACE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("target")
                .join("fixtures")
        });
    assert_eq!(
        path.canonicalize().unwrap().parent().unwrap(),
        root.canonicalize().unwrap()
    );
    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("seeberg-")
    );
    std::fs::remove_dir_all(path).unwrap();
}

mod vault;
#[cfg(test)]
fn app_for_test() -> impl ui::App {
    app::Installer::new()
}
