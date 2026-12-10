//! Win32 helpers for front ends: app icons, theme, known folders.

use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWCP_DEFAULT,
    DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
    KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHDefExtractIconW, SHGetKnownFolderPath};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, DestroyIcon, EnumWindows, FindWindowExW, FindWindowW, GetClassNameW,
    GetIconInfo, GetWindowTextW, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, SetWindowLongW, SetWindowPos, ShowWindow, SystemParametersInfoW,
    SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNOACTIVATE,
    HICON, ICONINFO, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::win::{from_wide, wide};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Straight (non-premultiplied) RGBA pixels.
#[derive(Debug, Clone)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// The icon of an executable, extracted at `size` px (the closest the file
/// provides, scaled by the shell).
pub fn exe_icon(exe: &str, size: u32) -> Option<Rgba> {
    let path = wide(exe);
    let mut icon: HICON = null_mut();
    let hr = unsafe { SHDefExtractIconW(path.as_ptr(), 0, 0, &mut icon, null_mut(), size & 0xFFFF) };
    if hr != 0 || icon.is_null() {
        return None;
    }
    let out = unsafe { icon_pixels(icon) };
    unsafe { DestroyIcon(icon) };
    out
}

unsafe fn bitmap_bgra(bmp: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut bm: BITMAP = std::mem::zeroed();
    if GetObjectW(bmp, size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut c_void) == 0 {
        return None;
    }
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    if w <= 0 || h <= 0 || w > 1024 || h > 1024 {
        return None;
    }
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: -h, // top-down
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..std::mem::zeroed()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(null_mut());
    let lines = GetDIBits(dc, bmp, 0, h as u32, buf.as_mut_ptr() as *mut c_void, &mut bi, DIB_RGB_COLORS);
    ReleaseDC(null_mut(), dc);
    (lines == h).then_some((w as u32, h as u32, buf))
}

unsafe fn icon_pixels(icon: HICON) -> Option<Rgba> {
    let mut info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(icon, &mut info) == 0 {
        return None;
    }
    let color = bitmap_bgra(info.hbmColor);
    let mask = if info.hbmMask.is_null() { None } else { bitmap_bgra(info.hbmMask) };
    if !info.hbmColor.is_null() {
        DeleteObject(info.hbmColor);
    }
    if !info.hbmMask.is_null() {
        DeleteObject(info.hbmMask);
    }
    let (w, h, mut px) = color?;
    // Old icons have no alpha channel: take transparency from the AND mask
    // (black = opaque).
    if px.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        let (mw, mh, m) = mask?;
        if (mw, mh) != (w, h) {
            return None;
        }
        for (p, mp) in px.as_chunks_mut::<4>().0.iter_mut().zip(m.as_chunks::<4>().0) {
            p[3] = if mp[0] == 0 { 255 } else { 0 };
        }
    }
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2); // BGRA -> RGBA
    }
    Some(Rgba { width: w, height: h, pixels: px })
}

/// The user's Downloads folder (wherever it was moved to).
pub fn downloads_dir() -> Option<PathBuf> {
    unsafe {
        let mut p = null_mut();
        let hr = SHGetKnownFolderPath(&FOLDERID_Downloads, 0, null_mut(), &mut p);
        if hr != 0 || p.is_null() {
            return None;
        }
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        let s = from_wide(std::slice::from_raw_parts(p, len));
        CoTaskMemFree(p as *const c_void);
        Some(PathBuf::from(s))
    }
}

/// Whether Windows "Animation effects" is on (Settings > Accessibility >
/// Visual effects). Off is the platform's reduced-motion preference.
pub fn animations_enabled() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
    let mut on: i32 = 1;
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut c_void, 0) };
    ok == 0 || on != 0
}

/// Whether Windows apps are set to dark mode.
pub fn system_dark_mode() -> bool {
    let mut value = 1u32;
    let mut size = 4u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(PERSONALIZE).as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut value as *mut u32 as *mut c_void,
            &mut size,
        )
    };
    rc == 0 && value == 0
}

