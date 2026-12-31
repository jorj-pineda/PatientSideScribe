//! Asks the system not to fall asleep by itself while the app works. Closing
//! the lid or choosing Sleep still puts the computer to sleep.

#[cfg(windows)]
use windows_sys::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED, EXECUTION_STATE,
};

/// Dropping this ends the request. `begin` returns `None` if the system
/// refused, and work goes on without it.
/// Belongs to the thread that made it, as Windows requires.
#[cfg(target_os = "macos")]
pub struct StayAwake(
    objc2::rc::Retained<objc2::runtime::ProtocolObject<dyn objc2::runtime::NSObjectProtocol>>,
);

#[cfg(target_os = "macos")]
impl StayAwake {
    pub fn begin() -> Option<Self> {
        use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

        // Also keeps macOS from slowing the app down in the background.
        let options = NSActivityOptions::UserInitiated;
        // Other apps can read the reason, so it says nothing about the visit.
        let reason = NSString::from_str("Working on a recording");
        let activity =
            NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason);
        Some(Self(activity))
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
type SetState = fn(EXECUTION_STATE) -> EXECUTION_STATE;

#[cfg(windows)]
pub struct StayAwake {
    set_state: SetState,
    /// Keeps this from moving to another thread.
    _thread: std::marker::PhantomData<*const ()>,
}

#[cfg(windows)]
impl StayAwake {
    pub fn begin() -> Option<Self> {
        // SAFETY: The call takes only flags. The system ends the request if the
        // thread ends first.
        Self::begin_with(|flags| unsafe { SetThreadExecutionState(flags) })
    }

    fn begin_with(set_state: SetState) -> Option<Self> {
        // Zero means that Windows refused. Building `Self` anyway would end a
        // request that never began.
        if set_state(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) == 0 {
            return None;
        }
        Some(Self {
            set_state,
            _thread: std::marker::PhantomData,
        })
    }
}

#[cfg(windows)]
impl Drop for StayAwake {
    fn drop(&mut self) {
        (self.set_state)(ES_CONTINUOUS);
    }
}

/// No request is built for this system, so none can exist.
#[cfg(not(any(target_os = "macos", windows)))]
pub enum StayAwake {}

#[cfg(not(any(target_os = "macos", windows)))]
impl StayAwake {
    pub fn begin() -> Option<Self> {
        None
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
    #[ignore = "asks macOS about this whole process, so run it alone"]
    fn macos_stays_awake_until_the_request_is_dropped() {
        assert!(!is_kept_awake());
        let request = StayAwake::begin().unwrap();
        assert!(is_kept_awake());
        drop(request);
        assert!(!is_kept_awake());
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::cell::RefCell;

    use super::*;

    thread_local! {
        static CALLS: RefCell<Vec<EXECUTION_STATE>> = const { RefCell::new(Vec::new()) };
    }

    fn allow(flags: EXECUTION_STATE) -> EXECUTION_STATE {
        CALLS.with_borrow_mut(|calls| calls.push(flags));
        ES_CONTINUOUS
    }

    fn refuse(flags: EXECUTION_STATE) -> EXECUTION_STATE {
        CALLS.with_borrow_mut(|calls| calls.push(flags));
        0
    }

    #[test]
    fn windows_ends_a_request_once_when_it_is_dropped() {
        let request = StayAwake::begin_with(allow);
        assert!(request.is_some());
        assert_eq!(CALLS.take(), [ES_CONTINUOUS | ES_SYSTEM_REQUIRED]);
        drop(request);
        assert_eq!(CALLS.take(), [ES_CONTINUOUS]);
    }

    #[test]
    fn windows_never_ends_a_request_that_it_refused() {
        let request = StayAwake::begin_with(refuse);
        assert!(request.is_none());
        drop(request);
        assert_eq!(CALLS.take(), [ES_CONTINUOUS | ES_SYSTEM_REQUIRED]);
    }
}
