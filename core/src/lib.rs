//! libremp-core: epson protocol, capture, cast loop, wi-fi, qr, saved projectors

pub mod hex;
pub mod users;
pub mod wifi;
pub mod capture;
#[cfg(target_os = "linux")]
pub mod screencast;
#[cfg(target_os = "linux")]
pub mod x11_cursor;
pub mod protocol;
pub mod config;
pub mod qr;
pub mod session;

// stream size proven on hardware
pub const STREAM_W: u32 = 1024;
pub const STREAM_H: u32 = 768;
// jpeg quality for cast. 90 keeps text clean, frame ~100KB; lower if projector link chokes
pub const JPEG_QUALITY: i32 = 90;
