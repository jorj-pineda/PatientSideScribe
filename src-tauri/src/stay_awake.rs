//! Asks the system not to fall asleep by itself while the app works. Closing
//! the lid or choosing Sleep still puts the computer to sleep.

/// Dropping this ends the request. Best effort: work goes on without it.
/// Belongs to the thread that made it, as Windows requires.
#[cfg(target_os = "macos")]
pub struct StayAwake(
    objc2::rc::Retained<objc2::runtime::ProtocolObject<dyn objc2::runtime::NSObjectProtocol>>,
);

#[cfg(target_os = "macos")]
impl StayAwake {
    pub fn begin() -> Self {
        use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

        // Also keeps macOS from slowing the app down in the background.
        let options = NSActivityOptions::UserInitiated;
        // Other apps can read the reason, so it says nothing about the visit.
        let reason = NSString::from_str("Working on a recording");
        Self(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason))
    }
}

#[cfg(target_os = "macos")]
impl Drop for StayAwake {
    fn drop(&mut self) {
        // SAFETY: `begin` got this from `beginActivityWithOptions:reason:`.
        unsafe { objc2_foundation::NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}

#[cfg(windows)]
pub struct StayAwake(std::marker::PhantomData<*const ()>);

#[cfg(windows)]
impl StayAwake {
    pub fn begin() -> Self {
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
        };
        // SAFETY: The call takes only flags. The system ends the request if the
        // thread ends first.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        Self(std::marker::PhantomData)
    }
}

#[cfg(windows)]
impl Drop for StayAwake {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS};
        // SAFETY: As in `begin`, and on the same thread.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
pub struct StayAwake;

#[cfg(not(any(target_os = "macos", windows)))]
impl StayAwake {
    pub fn begin() -> Self {
        Self
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::process::Command;

    use super::*;

    /// Asks macOS, not our own code, whether this process keeps it awake.
    fn is_kept_awake() -> bool {
        let output = Command::new("/usr/bin/pmset")
            .args(["-g", "assertions"])
            .output()
            .unwrap();
        let process = format!("pid {}(", std::process::id());
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line.contains(&process) && line.contains("Working on a recording"))
    }

    #[test]
    fn macos_stays_awake_until_the_request_is_dropped() {
        assert!(!is_kept_awake());
        let request = StayAwake::begin();
        assert!(is_kept_awake());
        drop(request);
        assert!(!is_kept_awake());
    }
}
