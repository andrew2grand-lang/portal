//! Small, safe wrappers over the OS APIs Ithmo needs.
//!
//! Everything here is plain Rust or FFI with no C build step, so the Windows
//! code can be type-checked from a Mac with
//! `cargo check -p portal-sys --target x86_64-pc-windows-msvc`.

pub mod clipboard;
pub mod clock;
pub mod connect;
pub mod desktop;
pub mod firewall;
pub mod form;
pub mod fs;
pub mod host;
pub mod image;
pub mod linkspeed;
pub mod netevents;
pub mod one;
pub mod pick;
pub mod power;
pub mod process;
pub mod secret;
pub mod sleep;
pub mod startup;
pub mod taskbar;

#[cfg(windows)]
pub mod quiet_window;
#[cfg(windows)]
pub mod windows;
