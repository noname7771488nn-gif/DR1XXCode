//! Windows-only helper that removes the OS caption from the main window.
//!
//! winit creates the window requested with `with_decorations(false)`, but on
//! Windows it may still leave `WS_CAPTION | WS_THICKFRAME` in the window style
//! (DWM then reserves a ~44 px title strip at the top of the client area).
//! DR1XXCode draws its own title bar, so we strip those bits directly. The
//! check is repeated because winit re-applies the frame style when the window
//! is maximized or restored.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn GetWindowLongW(hwnd: *mut c_void, index: i32) -> i32;
        fn SetWindowLongW(hwnd: *mut c_void, index: i32, value: i32) -> i32;
        fn SetWindowPos(
            hwnd: *mut c_void,
            after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    const GWL_STYLE: i32 = -16;
    const WS_CAPTION: i32 = 0x00C0_0000;
    const WS_THICKFRAME: i32 = 0x0004_0000;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    pub fn find_window(title: &str) -> isize {
        let mut w: Vec<u16> = title.encode_utf16().collect();
        w.push(0);
        unsafe { FindWindowW(std::ptr::null(), w.as_ptr()) as isize }
    }

    /// Strip `WS_CAPTION | WS_THICKFRAME` from the window style. Returns true
    /// when the style was changed (and the frame was recalculated).
    pub fn strip_caption(hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        let h = hwnd as *mut c_void;
        unsafe {
            let style = GetWindowLongW(h, GWL_STYLE);
            let wanted = style & !(WS_CAPTION | WS_THICKFRAME);
            if wanted == style {
                return false;
            }
            SetWindowLongW(h, GWL_STYLE, wanted);
            SetWindowPos(
                h,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            true
        }
    }
}

#[cfg(windows)]
pub use imp::{find_window, strip_caption};

#[cfg(not(windows))]
pub fn find_window(_title: &str) -> isize {
    0
}

#[cfg(not(windows))]
pub fn strip_caption(_hwnd: isize) -> bool {
    false
}
