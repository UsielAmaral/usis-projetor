//! libremp-core: epson protocol, capture, cast loop, wi-fi, qr, saved projectors

pub mod hex;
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
// experimental stream size, not yet tried on hardware
pub const FULL_HD: (u32, u32) = (1920, 1080);

// one cast per process, so one switch is enough
static FULL_HD_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// pick stream size; call before connecting
pub fn set_full_hd(on: bool) {
    FULL_HD_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn full_hd() -> bool {
    FULL_HD_ON.load(std::sync::atomic::Ordering::Relaxed)
}

// stream size in use
pub fn stream_size() -> (u32, u32) {
    if full_hd() { FULL_HD } else { (STREAM_W, STREAM_H) }
}
// jpeg quality for cast. 90 keeps text clean, frame ~100KB; lower if projector link chokes
pub const JPEG_QUALITY: i32 = 90;
