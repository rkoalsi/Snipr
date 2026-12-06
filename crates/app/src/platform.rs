//! Process-level platform setup.

/// Call first thing in `main`.
pub fn init_process() {
    #[cfg(windows)]
    windows::init();
}

#[cfg(windows)]
mod windows {
    #[cfg(not(debug_assertions))]
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    use windows_sys::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };

    pub fn init() {
        // SAFETY: plain Win32 calls with constant arguments, before any window
        // exists. Failure (already set, older Windows) is harmless.
        unsafe {
            // Per-monitor DPI awareness: cursor positions, monitor geometry
            // and captures are all in physical pixels.
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            // Release builds use the GUI subsystem; reattach to the terminal
            // we were started from so CLI output still shows up.
            #[cfg(not(debug_assertions))]
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

/// Open the system's Screen Recording privacy settings (macOS only).
pub fn open_screen_recording_settings() {
    #[cfg(target_os = "macos")]
    {
        let url = "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";
        if let Err(e) = std::process::Command::new("/usr/bin/open").arg(url).spawn() {
            tracing::warn!("could not open System Settings: {e}");
        }
    }
}

/// True when running from inside a macOS `.app` bundle.
#[cfg(target_os = "macos")]
pub fn in_app_bundle() -> bool {
    std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
}
