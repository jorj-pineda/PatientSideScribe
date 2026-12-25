//! Asks the system not to sleep on its own while a recording runs. The screen
//! can still turn off and lock. The patient can still put the computer to sleep.

/// Dropping this lets the computer sleep again. The system also drops the
/// request if the app dies.
pub struct KeepAwake(#[allow(dead_code)] system::Request);

impl KeepAwake {
    /// Returns nothing if the system refused. Keep the result on the thread that
    /// asked, because Windows ties the request to that thread.
    pub fn request() -> Option<Self> {
        system::Request::new().map(Self)
    }
}

#[cfg(target_os = "macos")]
mod system {
    use objc2::{
        rc::Retained,
        runtime::{NSObjectProtocol, ProtocolObject},
    };
    use objc2_foundation::{ns_string, NSActivityOptions, NSProcessInfo};

    pub struct Request(Retained<ProtocolObject<dyn NSObjectProtocol>>);

    impl Request {
        pub fn new() -> Option<Self> {
            Some(Self(
                NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                    NSActivityOptions::UserInitiated,
                    ns_string!("Recording"),
                ),
            ))
        }
    }

    impl Drop for Request {
        fn drop(&mut self) {
            // SAFETY: `beginActivityWithOptions` returned this object, and it ends once.
            unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
        }
    }
}

#[cfg(windows)]
mod system {
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    };

    pub struct Request;

    impl Request {
        pub fn new() -> Option<Self> {
            // SAFETY: This only takes flags. Zero means that Windows refused.
            let previous = unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
            (previous != 0).then_some(Self)
        }
    }

    impl Drop for Request {
        fn drop(&mut self) {
            // SAFETY: As above.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod system {
    pub struct Request;

    impl Request {
        pub fn new() -> Option<Self> {
            None
        }
    }
}
