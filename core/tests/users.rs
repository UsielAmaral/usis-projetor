// who else is on the projector: real x39 message layout, and the join-read-leave exchange on localhost

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use libremp_core::session::{CastError, FailKind};
use libremp_core::users::{computer_name, connected_to, in_use, join, name_at, parse_users, who, Presence, User};

const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;
// tests with a server share fixed port 3620: one at a time
static PORT: Mutex<()> = Mutex::new(());

// 0x010E payload from an epson x39 with one pc casting and us connected (names and addresses replaced)
const USERS_010E: &str = concat!(
    "0001000005000000000000000000000000000000000000000000000000000000000000000000000000000000000000008a01000007000000",
    "520000000100000005000000460000000200000004000000c0a858030c000000040000000100000001000000120000004e004f0054004500",
    "42004f004f004b0031000b00000004000000010000001c00000000000000080000008e000000040000000500000046000000020000000400",
    "0000c0a858030c000000040000000100000001000000120000004e004f005400450042004f004f004b0031000b0000000400000001010000",
    "1c00000000000000000000000c000000020000000400000002000000000000000c000000020000000400000003000000000000000c000000",
    "02000000040000000400000006000000920000000200000005000000460000000200000004000000c0a858030c0000000400000001000000",
    "01000000120000004e004f005400450042004f004f004b0031000b00000004000000000000001c0000000000000005000000380000000200",
    "000004000000c0a858020c00000004000000020000000100000004000000500043000b00000004000000000000001c00000000000000",
);

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn eemp(cmd: u32, payload: &[u8]) -> Vec<u8> {
    let mut m = b"EEMP0100\x7f\0\0\x01".to_vec();
    m.extend(cmd.to_le_bytes());
    m.extend((payload.len() as u32).to_le_bytes());
    m.extend(payload);
    m
}

// commands of whole client messages
fn cmds(b: &[u8]) -> Vec<u32> {
    let (mut at, mut out) = (0, Vec::new());
    while at + 20 <= b.len() {
        let n = u32::from_le_bytes(b[at + 16..at + 20].try_into().unwrap()) as usize;
        if at + 20 + n > b.len() {
            break;
        }
        out.push(u32::from_le_bytes(b[at + 12..at + 16].try_into().unwrap()));
        at += 20 + n;
    }
    out
}

// read till client sent cmd; give back all commands seen
fn wait_cmd(s: &mut TcpStream, seen: &mut Vec<u8>, cmd: u32) -> Vec<u32> {
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut buf = [0u8; 4096];
    while !cmds(seen).contains(&cmd) {
        let n = s.read(&mut buf).unwrap();
        assert!(n > 0, "client left before {cmd:#x}");
        seen.extend(&buf[..n]);
    }
    cmds(seen)
}

fn register(l: &TcpListener, busy: bool) {
    let (mut s, _) = l.accept().unwrap();
    wait_cmd(&mut s, &mut Vec::new(), 0x0002);
    let mut info = vec![1, busy as u8, 0, 0];
    info.extend(b"MOCKPROJ");
    info.resize(48, 0);
    info.extend([2, 0, 0, 0, 0, 1]);
    info.resize(if busy { 176 } else { 74 }, 0);
    s.write_all(&eemp(0x0003, &info)).unwrap();
    s.write_all(&eemp(0x0015, &[2, 0, 0, 0, 0, 1])).unwrap();
}

#[test]
fn reads_real_user_list() {
    let users = parse_users(&unhex(USERS_010E)).unwrap();
    assert_eq!(
        users,
        [
            User { name: "NOTEBOOK1".into(), ip: Ipv4Addr::new(192, 168, 88, 3), number: 1, on_screen: true },
            User { name: "PC".into(), ip: Ipv4Addr::new(192, 168, 88, 2), number: 2, on_screen: false },
        ]
    );
}

