#![deny(unsafe_op_in_unsafe_fn)]

pub mod hosts;
mod security;
mod storage;
mod system;
pub mod uia;
pub use security::elevated;
pub use storage::{Guard, Store};
pub use system::{Session, apply_pending};

/// A startup error before the desktop webview exists. Never pass user data.
pub fn desktop_notice(message: &'static str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::{HSTRING, w};
    unsafe {
        let _ = MessageBoxW(
            None,
            &HSTRING::from(message),
            w!("Hidn Desktop"),
            MB_ICONERROR | MB_OK,
        );
    }
}
