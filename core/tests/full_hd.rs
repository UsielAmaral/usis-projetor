//! experimental full hd stream. own file = own process, because the size switch is global

use std::net::Ipv4Addr;

use libremp_core::protocol::{auth_payload, build_video_frame};
use libremp_core::session::{dirty_rects, Rect, MAX_TILE};
use libremp_core::{capture::fit_rect, set_full_hd};

#[test]
fn every_size_field_says_1920x1080() {
    set_full_hd(true);
    let ip = Ipv4Addr::LOCALHOST;

    // login: client resolution, little-endian, after 20-byte header
    assert_eq!(auth_payload(ip, ip, &[0; 6], b"X", None)[44..48], [0x80, 0x07, 0x38, 0x04]);

    // meta: frame, pc screen, picture box, big-endian, after 20-byte header
    let meta = &build_video_frame(ip, &[], true)[20..66];
    assert_eq!(meta[4..8], [0x07, 0x80, 0x04, 0x38]);
    assert_eq!(meta[24..36], [0x07, 0x80, 0x04, 0x38, 0, 0, 0, 0, 0x07, 0x80, 0x04, 0x38]);

    assert_eq!(fit_rect(1920, 1080), (0, 0, 1920, 1080));

    // change on very last pixel: short bottom row is seen and stays inside frame
    let prev = vec![0u8; 1920 * 1080 * 3];
    let mut cur = prev.clone();
    *cur.last_mut().unwrap() = 255;
    assert_eq!(dirty_rects(&prev, &cur, MAX_TILE), Some(vec![Rect { x: 1888, y: 1056, w: 32, h: 24 }]));
}
