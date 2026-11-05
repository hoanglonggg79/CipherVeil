//! Windows Security Hardening: Anti-Debugging, Memory Protection, Screen Capture Defense.

#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::HWND,
    System::{
        Diagnostics::Debug::{CheckRemoteDebuggerPresent, IsDebuggerPresent},
        Memory::{VirtualLock, VirtualUnlock},
        Threading::GetCurrentProcess,
    },
    UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE},
};

/// Check if user-mode or remote debugger is attached to the current process.
pub fn is_debugger_present() -> bool {
    #[cfg(windows)]
    unsafe {
        if IsDebuggerPresent() != 0 {
            return true;
        }
        let mut is_remote = 0i32;
        if CheckRemoteDebuggerPresent(GetCurrentProcess(), &mut is_remote) != 0 && is_remote != 0 {
            return true;
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Apply `SetWindowDisplayAffinity` to exclude the window from screenshots, OBS, and desktop recording.
pub fn set_screen_capture_protection(hwnd_val: isize, enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        let hwnd = hwnd_val as HWND;
        let affinity = if enable {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        if SetWindowDisplayAffinity(hwnd, affinity) == 0 {
            return Err("Failed to set window display affinity on Windows".into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd_val;
        let _ = enable;
        Ok(())
    }
}

/// Lock memory buffer in RAM to prevent Windows from paging it to pagefile.sys / hiberfil.sys.
#[allow(dead_code)]
pub fn lock_memory(ptr: *const u8, len: usize) -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        if VirtualLock(ptr as _, len) == 0 {
            return Err("VirtualLock failed to pin memory page".into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (ptr, len);
        Ok(())
    }
}

/// Unlock memory buffer previously locked with `VirtualLock`.
#[allow(dead_code)]
pub fn unlock_memory(ptr: *const u8, len: usize) -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        if VirtualUnlock(ptr as _, len) == 0 {
            return Err("VirtualUnlock failed".into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (ptr, len);
        Ok(())
    }
}