// same x39 after the other pc took the whole screen while we were still sending: we stay in record 8, not active
const TAKEN_010E: &str = concat!(
    "000100000b00000000000000000000000000000000000000000000000000000000000000000000000000000000000000ce01000007000000",
    "520000000100000005000000460000000200000004000000c0a858030c000000040000000100000001000000120000004e004f0054004500",
    "42004f004f004b0031000b00000004000000010000001c0000000000000008000000c6000000040000000500000044000000020000000400",
    "0000c0a858020c000000040000000200000001000000100000004e004f005400450042004f004f004b000b00000004000000000100001c00",
    "00000000000005000000460000000200000004000000c0a858030c000000040000000100000001000000120000004e004f00540045004200",
    "4f004f004b0031000b00000004000000000100001c00000000000000000000000c000000020000000400000003000000000000000c000000",
    "020000000400000004000000060000009e0000000200000005000000460000000200000004000000c0a858030c0000000400000001000000",
    "01000000120000004e004f005400450042004f004f004b0031000b00000004000000000000001c0000000000000005000000440000000200",
    "000004000000c0a858020c000000040000000200000001000000100000004e004f005400450042004f004f004b000b000000040000000000",
    "00001c00000000000000",
);

#[test]
fn who_lost_the_screen_is_not_on_it() {
    let users = parse_users(&unhex(TAKEN_010E)).unwrap();
    let seen: Vec<_> = users.iter().map(|u| (u.name.as_str(), u.on_screen)).collect();
    assert_eq!(seen, [("NOTEBOOK1", true), ("NOTEBOOK", false)]);
}

// cut or empty messages must not panic
#[test]
fn broken_list_is_no_list() {
    let p = unhex(USERS_010E);
    for n in 0..p.len() {
        let _ = parse_users(&p[..n]);
    }
    assert_eq!(parse_users(&[]), None);
}

// own cast must not read as another computer. rows from /proc/net/tcp, little-endian address
#[cfg(target_endian = "little")]
#[test]
fn knows_own_connection() {
    let table = concat!(
        "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n",
        "   0: 0258A8C0:D470 0158A8C0:0E25 01 00000000:00000000 00:00000000 00000000  1000        0 1 1\n",
        "   1: 0258A8C0:D471 0958A8C0:0E25 06 00000000:00000000 00:00000000 00000000  1000        0 2 1\n",
    );
    assert!(connected_to(table, Ipv4Addr::new(192, 168, 88, 1), 3621));
    assert!(!connected_to(table, Ipv4Addr::new(192, 168, 88, 1), 3620), "other port");
    assert!(!connected_to(table, Ipv4Addr::new(192, 168, 88, 9), 3621), "closed one");
    assert!(!connected_to("", LOCAL, 3621));
}

#[test]
fn asks_without_taking_the_screen() {
    let _one = PORT.lock().unwrap_or_else(|p| p.into_inner());
    let l = TcpListener::bind((LOCAL, 3620)).expect("port 3620 free");
    let server = thread::spawn(move || {
        register(&l, false); // in_use: free
        register(&l, false); // who: free, no login follows
        register(&l, true); // in_use: busy
        for refuse in [false, true] {
            register(&l, true);
            let (mut s, _) = l.accept().unwrap();
            let mut seen = Vec::new();
            wait_cmd(&mut s, &mut seen, 0x0101);
            let mut reply = [0u8; 40];
            reply[30] = refuse as u8;
            s.write_all(&eemp(0x0102, &reply)).unwrap();
            if !refuse {
                s.write_all(&eemp(0x010E, &unhex(USERS_010E))).unwrap();
            }
            assert_eq!(wait_cmd(&mut s, &mut seen, 0x0104), [0x0101, 0x0104], "only login and goodbye");
            s.write_all(&eemp(0x0105, &[])).unwrap();
        }
    });
    assert!(!in_use(LOCAL).unwrap());
    assert_eq!(who(LOCAL, None).unwrap(), Presence::default());
    assert!(in_use(LOCAL).unwrap());
    let p = who(LOCAL, None).unwrap();
    assert!(p.in_use);
    assert_eq!(p.users.iter().map(|u| u.name.as_str()).collect::<Vec<_>>(), ["NOTEBOOK1", "PC"]);
    // refused (keyword): busy, names unknown
    assert_eq!(who(LOCAL, None).unwrap(), Presence { in_use: true, users: vec![] });
    server.join().unwrap();
}

