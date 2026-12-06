//! When the window closes the process stays (the bar feed, the folder
//! runner). What the window used goes back to the kernel a moment later:
//! glibc keeps freed arenas otherwise (the Tauri app did the same, tray.rs).

use std::time::Duration;

/// Hand freed heap back, three seconds from now, off the UI thread.
pub fn later() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(3));
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: glibc's malloc_trim takes a size and touches only the
        // allocator's own state (Arch only, so glibc always).
        unsafe { malloc_trim(0) };
    });
}
