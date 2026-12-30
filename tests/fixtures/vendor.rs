//! Only for the local integration test. The vendor simulation can edit exactly one
//! private test hive in the project workspace. It never loads an HKCU or HKLM root.
#![windows_subsystem = "windows"]
use std::{ffi::c_void,os::windows::ffi::OsStrExt,ptr::null_mut};
type Key=*mut c_void;
#[link(name="advapi32")]
unsafe extern "system"{
    fn RegLoadAppKeyW(path:*const u16,key:*mut Key,access:u32,options:u32,reserved:u32)->u32;
    fn RegDeleteKeyW(root:Key,subkey:*const u16)->u32;
    fn RegCloseKey(key:Key)->u32;
}
fn main(){
    let argv:Vec<_>=std::env::args().skip(1).collect();
    if argv!=["--simulate","two words"] {std::process::exit(42)}
    let exe=std::env::current_exe().unwrap();
    let dir=exe.parent().unwrap();
    if !dir.file_name().unwrap().to_string_lossy().starts_with("seeberg-scenario-"){std::process::exit(43)}
    let path=dir.join("fixture.dat");
    if !path.is_file(){std::process::exit(44)}
    let text:Vec<u16>=path.as_os_str().encode_wide().chain([0]).collect();
    let target:Vec<u16>=r"Software\Microsoft\Windows\CurrentVersion\Uninstall\SeebergFixture".encode_utf16().chain([0]).collect();
    let mut hive=null_mut();
    unsafe{
        if RegLoadAppKeyW(text.as_ptr(),&mut hive,0xf003f,1,0)!=0{std::process::exit(45)}
        let status=RegDeleteKeyW(hive,target.as_ptr());
        RegCloseKey(hive);
        if status!=0 {std::process::exit(46)}
    }
    std::fs::remove_file(dir.join("payload.test")).unwrap();
}
