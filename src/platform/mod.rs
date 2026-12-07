#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub use windows as current;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "macos")]
pub use macos as current;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
pub use linux as current;

#[cfg(not(windows))]
pub mod unix_gui;
