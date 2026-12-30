fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    winresource::WindowsResource::new()
        .set_icon("assets/app.ico")
        .set_manifest_file("assets/app.manifest")
        .set("ProductName", "Seeberg Uninstaller")
        .set("FileDescription", "Seeberg Uninstaller")
        .set("CompanyName", "Hampus Seeberg")
        .set("OriginalFilename", "Seeberg Uninstaller.exe")
        .compile()
        .expect("Windows SDK resource compiler");
}