/// Call `on_change` (on a background thread) whenever the Windows
/// personalisation settings change. Blocks in the kernel; costs nothing.
pub fn watch_theme(on_change: impl Fn() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let mut key: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide(PERSONALIZE).as_ptr(), 0, KEY_NOTIFY | KEY_READ, &mut key) != 0 {
            return;
        }
        while RegNotifyChangeKeyValue(key, 0, REG_NOTIFY_CHANGE_LAST_SET, null_mut(), 0) == 0 {
            on_change();
        }
        RegCloseKey(key);
    });
}

/// Let whichever process we signal next bring its window to the front.
pub fn allow_any_foreground() {
    const ASFW_ANY: u32 = u32::MAX;
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

/// The main window's title. Two windows share the process (main + desktop
/// widget), so lookups go by exact title, not just "some window of ours".
pub const APP_TITLE: &str = "Screentime";
/// The desktop widget's title.
pub const WIDGET_TITLE: &str = "Screentime Widget";

/// Windows 11 Acrylic behind the window, with rounded corners and a title bar
/// that matches the theme. Acrylic blurs whatever is behind the window (Mica
/// only tints with the wallpaper), which is what makes translucent panels read
/// as frosted glass. False when the compositor refuses (Windows 10, a remote
/// session, transparency turned off), and the caller keeps an opaque window.
pub fn apply_backdrop(dark: bool) -> bool {
    apply_backdrop_titled(APP_TITLE, dark)
}

/// The same, for whichever of our windows carries `title`.
pub fn apply_backdrop_titled(title: &str, dark: bool) -> bool {
    let Some(hwnd) = own_window_titled(title) else { return false };
    let ok = set_attribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW);
    let _ = set_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
    let _ = set_dark_titlebar_titled(title, dark);
    ok
}

/// Turn the optional Windows backdrop back off.
pub fn clear_backdrop() {
    clear_backdrop_titled(APP_TITLE);
}

pub fn clear_backdrop_titled(title: &str) {
    let Some(hwnd) = own_window_titled(title) else { return };
    let _ = set_attribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
    let _ = set_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT);
}

/// The title bar is drawn by Windows, not by us, so it has to be told.
pub fn set_dark_titlebar(dark: bool) -> bool {
    set_dark_titlebar_titled(APP_TITLE, dark)
}

pub fn set_dark_titlebar_titled(title: &str, dark: bool) -> bool {
    match own_window_titled(title) {
        Some(hwnd) => set_attribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(dark)),
        None => false,
    }
}

fn set_attribute(hwnd: HWND, attribute: i32, value: i32) -> bool {
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute as u32,
            &value as *const i32 as *const c_void,
            size_of::<i32>() as u32,
        ) == 0
    }
}

