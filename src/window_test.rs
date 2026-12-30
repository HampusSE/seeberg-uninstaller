//! This test exercises the actual window procedure on a private hidden window. It does
//! not send input to other applications or require a foreground desktop.
use super::*;
use windows_sys::Win32::System::Threading::{GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources};
fn pump() {
    unsafe {
        let mut m = MSG::default();
        for _ in 0..50 {
            if PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) == 0 {
                break;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
fn draw(hwnd: HWND, target: &Frame) {
    unsafe {
        SendMessageW(hwnd, WM_PRINTCLIENT, target.device() as usize, 4);
    }
    pump();
}
fn find(id: usize) -> Option<Rect> {
    with_host(|h| h.hits.iter().find(|k| k.id == id).map(|k| k.rect))
}
fn click(hwnd: HWND, id: usize) {
    let a = find(id).unwrap_or_else(|| panic!("Missing target {id}"));
    let point = scale(a.x + a.w / 2) as isize | ((scale(a.y + a.h / 2) as isize) << 16);
    unsafe {
        SendMessageW(hwnd, WM_LBUTTONDOWN, 1, point);
        SendMessageW(hwnd, WM_LBUTTONUP, 0, point);
    }
    pump();
}
fn check(hwnd: HWND) {
    let is_installer = with_host(|h| h.app.product() == "Uninstaller");
    unsafe {
        assert_eq!(IsWindowVisible(hwnd), 0);
        let mut area = RECT::default();
        GetClientRect(hwnd, &mut area);
        let screen = GetDC(null_mut());
        let target =
            Frame::new(screen, area.right, area.bottom, SCALE.get(), palette(false)).unwrap();
        draw(hwnd, &target);
        assert!(find(THEME).is_some());
        assert_eq!(
            GetPixel(target.device(), scale(16), scale(41)),
            bgr(palette(false).bg)
        );
        if is_installer {
            assert!(HAS_INPUT.get());
            assert!(!EDIT.get().is_null());
            SetWindowTextW(EDIT.get(), wide("No-such-test-program-9011").as_ptr());
            pump();
            draw(hwnd, &target);
            assert_eq!(
                with_host(|h| h.app.input().to_string()),
                "No-such-test-program-9011"
            );
            assert!(find(1000).is_none());
            click(hwnd, CLEAR);
            draw(hwnd, &target);
            assert_eq!(with_host(|h| h.app.input().to_string()), "");
            for id in [11, 12, 13, 10] {
                click(hwnd, id);
                draw(hwnd, &target);
                assert_eq!(HAS_INPUT.get(), id == 10);
            }
            click(hwnd, 21);
            draw(hwnd, &target);
            assert!(find(22).is_some());
            assert!(find(23).is_none());
            SendMessageW(hwnd, WM_KEYDOWN, VK_ESCAPE.into(), 1);
        } else {
            SendMessageW(hwnd, WM_KEYDOWN, VK_F1.into(), 1);
            draw(hwnd, &target);
            assert!(find(10).is_some());
            SendMessageW(hwnd, WM_KEYDOWN, VK_ESCAPE.into(), 1);
            draw(hwnd, &target);
            click(hwnd, 8);
            draw(hwnd, &target);
            assert!(find(6).is_none());
            click(hwnd, 8);
            draw(hwnd, &target);
        }
        click(hwnd, THEME);
        draw(hwnd, &target);
        assert!(LIGHT.get());
        assert_eq!(
            GetPixel(target.device(), scale(16), scale(41)),
            bgr(palette(true).bg)
        );
        click(hwnd, THEME);
        draw(hwnd, &target);
        let gdi = || GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
        let before = gdi();
        for _ in 0..60 {
            draw(hwnd, &target)
        }
        let after = gdi();
        println!("60 real window renders. GDI handles {before} -> {after}");
        assert!(after <= before + 4);
        drop(target);
        ReleaseDC(null_mut(), screen);
    }
}
#[test]
#[ignore = "Run alone to count process-wide GDI handles"]
fn hidden_native_window() {
    let app = crate::app_for_test();
    run_window(app, Some(check));
    assert!(!with_host(|_| true), "failed to initialize window");
}