// search by control port: projector tells its name with no login; a closed port is no projector
#[test]
fn names_projector_that_is_silent_on_udp() {
    let _one = PORT.lock().unwrap_or_else(|p| p.into_inner());
    assert_eq!(name_at(LOCAL), None);
    let l = TcpListener::bind((LOCAL, 3620)).expect("port 3620 free");
    let server = thread::spawn(move || register(&l, false));
    assert_eq!(name_at(LOCAL).as_deref(), Some("MOCKPROJ"));
    server.join().unwrap();
}

// x39 with one pc connected and nothing on screen: record 7 with an empty place, no record 8
const IDLE_010E: &str = concat!(
    "0001000001000000000000000000000000000000000000000000000000000000000000000000000000000000000000006c00000007000000",
    "1800000001000000000000000c00000002000000040000000100000006000000440000000100000005000000380000000200000004000000",
    "c0a858020c00000004000000010000000100000004000000500043000b00000004000000000000001c00000000000000",
);

fn stay(ip: Ipv4Addr, keep: &dyn Fn() -> bool, on_list: &mut dyn FnMut(&str, Ipv4Addr, &[User])) -> Result<(), CastError> {
    let mut j = join(ip, None)?;
    j.wait(keep, on_list)?;
    j.leave();
    Ok(())
}

// connected, showing nothing: list follows changes, 0x000A keeps us in, 0x0108 never sent
#[test]
fn stays_without_showing() {
    let _one = PORT.lock().unwrap_or_else(|p| p.into_inner());
    let l = TcpListener::bind((LOCAL, 3620)).expect("port 3620 free");
    let running = AtomicBool::new(true);
    thread::scope(|t| {
        let flag = &running;
        let server = t.spawn(move || {
            let login = |reply: u8| {
                register(&l, false);
                let (mut s, _) = l.accept().unwrap();
                let mut seen = Vec::new();
                wait_cmd(&mut s, &mut seen, 0x0101);
                let mut p = [0u8; 40];
                p[30] = reply;
                s.write_all(&eemp(0x0102, &p)).unwrap();
                (s, seen)
            };
            // stays till told to stop
            let (mut s, mut seen) = login(0);
            let name: Vec<u8> = computer_name().encode_utf16().flat_map(u16::to_le_bytes).collect();
            assert!(seen.windows(name.len()).any(|w| w == name), "login says our real name");
            for list in [IDLE_010E, IDLE_010E, USERS_010E] {
                s.write_all(&eemp(0x010E, &unhex(list))).unwrap();
            }
            wait_cmd(&mut s, &mut seen, 0x000A);
            flag.store(false, Ordering::Relaxed);
            assert_eq!(wait_cmd(&mut s, &mut seen, 0x0104), [0x0101, 0x000A, 0x0104]);
            s.write_all(&eemp(0x0105, &[])).unwrap();
            // refused, then dropped after login
            flag.store(true, Ordering::Relaxed);
            drop(login(1));
            drop(login(0));
        });
        let mut lists: Vec<Vec<User>> = Vec::new();
        assert_eq!(stay(LOCAL, &|| running.load(Ordering::Relaxed), &mut |name, me, u| { assert_eq!((name, me), ("MOCKPROJ", LOCAL)); lists.push(u.to_vec()) }), Ok(()));
        assert_eq!(lists.len(), 2, "same list is told once: {lists:?}");
        assert!(lists[0].len() == 1 && !lists[0][0].on_screen);
        assert!(lists[1].len() == 2 && lists[1][0].on_screen);
        while !running.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(stay(LOCAL, &|| running.load(Ordering::Relaxed), &mut |_, _, _| {}).unwrap_err().kind, FailKind::Rejected);
        assert_eq!(stay(LOCAL, &|| running.load(Ordering::Relaxed), &mut |_, _, _| {}).unwrap_err().kind, FailKind::Unreachable);
        server.join().unwrap();
    });
}