/// Our own top-level window with exactly this title. iced 0.14 does not hand
/// out the handle, so the only way to reach it is to look for a visible winit
/// window of this process. winit 0.30 registers it under the plain Windows
/// class "Window Class"; its hidden helper windows share the process but have
/// no title, and other apps (Nook) share the class, so the title must match.
fn own_window_titled(title: &str) -> Option<HWND> {
    struct Find {
        pid: u32,
        title: String,
        found: HWND,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> i32 {
        let f = &mut *(lp as *mut Find);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == f.pid && IsWindowVisible(hwnd) != 0 {
            let mut buf = [0u16; 64];
            let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if n > 0 && from_wide(&buf[..n as usize]) == f.title {
                let mut cls = [0u16; 32];
                let cn = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
                if from_wide(&cls[..cn.max(0) as usize]) == "Window Class" {
                    f.found = hwnd;
                    return 0; // stop
                }
            }
        }
        1
    }
    let mut f = Find { pid: unsafe { GetCurrentProcessId() }, title: title.to_string(), found: null_mut() };
    unsafe { EnumWindows(Some(cb), &mut f as *mut Find as LPARAM) };
    (!f.found.is_null()).then_some(f.found)
}

// ------------------------------------------------------------------ widget

/// Turn the widget window into a desktop fixture: no taskbar button, no
/// Alt-Tab entry, never activated by a click, and pinned to the bottom of the
/// z-order so every window sits above it — the Rainmeter-skin position. The
/// Acrylic backdrop keeps working because the window stays top-level
/// (parenting it into the desktop layer would cost the blur). Call again
/// after a theme or glass change; harmless if the window is gone.
pub fn pin_widget(glass: bool, dark: bool) {
    let Some(hwnd) = own_window_titled(WIDGET_TITLE) else { return };
    unsafe {
        let ex = GetWindowLongW(hwnd, -20); // GWL_EXSTYLE
        SetWindowLongW(hwnd, -20, ex | (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as i32);
    }
    if glass {
        apply_backdrop_titled(WIDGET_TITLE, dark);
    } else {
        clear_backdrop_titled(WIDGET_TITLE);
    }
    keep_widget_at_bottom();
}

/// Put the widget back behind every app window: restore it if Show Desktop
/// (Win+D) minimized it, then slot it in directly above the desktop's own
/// layer (wallpaper + icons) and below everything else, without taking focus.
/// Plain `HWND_BOTTOM` would be *under* the wallpaper layer and never
/// visible, so the desktop window itself is the anchor. Cheap enough to call
/// every couple of seconds.
pub fn keep_widget_at_bottom() {
    let Some(hwnd) = own_window_titled(WIDGET_TITLE) else { return };
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        // SetWindowPos places the window directly above hWndInsertAfter, so
        // the desktop's own window is exactly the right anchor.
        // No desktop layer found: leave the z-order alone.
        if let Some(host) = desktop_icon_host() {
            SetWindowPos(hwnd, host, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

/// The top-level window that hosts the desktop icons: Progman normally, a
/// WorkerW once a wallpaper app has split the desktop (the 0x052C trick).
fn desktop_icon_host() -> Option<HWND> {
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null_mut());
        if !progman.is_null()
            && !FindWindowExW(progman, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null_mut()).is_null()
        {
            return Some(progman);
        }
        let mut host: isize = 0;
        // EnumWindows reports FALSE when the callback stops early, so only
        // the handle counts here.
        EnumWindows(Some(workerw_with_icons), &mut host as *mut isize as LPARAM);
        (host != 0).then_some(host as HWND)
    }
}

unsafe extern "system" fn workerw_with_icons(hwnd: HWND, lp: LPARAM) -> i32 {
    let out = lp as *mut isize;
    let mut cls = [0u16; 32];
    let n = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
    if from_wide(&cls[..n.max(0) as usize]) == "WorkerW"
        && !FindWindowExW(hwnd, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null_mut()).is_null()
    {
        *out = hwnd as isize;
        return 0; // stop, found it
    }
    1
}

/// Move the widget to a spot in physical pixels (the saved position).
pub fn move_widget(x: i32, y: i32) {
    let Some(hwnd) = own_window_titled(WIDGET_TITLE) else { return };
    unsafe {
        SetWindowPos(hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Where the widget sits now, in physical pixels; none while minimized, so a
/// Show Desktop between ticks is never saved as a position.
pub fn widget_pos() -> Option<(i32, i32)> {
    let hwnd = own_window_titled(WIDGET_TITLE)?;
    if unsafe { IsIconic(hwnd) != 0 } {
        return None;
    }
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if unsafe { GetWindowRect(hwnd, &mut rc) } == 0 {
        return None;
    }
    Some((rc.left, rc.top))
}

/// A sensible first spot for the widget: the bottom-right of the work area
/// (above the taskbar), in physical pixels.
pub fn default_widget_pos() -> (i32, i32) {
    unsafe {
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut _ as *mut c_void, 0) == 0 {
            (100, 100)
        } else {
            (rc.right - 420, rc.bottom - 460)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_explorer_icon() {
        let icon = exe_icon(r"C:\Windows\explorer.exe", 48).expect("explorer has an icon");
        assert_eq!((icon.width, icon.height), (48, 48));
        assert_eq!(icon.pixels.len(), 48 * 48 * 4);
        assert!(icon.pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 200), "has opaque pixels");
        assert!(icon.pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0), "has a transparent margin");
    }

    #[test]
    fn missing_files_have_no_icon_and_downloads_exist() {
        assert!(exe_icon(r"C:\definitely\not\here.exe", 32).is_none());
        assert!(downloads_dir().is_some());
    }
}
