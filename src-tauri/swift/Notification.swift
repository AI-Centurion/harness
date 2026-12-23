// Shows a notification in this Mac's Notification Center; src-tauri/src/notify.rs calls it. It is Swift so that a Linux
// build needs no Objective-C compiler with Apple's headers: see src-tauri/mac-built/README.md.
import Foundation

@_cdecl("harness_notify")
public func harnessNotify(title: UnsafePointer<CChar>, body: UnsafePointer<CChar>) {
    // Without a bundle (a binary run outside Harness.app) macOS has no notification center to give.
    guard Bundle.main.bundleIdentifier != nil else { return }
    let notification = NSUserNotification()
    notification.title = String(cString: title)
    notification.informativeText = String(cString: body)
    NSUserNotificationCenter.default.deliver(notification)
}
