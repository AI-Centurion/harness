//! Keeps macOS from slowing Harness while a page uses a server. The page is in a browser, so Harness's own window is
//! often out of sight, and macOS then gives an app little processor time ("App Nap").

use std::io::Result;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use super::Connection;

/// A connection to a server, with Harness at full speed until it closes.
pub(super) struct FullSpeedConnection {
    connection: Box<dyn Connection>,
    _activity: activity::Activity,
}

impl FullSpeedConnection {
    pub(super) fn new(connection: Box<dyn Connection>) -> Self {
        FullSpeedConnection { connection, _activity: activity::Activity::begin() }
    }
}

impl AsyncRead for FullSpeedConnection {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.connection).poll_read(cx, buf)
    }
}

impl AsyncWrite for FullSpeedConnection {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bytes: &[u8]) -> Poll<Result<usize>> {
        Pin::new(&mut self.connection).poll_write(cx, bytes)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.connection).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.connection).poll_shutdown(cx)
    }
}

#[cfg(target_os = "macos")]
mod activity {
    use objc2::rc::Retained;
    use objc2::runtime::{NSObjectProtocol, ProtocolObject};
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

    /// macOS counts these, and slows Harness again once none is left. The Mac may still go to sleep.
    pub(super) struct Activity(Retained<ProtocolObject<dyn NSObjectProtocol>>);

    // SAFETY: NSProcessInfo may be used from any thread, and the token is only ever given back to it.
    unsafe impl Send for Activity {}

    impl Activity {
        pub(super) fn begin() -> Self {
            let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep | NSActivityOptions::LatencyCritical;
            Activity(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &NSString::from_str("A page is using a server")))
        }
    }

    impl Drop for Activity {
        fn drop(&mut self) {
            // SAFETY: the token is the one `beginActivityWithOptions` gave.
            unsafe { NSProcessInfo::processInfo().endActivity(&self.0) }
        }
    }
}

/// Only macOS slows an app; the tests also run on Linux.
#[cfg(not(target_os = "macos"))]
mod activity {
    pub(super) struct Activity;

    impl Activity {
        pub(super) fn begin() -> Self {
            Activity
        }
    }
}
