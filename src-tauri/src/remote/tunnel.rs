//! The Noise tunnel between a browser and this Mac, as bytes: the handshake, the encrypted frames, and the messages
//! cut into frames. relay/loader/noise.js and relay/loader/frames.js are the browser's side of each.

mod frames;
mod noise;
pub(super) use frames::*;
pub(super) use noise::*;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod vector_tests;
