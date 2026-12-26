//! Keeps macOS from slowing Harness while phones and GitHub runners can reach this Mac. An app whose window is out of
//! sight gets little processor time ("App Nap"), and none on a busy Mac: a phone then cannot connect, and a server's
//! page in the browser does not load.

#[cfg(target_os = "macos")]
pub(super) use mac::FullSpeed;

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::{NSObjectProtocol, ProtocolObject};
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

    /// Harness runs at full speed until this is dropped. The Mac may still go to sleep.
    pub(in crate::remote) struct FullSpeed(Retained<ProtocolObject<dyn NSObjectProtocol>>);

    // SAFETY: NSProcessInfo may be used from any thread, and the token is only ever given back to it.
    unsafe impl Send for FullSpeed {}

    impl FullSpeed {
        pub(in crate::remote) fn begin() -> Self {
            let reason = NSString::from_str("Phones and GitHub runners can reach this Mac");
            // Without `LatencyCritical` a hidden app still waits behind most others on a busy Mac.
            let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep | NSActivityOptions::LatencyCritical;
            FullSpeed(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason))
        }
    }

    impl Drop for FullSpeed {
        fn drop(&mut self) {
            // SAFETY: the token is the one `beginActivityWithOptions` gave.
            unsafe { NSProcessInfo::processInfo().endActivity(&self.0) }
        }
    }
}

/// Only macOS slows an app; the tests also run on Linux.
#[cfg(not(target_os = "macos"))]
pub(super) struct FullSpeed;

#[cfg(not(target_os = "macos"))]
impl FullSpeed {
    pub(super) fn begin() -> Self {
        FullSpeed
    }
}
