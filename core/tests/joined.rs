// connect, show, stop showing, leave: against a fake projector that keeps the list of who is on screen

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use libremp_core::capture::FrameGrabber;
use libremp_core::session::{run_joined, CastError, CastEvent, CastOptions, FailKind};
use libremp_core::users::computer_name;

const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;

fn eemp(cmd: u32, payload: &[u8]) -> Vec<u8> {
    [&b"EEMP0100\x7f\0\0\x01"[..], &cmd.to_le_bytes(), &(payload.len() as u32).to_le_bytes(), payload].concat()
}

fn rec(kind: u32, data: &[u8]) -> Vec<u8> {
    [&kind.to_le_bytes()[..], &(data.len() as u32).to_le_bytes(), data].concat()
}

// 0x010E: only us connected, as number 7, on screen or not
fn list(shown: bool) -> Vec<u8> {
    let name: Vec<u8> = computer_name().encode_utf16().flat_map(u16::to_le_bytes).collect();
    let me = rec(5, &[rec(2, &[127, 0, 0, 1]), rec(12, &7u32.to_le_bytes()), rec(1, &name)].concat());
    let one = 1u32.to_le_bytes();
    let screen = if shown { me.clone() } else { rec(0, &[]) };
    let body = [rec(7, &[&one[..], &screen].concat()), rec(6, &[&one[..], &me].concat())].concat();
    eemp(0x010E, &[&[0u8; 48][..], &(body.len() as u32).to_le_bytes(), &body].concat())
}

// another computer took the whole screen while we were sending
fn taken() -> Vec<u8> {
    let who = |ip: &[u8; 4], state: u8| rec(5, &[rec(2, ip), rec(1, b"X\0"), rec(11, &[state, 1, 0, 0])].concat());
    let (me, other) = ([127, 0, 0, 1], [10, 0, 0, 9]);
    let (one, two) = (1u32.to_le_bytes(), 2u32.to_le_bytes());
    let body = [
        rec(7, &[&one[..], &who(&other, 1)].concat()),
        rec(8, &[&two[..], &who(&me, 0), &who(&other, 0)].concat()),
        rec(6, &[&two[..], &who(&me, 0), &who(&other, 0)].concat()),
    ]
    .concat();
    eemp(0x010E, &[&[0u8; 48][..], &(body.len() as u32).to_le_bytes(), &body].concat())
}

// serves for ever; take = other computer takes the screen at our next keep-alive. log = commands after each login
fn projector(log: Arc<Mutex<Vec<Vec<u32>>>>, video: Arc<AtomicUsize>, take: Arc<AtomicBool>) {
    let control = TcpListener::bind((LOCAL, 3620)).expect("port 3620 free");
    let screen = TcpListener::bind((LOCAL, 3621)).expect("port 3621 free");
    thread::spawn(move || {
        for c in screen.incoming() {
            let (mut c, video) = (c.unwrap(), video.clone());
            thread::spawn(move || {
                let mut buf = [0u8; 65536];
                while let Ok(n @ 1..) = c.read(&mut buf) {
                    video.fetch_add(n, Relaxed);
                }
            });
        }
    });
    thread::spawn(move || {
        for c in control.incoming() {
            let (mut c, mut seen, mut buf) = (c.unwrap(), Vec::new(), [0u8; 4096]);
            while let Ok(n @ 1..) = c.read(&mut buf) {
                seen.extend_from_slice(&buf[..n]);
                while seen.len() >= 20 {
                    let word = |at: usize| u32::from_le_bytes(seen[at..at + 4].try_into().unwrap());
                    let (cmd, len) = (word(12), 20 + word(16) as usize);
                    if seen.len() < len {
                        break;
                    }
                    let msg: Vec<u8> = seen.drain(..len).collect();
                    let reply = match cmd {
                        0x0002 => {
                            let mut info = b"\x01\0\0\0MOCKPROJ".to_vec();
                            info.resize(48, 0);
                            info.extend([2, 0, 0, 0, 0, 1]);
                            [eemp(0x0003, &info), eemp(0x0015, &[2, 0, 0, 0, 0, 1])].concat()
                        }
                        0x0101 => {
                            log.lock().unwrap().push(vec![]);
                            [eemp(0x0102, &[0; 40]), list(false)].concat()
                        }
                        0x0108 => {
                            let number = rec(12, &7u32.to_le_bytes());
                            assert!(msg.windows(number.len()).any(|w| w == number), "layout uses number from the list");
                            [list(true), eemp(0x0110, &[]), eemp(0x0016, &[])].concat()
                        }
                        0x0104 => eemp(0x0105, &[]),
                        0x000A if take.swap(false, Relaxed) => taken(),
                        _ => vec![],
                    };
                    if cmd > 0x0101 {
                        log.lock().unwrap().last_mut().unwrap().push(cmd);
                    }
                    let _ = c.write_all(&reply);
                }
            }
        }
    });
}

