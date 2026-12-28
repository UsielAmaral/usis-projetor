//! One cast: grab screen, talk to projector, send only changed parts, retry till told stop.

use std::io;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::capture::{self, FrameGrabber};
use crate::protocol::{self, VideoTile};
use crate::users::{self, Joined, User};
use crate::{STREAM_H, STREAM_W};

const TARGET_FPS: u64 = 24;
// silent audio slice cadence on aux channel, same as windows client
const AUDIO_SLICE: Duration = Duration::from_millis(100);
// whole picture resent this often, so any lost part heals fast
const FULL_REFRESH: Duration = Duration::from_secs(1);
// change detection grid, 16-aligned for 4:2:0 jpeg
const CELL: usize = 32;
// biggest tile windows client sends = RESEARCHLAB's reported jpeg rect max
pub const MAX_TILE: (u16, u16) = (624, 416);
// parts merged down to this many; past NOISE parts or this much area, whole picture is cheaper
const MAX_RECTS: usize = 8;
const NOISE_RECTS: usize = 64;
const MAX_PARTIAL_AREA: f32 = 0.6;

// what to cast to
#[derive(Debug, Clone, Default)]
pub struct CastOptions {
    pub ssid: String,
    pub password: String,
    pub projector_ip: Option<Ipv4Addr>,
    pub keyword: Option<String>,
    pub give_up_after: Option<u32>,
    pub full_frames_only: bool,
    // cast a new virtual monitor instead of mirroring
    pub extend: bool,
}

// cast progress, told to ui
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum CastEvent {
    // on the projector. list of everyone, again on each change; showing = our picture is being sent
    Joined { projector: String, me: Ipv4Addr, users: Vec<User>, showing: bool },
    // could not make the monitor; still connected
    ShowFailed { kind: FailKind },
    Sharing,
    Connecting { attempt: u32 },
    Casting { projector: String },
    Reconnecting { reason: String },
}

// why cast stopped by itself
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FailKind {
    Capture,
    NotWayland,
    Rejected,
    Unreachable,
}

// cast failure, words fit for a person
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CastError {
    pub kind: FailKind,
    pub message: String,
}

impl std::fmt::Display for CastError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

// one screen area in stream pixels
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

// virtual monitor needs wayland: say so before asking desktop or projector anything
fn check_session(opts: &CastOptions) -> Result<(), CastError> {
    if cfg!(target_os = "linux") && opts.extend && capture::detect_backend() != capture::CaptureBackend::LinuxWaylandPortal {
        return Err(CastError {
            kind: FailKind::NotWayland,
            message: "O segundo monitor exige uma sessão Wayland no Linux.".into(),
        });
    }
    Ok(())
}

// screen to send
pub fn open_grabber(opts: &CastOptions) -> Result<Box<dyn FrameGrabber>, CastError> {
    check_session(opts)?;
    let grabber = if opts.extend { capture::extend_grabber() } else { capture::detect_grabber() };
    grabber.map_err(|message| CastError { kind: FailKind::Capture, message })
}

// pick screen grabber, then cast till stop flag drops
pub fn run(opts: &CastOptions, running: &AtomicBool, on_event: &mut dyn FnMut(CastEvent)) -> Result<(), CastError> {
    check_session(opts)?;
    on_event(CastEvent::Sharing);
    let mut grabber = open_grabber(opts)?;
    run_with(opts, grabber.as_mut(), running, on_event)
}

