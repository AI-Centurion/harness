use super::*;
use crate::access::Peer;
use crate::db::shared::Device;

fn will() -> Peer {
    Peer { device: Device { id: "nMac".into(), login: "will@x.com".into(), name: "wills-mbp".into(), os: "macOS".into() }, name: "Will".into() }
}

#[test]
fn the_owner_has_full_access_under_their_own_name() {
    let w = whoami_for(None, Some(will()));
    assert_eq!(w, Whoami { access: Access::Full, name: "Will".into(), owner: "Will".into(), mac: "wills-mbp".into() });
}

#[test]
fn a_caller_reads_the_owners_harness() {
    let daniel = Caller { login: "daniel@x.com".into(), name: "Daniel".into() };
    let w = whoami_for(Some(daniel), Some(will()));
    assert_eq!(w, Whoami { access: Access::Read, name: "Daniel".into(), owner: "Will".into(), mac: "wills-mbp".into() });
}

#[test]
fn without_tailscale_the_owner_is_unnamed() {
    assert_eq!(whoami_for(None, None), Whoami { access: Access::Full, name: String::new(), owner: String::new(), mac: String::new() });
}
