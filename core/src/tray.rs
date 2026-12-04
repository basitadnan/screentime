//! The tray icon, owned by the tracker.
//!
//! The GUI is a viewer and exits when its window closes, so the icon that
//! stays in the tray belongs to the process that is running anyway. Clicks and
//! menu picks arrive as messages on the tracker's hidden listener window
//! (see `daemon.rs`); nothing here polls.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HGDIOBJ,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    PostMessageW, SetForegroundWindow, TrackPopupMenu, HICON, ICONINFO, MF_SEPARATOR, MF_STRING,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_NULL,
};

use crate::logo;
use crate::win::wide;

/// Sent to the listener window for clicks and menu events.
pub const WM_TRAY: u32 = WM_APP + 1;

/// What the user picked from the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    TogglePause,
    StopTracking,
}

const ID_OPEN: usize = 1;
const ID_PAUSE: usize = 2;
const ID_STOP: usize = 3;

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
}

impl Tray {
    /// Add the icon. `hwnd` must be a real top-level window: shell callbacks
    /// go to its message queue.
    pub fn create(hwnd: HWND, paused: bool) -> Option<Self> {
        let icon = icon_from_rgba(&logo::render(32), 32)?;
        let n = notifier(hwnd, icon, paused);
        if unsafe { Shell_NotifyIconW(NIM_ADD, &n) } == 0 {
            unsafe { DestroyIcon(icon) };
            return None;
        }
        Some(Self { hwnd, icon })
    }

    /// Tooltip text follows the pause state, so hovering explains the icon.
    pub fn set_paused(&self, paused: bool) {
        let n = notifier(self.hwnd, self.icon, paused);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &n) };
    }

    /// Show the menu at the cursor and wait for a choice.
    ///
    /// `TrackPopupMenu` runs a nested message loop, so the caller must close
    /// the open session first: the seconds spent in the menu are not counted.
    pub fn menu(&self, paused: bool) -> Option<Action> {
        unsafe {
            let m = CreatePopupMenu();
            if m.is_null() {
                return None;
            }
            let label = if paused { "Resume tracking" } else { "Pause tracking" };
            for (id, text) in [(ID_OPEN, "Open Screentime"), (ID_PAUSE, label)] {
                AppendMenuW(m, MF_STRING, id, wide(text).as_ptr());
            }
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            AppendMenuW(m, MF_STRING, ID_STOP, wide("Stop tracking and quit").as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            // Without foreground the menu does not close when the user clicks
            // away.
            SetForegroundWindow(self.hwnd);
            let pick = TrackPopupMenu(
                m,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                null(),
            );
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(m);
            match pick as usize {
                ID_OPEN => Some(Action::Open),
                ID_PAUSE => Some(Action::TogglePause),
                ID_STOP => Some(Action::StopTracking),
                _ => None,
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let n = notifier(self.hwnd, self.icon, false);
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &n);
            DestroyIcon(self.icon);
        }
    }
}

fn notifier(hwnd: HWND, icon: HICON, paused: bool) -> NOTIFYICONDATAW {
    let mut n: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = hwnd;
    n.uID = 1;
    n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    n.uCallbackMessage = WM_TRAY;
    n.hIcon = icon;
    let tip = if paused { "Screentime — paused" } else { "Screentime — tracking" };
    for (dst, src) in n.szTip.iter_mut().zip(tip.encode_utf16().chain(Some(0))) {
        *dst = src;
    }
    n
}

/// A 32-bit icon from straight-alpha RGBA: a colour bitmap plus the AND mask
/// that older shell paths still expect.
fn icon_from_rgba(rgba: &[u8], size: u32) -> Option<HICON> {
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut c_void = null_mut();
        let color = CreateDIBSection(null_mut(), &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if color.is_null() || bits.is_null() {
            return None;
        }
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, rgba.len());
        for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(rgba.as_chunks::<4>().0) {
            d[0] = s[2]; // BGRA
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        // All-zero mask: transparency comes from the alpha channel.
        let mask_row = size.div_ceil(32) * 4;
        let mask_bits = vec![0u8; (mask_row * size) as usize];
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, mask_bits.as_ptr() as *const c_void);
        if mask.is_null() {
            DeleteObject(color as HGDIOBJ);
            return None;
        }
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color as HGDIOBJ);
        DeleteObject(mask as HGDIOBJ);
        (!icon.is_null()).then_some(icon)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_becomes_a_usable_icon() {
        let icon = icon_from_rgba(&logo::render(32), 32).expect("icon");
        assert!(!icon.is_null());
        unsafe { DestroyIcon(icon) };
    }
}