// be on the projector till running drops. showing = send our picture too; turn it on and off at will.
// monitor is made only when showing starts, and we stay connected while desktop asks the user about it.
// showing starts in the same login. ponytail: stopping says goodbye and logs in again, the only way proven on x39
pub fn run_joined(
    opts: &CastOptions,
    running: &AtomicBool,
    showing: &AtomicBool,
    open_grabber: &dyn Fn() -> Result<Box<dyn FrameGrabber>, CastError>,
    on_event: &(dyn Fn(CastEvent) + Sync),
) -> Result<(), CastError> {
    let on = |f: &AtomicBool| f.load(Ordering::Relaxed);
    let ip = opts.projector_ip.ok_or_else(|| CastError { kind: FailKind::Unreachable, message: "No projector address.".into() })?;
    let mut retry = false;
    while on(running) {
        let mut joined = match users::join(ip, opts.keyword.as_deref()) {
            Ok(j) => j,
            // projector may need a moment after we stopped showing
            Err(e) if retry && e.kind == FailKind::Unreachable => {
                eprintln!("[*] Joining again: {e}");
                retry = false;
                nap(Duration::from_secs(1), running);
                continue;
            }
            Err(e) => return Err(e),
        };
        let ready = AtomicBool::new(false);
        let grabber = std::thread::scope(|s| {
            let stay = s.spawn(|| {
                joined.wait(&|| on(running) && !on(&ready), &mut |name, me, users| {
                    on_event(CastEvent::Joined { projector: name.into(), me, users: users.to_vec(), showing: false })
                })
            });
            let mut grabber = None;
            while !stay.is_finished() {
                if on(showing) {
                    on_event(CastEvent::Sharing);
                    match open_grabber() {
                        // stopped while desktop asked: drop it
                        Ok(g) if on(showing) => {
                            grabber = Some(g);
                            ready.store(true, Ordering::Relaxed);
                            break;
                        }
                        Ok(_) => {}
                        Err(e) => {
                            eprintln!("[-] No monitor to show: {e}");
                            showing.store(false, Ordering::Relaxed);
                            on_event(CastEvent::ShowFailed { kind: e.kind });
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let end = stay.join().unwrap_or_else(|_| Err(CastError { kind: FailKind::Unreachable, message: "Internal error.".into() }));
            end.map(|_| grabber)
        })?;
        match grabber {
            Some(mut g) => {
                cast(opts, g.as_mut(), Some(joined), showing, &mut |e| on_event(e))?;
                retry = true;
            }
            None => joined.leave(),
        }
    }
    Ok(())
}

// cast with given grabber. reconnect on drop, give up after n failed connects
pub fn run_with(
    opts: &CastOptions,
    grabber: &mut dyn FrameGrabber,
    running: &AtomicBool,
    on_event: &mut dyn FnMut(CastEvent),
) -> Result<(), CastError> {
    cast(opts, grabber, None, running, on_event)
}

// joined = session to use first, instead of a new login
fn cast(
    opts: &CastOptions,
    grabber: &mut dyn FrameGrabber,
    mut joined: Option<Joined>,
    running: &AtomicBool,
    on_event: &mut dyn FnMut(CastEvent),
) -> Result<(), CastError> {
    // person can take the screen back with one click, so give way. command line has no such button: keeps sending
    let give_way = joined.is_some();
    let full_only = opts.full_frames_only || std::env::var_os("LIBREMP_FULL_FRAMES").is_some_and(|v| v == "1");
    let mut failures = 0u32;
    while running.load(Ordering::Relaxed) {
        on_event(CastEvent::Connecting { attempt: failures + 1 });
        let client = match joined.take() {
            Some(j) => protocol::EpsonClient::show(j),
            None => protocol::EpsonClient::connect(&opts.password, &opts.ssid, opts.projector_ip, opts.keyword.as_deref()),
        };
        let mut client =
            match client {
                Ok(c) => c,
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                    eprintln!("[-] Connection refused: {e}");
                    return Err(CastError {
                        kind: FailKind::Rejected,
                        message: "The projector refused the connection. If it shows a 4-digit keyword, enter it. \
                                  Another device may also be presenting."
                            .into(),
                    });
                }
                Err(e) => {
                    eprintln!("[-] Connection failed: {e}");
                    failures += 1;
                    if opts.give_up_after.is_some_and(|n| failures >= n) {
                        eprintln!("[-] Giving up after {failures} failed attempts.");
                        return Err(CastError {
                            kind: FailKind::Unreachable,
                            message: "The projector did not answer. Check that it is on and on this network, then try again."
                                .into(),
                        });
                    }
                    eprintln!("[*] Retrying in 3s...");
                    nap(Duration::from_secs(3), running);
                    continue;
                }
            };
        failures = 0;
        on_event(CastEvent::Casting { projector: client.name.clone() });
        let reason = stream(&mut client, grabber, running, full_only, give_way, on_event);
        if !running.load(Ordering::Relaxed) {
            eprintln!("\n[*] Stop requested, disconnecting...");
            client.disconnect();
            break;
        }
        eprintln!("[-] Stream ended: {reason}");
        on_event(CastEvent::Reconnecting { reason });
        nap(Duration::from_secs(2), running);
    }
    Ok(())
}

// sleep in small steps so stop is quick
fn nap(total: Duration, running: &AtomicBool) {
    let end = Instant::now() + total;
    while running.load(Ordering::Relaxed) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
}

// what to send for one grabbed screen
enum Plan {
    Skip,
    Full,
    Partial(Vec<Rect>),
}

// tile cap: windows size, smaller if projector says so. never bigger: only windows size is proven
pub fn tile_limit(reported: Option<(u16, u16)>) -> (u16, u16) {
    let (w, h) = reported.unwrap_or(MAX_TILE);
    // 16-aligned for 4:2:0 jpeg
    ((w.min(MAX_TILE.0) & !15).max(16), (h.min(MAX_TILE.1) & !15).max(16))
}

// jpeg each tile on its own thread; whole frame encodes ~4x faster
fn encode_all(screen: &[u8], rects: &[Rect]) -> Vec<Vec<u8>> {
    let one = |r: &Rect| capture::encode_tile(screen, r.x, r.y, r.w, r.h);
    if rects.len() < 2 {
        return rects.iter().map(one).collect();
    }
    // ponytail: one thread per tile, fine at <= ~32 tiles; pool if tile count ever grows
    std::thread::scope(|s| {
        let jobs: Vec<_> = rects.iter().map(|r| s.spawn(move || one(r))).collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
    })
}

// keep session alive, grab, send whole or changed parts, hold fps
fn stream(
    client: &mut protocol::EpsonClient,
    grabber: &mut dyn FrameGrabber,
    running: &AtomicBool,
    full_only: bool,
    give_way: bool,
    on_event: &mut dyn FnMut(CastEvent),
) -> String {
    let my_ip = client.my_ip;
    let tile = tile_limit(client.caps.max_tile);
    let (sw, sh) = (STREAM_W, STREAM_H);
    eprintln!("[*] Sending {sw}x{sh}");
    let whole = split_tile(&Rect { x: 0, y: 0, w: sw as u16, h: sh as u16 }, tile);
    let frame_budget = Duration::from_micros(1_000_000 / TARGET_FPS);
    let mut last_audio = Instant::now();
    let mut told: Option<Vec<User>> = None;
    let mut was_shown = false;
    let mut last_full = Instant::now();
    let mut prev: Option<Vec<u8>> = None;
    let mut sent = 0u64;

    while running.load(Ordering::Relaxed) {
        let t0 = Instant::now();

        // upkeep first, so session lives even while capture waits
        if let Err(e) = client.service_control() {
            return format!("Control channel: {e}");
        }
        if let Some(users) = client.users.take().filter(|u| told.as_ref() != Some(u)) {
            let shown = users.iter().any(|u| u.ip == my_ip && u.on_screen);
            // another computer took the screen: stop, never take it back by ourselves
            let lost = give_way && was_shown && !shown;
            was_shown |= shown;
            if lost {
                running.store(false, Ordering::Relaxed);
            }
            on_event(CastEvent::Joined { projector: client.name.clone(), me: my_ip, users: users.clone(), showing: !lost });
            if lost {
                return "another computer took the screen".into();
            }
            told = Some(users);
        }
        if last_audio.elapsed() > Duration::from_secs(1) {
            last_audio = Instant::now() - AUDIO_SLICE;
        }
        while last_audio.elapsed() >= AUDIO_SLICE {
            if let Err(e) = protocol::send_keepalive(&mut client.s_aux) {
                return format!("Keepalive: {e}");
            }
            last_audio += AUDIO_SLICE;
        }

        let Some(screen) = grabber.grab() else {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        let t_capture = t0.elapsed();

        let plan = match &prev {
            Some(p) if !full_only && last_full.elapsed() < FULL_REFRESH => match dirty_rects(p, &screen, tile) {
                Some(r) if r.is_empty() => Plan::Skip,
                Some(r) => Plan::Partial(r),
                None => Plan::Full,
            },
            _ => Plan::Full,
        };

        let parts = match &plan {
            Plan::Skip => None,
            Plan::Full => {
                last_full = Instant::now();
                Some((whole.as_slice(), true))
            }
            Plan::Partial(rects) => Some((rects.as_slice(), false)),
        };
        let frame = parts.map(|(rects, with_meta)| {
            let jpegs = encode_all(&screen, rects);
            let tiles: Vec<VideoTile> =
                rects.iter().zip(&jpegs).map(|(r, jpeg)| VideoTile { jpeg, x: r.x, y: r.y, w: r.w, h: r.h }).collect();
            protocol::build_video_frame(my_ip, &tiles, with_meta)
        });
        let t_encode = t0.elapsed();

        if let Some(frame) = &frame {
            if let Err(e) = protocol::send_frame(&mut client.s_video, frame) {
                return format!("{e}");
            }
            sent += 1;
            if sent <= 5 || sent.is_multiple_of(100) {
                let total_ms = t0.elapsed().as_millis().max(1);
                eprintln!(
                    "  Frame {sent}: {} cap={}ms enc={}ms send={}ms ({}KB)",
                    match &plan { Plan::Partial(r) => format!("{} part(s)", r.len()), _ => "full".into() },
                    t_capture.as_millis(),
                    (t_encode - t_capture).as_millis(),
                    total_ms.saturating_sub(t_encode.as_millis()),
                    frame.len() / 1024,
                );
                // all black almost always = os blocked capture (bars are black anyway, so check all)
                if screen.iter().all(|&b| b == 0) {
                    eprintln!("\n[!] WARNING: the captured frame is entirely black.");
                    eprintln!("    -> On Wayland, approve the screen-share prompt when it appears.");
                    eprintln!("    -> On macOS, allow Screen Recording in System Settings > Privacy.\n");
                }
            }
        }
        prev = Some(screen);

        let elapsed = t0.elapsed();
        if elapsed < frame_budget {
            std::thread::sleep(frame_budget - elapsed);
        }
    }
    "Stopped".to_string()
}

// changed areas between two rgb frames, cut to tile size. empty = no change, none = send whole frame
pub fn dirty_rects(prev: &[u8], cur: &[u8], tile: (u16, u16)) -> Option<Vec<Rect>> {
    let (w, h) = (STREAM_W as usize, STREAM_H as usize);
    if prev.len() != cur.len() || cur.len() != w * h * 3 {
        return None;
    }
    let (cols, rows) = (w / CELL, h.div_ceil(CELL));
    let row_bytes = CELL * 3;
    let changed = |r: usize, c: usize| {
        (r * CELL..((r + 1) * CELL).min(h)).any(|y| {
            let at = (y * w + c * CELL) * 3;
            prev[at..at + row_bytes] != cur[at..at + row_bytes]
        })
    };

    // runs per cell row, grown down while next row has same run
    let mut open: Vec<(usize, usize, usize, usize)> = Vec::new(); // c0, c1, r0, r1 (exclusive)
    let mut done: Vec<(usize, usize, usize, usize)> = Vec::new();
    for r in 0..rows {
        let mut runs = Vec::new();
        let mut c = 0;
        while c < cols {
            if changed(r, c) {
                let c0 = c;
                while c < cols && changed(r, c) {
                    c += 1;
                }
                runs.push((c0, c));
            } else {
                c += 1;
            }
        }
        let mut next = Vec::new();
        for (c0, c1) in runs {
            match open.iter().position(|o| o.0 == c0 && o.1 == c1) {
                Some(i) => {
                    let mut o = open.swap_remove(i);
                    o.3 = r + 1;
                    next.push(o);
                }
                None => next.push((c0, c1, r, r + 1)),
            }
        }
        done.append(&mut open);
        open = next;
    }
    done.append(&mut open);

    let px = |v: usize| (v * CELL) as u16;
    let mut rects: Vec<Rect> =
        done.iter().map(|&(c0, c1, r0, r1)| Rect { x: px(c0), y: px(r0), w: px(c1 - c0), h: (r1 * CELL).min(h) as u16 - px(r0) }).collect();
    if rects.len() > NOISE_RECTS {
        return None;
    }
    // ponytail: greedy o(n^3) merge, fine at <=64 parts; smarter packing if tiles ever matter more
    while rects.len() > MAX_RECTS {
        let mut best = (0, 1, u32::MAX);
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                let waste = rect_area(&union(&rects[i], &rects[j])).saturating_sub(rect_area(&rects[i]) + rect_area(&rects[j]));
                if waste < best.2 {
                    best = (i, j, waste);
                }
            }
        }
        let merged = union(&rects[best.0], &rects[best.1]);
        rects.swap_remove(best.1);
        rects[best.0] = merged;
    }
    if rects.iter().map(rect_area).sum::<u32>() as f32 > MAX_PARTIAL_AREA * (w * h) as f32 {
        return None;
    }
    Some(rects.iter().flat_map(|r| split_tile(r, tile)).collect())
}

// pixel count of rect
fn rect_area(r: &Rect) -> u32 {
    r.w as u32 * r.h as u32
}

// smallest rect covering both
fn union(a: &Rect, b: &Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y }
}

// cut rect into tiles no bigger than tile limit, from its origin like windows
fn split_tile(r: &Rect, (max_w, max_h): (u16, u16)) -> Vec<Rect> {
    let mut out = Vec::new();
    let mut y = r.y;
    while y < r.y + r.h {
        let h = max_h.min(r.y + r.h - y);
        let mut x = r.x;
        while x < r.x + r.w {
            let w = max_w.min(r.x + r.w - x);
            out.push(Rect { x, y, w, h });
            x += w;
        }
        y += h;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{STREAM_H, STREAM_W};

    fn blank() -> Vec<u8> {
        vec![0u8; (STREAM_W * STREAM_H * 3) as usize]
    }

    fn paint(buf: &mut [u8], x: usize, y: usize, w: usize, h: usize) {
        for yy in y..y + h {
            for xx in x..x + w {
                buf[(yy * STREAM_W as usize + xx) * 3] = 200;
            }
        }
    }

    // same frame, nothing to send
    #[test]
    fn no_change_is_empty() {
        assert_eq!(dirty_rects(&blank(), &blank(), MAX_TILE), Some(vec![]));
    }

    // small change snaps out to 32px cells
    #[test]
    fn small_change_snaps_to_cells() {
        let mut cur = blank();
        paint(&mut cur, 40, 70, 10, 3);
        assert_eq!(dirty_rects(&blank(), &cur, MAX_TILE), Some(vec![Rect { x: 32, y: 64, w: 32, h: 32 }]));
    }

    // two far spots stay two parts
    #[test]
    fn two_spots_two_parts() {
        let mut cur = blank();
        paint(&mut cur, 0, 0, 5, 5);
        paint(&mut cur, 1000, 680, 5, 5);
        let r = dirty_rects(&blank(), &cur, MAX_TILE).unwrap();
        assert_eq!(r.len(), 2);
        assert!(r.contains(&Rect { x: 992, y: 672, w: 32, h: 32 }));
    }

    // tall same-width runs merge into one part
    #[test]
    fn column_merges() {
        let mut cur = blank();
        paint(&mut cur, 100, 100, 50, 200);
        assert_eq!(dirty_rects(&blank(), &cur, MAX_TILE), Some(vec![Rect { x: 96, y: 96, w: 64, h: 224 }]));
    }

    // big change means whole frame
    #[test]
    fn big_change_is_full() {
        let mut cur = blank();
        paint(&mut cur, 0, 0, 1024, 600);
        assert_eq!(dirty_rects(&blank(), &cur, MAX_TILE), None);
    }

    // many spots merge down to few parts that still cover every spot
    #[test]
    fn many_spots_merge() {
        let mut cur = blank();
        for i in 0..10 {
            paint(&mut cur, i * 64, 300, 4, 4);
        }
        let r = dirty_rects(&blank(), &cur, MAX_TILE).unwrap();
        assert_eq!(r.len(), MAX_RECTS);
        assert!((0..10).all(|i| r.iter().any(|p| p.x as usize <= i * 64 && i * 64 < (p.x + p.w) as usize && p.y == 288)));
        assert_eq!(r.iter().map(rect_area).sum::<u32>(), 12 * 32 * 32);
    }

    // far corners stay two small parts, not one giant box
    #[test]
    fn corners_stay_small() {
        let mut cur = blank();
        for i in 0..6 {
            paint(&mut cur, 10 + i * 64, 10, 4, 4);
            paint(&mut cur, 1000 - i * 64, 740, 4, 4);
        }
        let r = dirty_rects(&blank(), &cur, MAX_TILE).unwrap();
        assert!(r.iter().map(rect_area).sum::<u32>() < 20 * 32 * 32, "{r:?}");
    }

    // screen full of noise sends whole frame
    #[test]
    fn noise_is_full() {
        let mut cur = blank();
        for r in 0..24 {
            for c in (0..32).step_by(2) {
                paint(&mut cur, c * 32, r * 32, 2, 2);
            }
        }
        assert_eq!(dirty_rects(&blank(), &cur, MAX_TILE), None);
    }

    // wide part cut at windows tile limits, all 16-aligned
    #[test]
    fn split_at_limits() {
        let parts = split_tile(&Rect { x: 0, y: 0, w: 1024, h: 480 }, MAX_TILE);
        assert_eq!(parts.len(), 4);
        assert!(parts.iter().all(|p| p.w <= 624 && p.h <= 416 && p.x % 16 == 0 && p.w % 16 == 0));
        assert_eq!(parts.iter().map(|p| p.w as u32 * p.h as u32).sum::<u32>(), 1024 * 480);
    }

    // wrong size input never panics
    #[test]
    fn bad_size_is_full() {
        assert_eq!(dirty_rects(&[0; 10], &[0; 10], MAX_TILE), None);
    }

    // whole frame cut at default limit = windows' four keyframe tiles, byte for byte layout
    #[test]
    fn whole_frame_matches_windows_tiles() {
        let t = |x, y, w, h| Rect { x, y, w, h };
        assert_eq!(
            split_tile(&t(0, 0, 1024, 768), MAX_TILE),
            vec![t(0, 0, 624, 416), t(624, 0, 400, 416), t(0, 416, 624, 352), t(624, 416, 400, 352)]
        );
    }

    // projector limit only shrinks tiles, stays 16-aligned; unknown = windows size
    #[test]
    fn tile_limit_obeys_projector() {
        assert_eq!(tile_limit(None), MAX_TILE);
        assert_eq!(tile_limit(Some((656, 416))), MAX_TILE);
        assert_eq!(tile_limit(Some((500, 300))), (496, 288));
        assert_eq!(tile_limit(Some((0, 0))), (16, 16));
        let parts = split_tile(&Rect { x: 0, y: 0, w: 1024, h: 768 }, tile_limit(Some((500, 300))));
        assert!(parts.iter().all(|p| p.w <= 496 && p.h <= 288));
        assert_eq!(parts.iter().map(|p| p.w as u32 * p.h as u32).sum::<u32>(), 1024 * 768);
    }
}
