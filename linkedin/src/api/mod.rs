//! LinkedIn's web site, as its own pages call it: the addresses, the session's cookies and headers, and what an answer
//! says about the session. Nothing here reads the answers' content; parse/ does.

pub mod addresses;
pub mod client;
pub mod cookies;
pub mod failure;

pub use addresses::Addresses;
pub use client::{Client, Pace};
pub use failure::Failure;