struct Gray;
impl FrameGrabber for Gray {
    fn grab(&mut self) -> Option<Vec<u8>> {
        Some(vec![90; 1024 * 768 * 3])
    }
    fn name(&self) -> &'static str {
        "gray"
    }
}

#[test]
fn shows_and_stops_without_leaving() {
    let (log, video) = (Arc::new(Mutex::new(vec![])), Arc::new(AtomicUsize::new(0)));
    let take = Arc::new(AtomicBool::new(false));
    projector(log.clone(), video.clone(), take.clone());
    let (running, showing) = (AtomicBool::new(true), AtomicBool::new(false));
    let events = Mutex::new(Vec::new());
    // first try fails, as when user refuses to share
    let tries = AtomicUsize::new(0);
    let open = || -> Result<Box<dyn FrameGrabber>, CastError> {
        match tries.fetch_add(1, Relaxed) {
            0 => Err(CastError { kind: FailKind::Capture, message: "refused".into() }),
            _ => Ok(Box::new(Gray)),
        }
    };
    let wait = |what: &str, ok: &dyn Fn(&[CastEvent]) -> bool| {
        let start = Instant::now();
        while !ok(&events.lock().unwrap()) {
            assert!(start.elapsed() < Duration::from_secs(20), "{what}: {:?}", events.lock().unwrap());
            thread::sleep(Duration::from_millis(20));
        }
        std::mem::take(&mut *events.lock().unwrap())
    };
    // our state in the last list, and whether we send
    let last = |ev: &[CastEvent]| match ev.last() {
        Some(CastEvent::Joined { users, showing, .. }) => Some((users[0].on_screen, *showing)),
        _ => None,
    };
    thread::scope(|s| {
        let job = s.spawn(|| {
            let opts = CastOptions { projector_ip: Some(LOCAL), give_up_after: Some(1), ..Default::default() };
            run_joined(&opts, &running, &showing, &open, &|e| events.lock().unwrap().push(e))
        });
        wait("joined", &|e| last(e) == Some((false, false)));
        assert_eq!((tries.load(Relaxed), video.load(Relaxed)), (0, 0), "no monitor, no video before showing");

        showing.store(true, Relaxed);
        wait("refused", &|e| e.last() == Some(&CastEvent::ShowFailed { kind: FailKind::Capture }));
        assert!(!showing.load(Relaxed));
        assert_eq!(*log.lock().unwrap(), [Vec::<u32>::new()], "still the first login");

        showing.store(true, Relaxed);
        wait("on screen", &|e| last(e) == Some((true, true)));
        while video.load(Relaxed) < 20_000 {
            thread::sleep(Duration::from_millis(20));
        }
        showing.store(false, Relaxed);
        wait("joined again", &|e| last(e) == Some((false, false)));

        showing.store(true, Relaxed);
        wait("on screen again", &|e| last(e) == Some((true, true)));
        take.store(true, Relaxed);
        let ev = wait("gave way and joined", &|e| e.len() > 1 && last(e) == Some((false, false)));
        assert!(!showing.load(Relaxed), "does not take the screen back");
        assert!(!ev.iter().any(|e| matches!(e, CastEvent::Reconnecting { .. })), "{ev:?}");

        running.store(false, Relaxed);
        assert_eq!(job.join().unwrap(), Ok(()));
    });
    assert_eq!(*log.lock().unwrap(), [vec![0x0108, 0x0104], vec![0x0108, 0x0104], vec![0x0104]], "showing starts in the same login, one 0x0108 each");
}
