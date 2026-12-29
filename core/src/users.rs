//! Is somebody else on the projector, and who. Never touches the picture: no 0x0108, no video channels.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::protocol::{
    auth_payload, eemp_header, fill, open, parse_registration_response, registration_payload, EempBuf, ProjectorIdentity, CMD_AUTH_OK,
    CMD_DISCONNECT, CMD_DISCONNECT_OK, CMD_KEEPALIVE, CMD_REGISTER_INFO, CMD_REGISTER_MAC, CMD_STATUS_QUERY, KEEPALIVE_EVERY,
    PORT_CONTROL, PORT_VIDEO,
};
use crate::session::{CastError, FailKind};

// 0x0003 payload of an idle projector; a busy one appends more records
const IDLE_INFO_LEN: usize = 74;

// one computer connected to the projector
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct User {
    pub name: String,
    pub ip: Ipv4Addr,
    // projector gives each computer one
    pub number: u32,
    // its picture is on the wall now
    pub on_screen: bool,
}

// other computers on the projector. in_use with no users = busy, but projector did not say who
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Presence {
    pub in_use: bool,
    pub users: Vec<User>,
}

// 0x0003 payload says a session is running. byte 1 and extra length both seen on epson x39;
// both asked, so a model that differs in one of them reads as free, not as a false warning
fn info_in_use(p: &[u8]) -> bool {
    p.len() > IDLE_INFO_LEN && p[1] != 0
}

// u32 le type + u32 le size records; stops at first broken one
fn records(mut b: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = Vec::new();
    while b.len() >= 8 {
        let kind = u32::from_le_bytes(b[..4].try_into().unwrap());
        let n = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
        let Some(data) = b[8..].get(..n) else { break };
        out.push((kind, data));
        b = &b[8 + n..];
    }
    out
}

// user record (type 5): 2 = ip, 1 = utf-16 le name, 12 = number
fn user(data: &[u8]) -> Option<User> {
    let fields = records(data);
    let get = |k| fields.iter().find(|f| f.0 == k).map(|f| f.1);
    let ip: [u8; 4] = get(2)?.try_into().ok()?;
    let name: Vec<u16> = get(1)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let name: String = String::from_utf16_lossy(&name).chars().filter(|c| !c.is_control()).collect();
    let number = get(12).and_then(|n| n.try_into().ok()).map_or(1, u32::from_le_bytes);
    Some(User { name: name.trim().to_string(), ip: ip.into(), number, on_screen: false })
}

// 0x010E payload: 48-byte head, u32 length, records. 6 = everyone connected, 8 = the four places on screen, 7 = the whole screen;
// x39 with nothing on screen sends 7 without 8. both start with a u32 count. field 11 of a user there starts with 1 when he is
// really shown: who lost the screen but still sends stays in 8 with 0. none = no list inside
pub fn parse_users(p: &[u8]) -> Option<Vec<User>> {
    // LIBREMP_DUMP_LIST=1: raw list in the log, to learn how projector describes the screen
    if std::env::var_os("LIBREMP_DUMP_LIST").is_some_and(|v| v == "1") {
        eprintln!("[list] {}", p.iter().map(|b| format!("{b:02x}")).collect::<String>());
    }
    let all = records(p.get(52..)?);
    let list = |k| Some(records(all.iter().find(|r| r.0 == k)?.1.get(4..)?).into_iter().filter(|r| r.0 == 5).map(|r| r.1).collect::<Vec<_>>());
    let active = |d: &[u8]| records(d).iter().find(|f| f.0 == 11).is_none_or(|f| f.1.first() == Some(&1));
    let shown: Vec<User> = [7, 8].into_iter().filter_map(list).flatten().filter(|d| active(d)).filter_map(user).collect();
    let mut users: Vec<User> = list(6)?.into_iter().filter_map(user).collect();
    for u in &mut users {
        u.on_screen = shown.iter().any(|s| s.ip == u.ip);
    }
    Some(users)
}

// ask name, mac and state. no login
fn register(ip: Ipv4Addr) -> io::Result<(Ipv4Addr, ProjectorIdentity, bool)> {
    let mut s = open(ip, PORT_CONTROL)?;
    let IpAddr::V4(me) = s.local_addr()?.ip() else {
        return Err(io::Error::new(io::ErrorKind::Unsupported, "IPv6 is not supported"));
    };
    s.write_all(&registration_payload(me))?;
    let (mut ctl, mut raw, mut info) = (EempBuf::default(), Vec::new(), None);
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut last = false;
    while !last {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || !fill(&mut s, &mut ctl, left) {
            break;
        }
        for (cmd, p) in ctl.take() {
            raw.extend(eemp_header(me, cmd, p.len() as u32));
            raw.extend(&p);
            match cmd {
                CMD_REGISTER_INFO => info = Some(info_in_use(&p)),
                CMD_REGISTER_MAC => last = true,
                _ => {}
            }
        }
    }
    let in_use = info.ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "projector did not describe itself"))?;
    Ok((me, parse_registration_response(&raw), in_use))
}

// kernel tcp table (/proc/net/tcp): is there a live connection to ip on port
pub fn connected_to(table: &str, ip: Ipv4Addr, port: u16) -> bool {
    let remote = format!("{:08X}:{port:04X}", u32::from_ne_bytes(ip.octets()));
    table.lines().skip(1).any(|l| {
        let c: Vec<&str> = l.split_whitespace().take(4).collect();
        c.len() == 4 && c[2] == remote && c[3] == "01"
    })
}

// this computer is the one casting, maybe from another window of the app
fn casting_from_here(ip: Ipv4Addr) -> bool {
    std::fs::read_to_string("/proc/net/tcp").is_ok_and(|t| connected_to(&t, ip, PORT_VIDEO))
}

// true = another computer is on the projector. projector only says "busy", so our own cast is ruled out here
pub fn in_use(ip: Ipv4Addr) -> io::Result<bool> {
    register(ip).map(|r| r.2 && !casting_from_here(ip))
}

// name the projector at ip gives itself; none = no projector there. no login. for networks where udp discovery gets no answer
pub fn name_at(ip: Ipv4Addr) -> Option<String> {
    let name = register(ip).ok()?.1.name?;
    let name = String::from_utf8_lossy(&name).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string();
    (!name.is_empty()).then_some(name)
}

// who else is on the projector. free projector: no login. busy one: join for a moment, read list, leave
pub fn who(ip: Ipv4Addr, keyword: Option<&str>) -> io::Result<Presence> {
    let (me, id, in_use) = register(ip)?;
    if !in_use {
        return Ok(Presence::default());
    }
    let unknown = Presence { in_use: true, users: Vec::new() };
    let (Some(mac), Some(name)) = (id.mac, id.name) else { return Ok(unknown) };
    std::thread::sleep(Duration::from_millis(100));
    let Ok(mut s) = open(ip, PORT_CONTROL) else { return Ok(unknown) };
    let mut ctl = EempBuf::default();
    let list = s.write_all(&auth_payload(me, ip, &mac, &name, keyword, &computer_name())).ok().and_then(|_| read_list(&mut s, &mut ctl));
    leave(&mut s, &mut ctl, me);
    let Some(mut users) = list else { return Ok(unknown) };
    users.retain(|u| u.ip != me);
    Ok(Presence { in_use: !users.is_empty(), users })
}

// wait for the list after login. none = refused, closed or silent
fn read_list(s: &mut TcpStream, ctl: &mut EempBuf) -> Option<Vec<User>> {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || !fill(s, ctl, left) {
            return None;
        }
        for (cmd, p) in ctl.take() {
            match cmd {
                CMD_AUTH_OK if p.get(30).is_some_and(|&b| b != 0) => return None,
                CMD_STATUS_QUERY => {
                    if let Some(users) = parse_users(&p) {
                        return Some(users);
                    }
                }
                _ => {}
            }
        }
    }
}

// name other computers see for us
pub fn computer_name() -> String {
    let name = std::fs::read_to_string("/proc/sys/kernel/hostname").or_else(|_| std::env::var("COMPUTERNAME")).unwrap_or_default();
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(32).collect();
    if name.is_empty() { "PC".into() } else { name }
}

fn lost(e: io::Error) -> CastError {
    CastError { kind: FailKind::Unreachable, message: format!("The projector did not answer: {e}") }
}

// logged in, showing nothing
pub struct Joined {
    pub(crate) me: Ipv4Addr,
    pub(crate) ip: Ipv4Addr,
    pub(crate) id: ProjectorIdentity,
    pub(crate) s: TcpStream,
    pub(crate) ctl: EempBuf,
    pub(crate) users: Option<Vec<User>>,
}

// log in. answer and list come later, in wait
pub fn join(ip: Ipv4Addr, keyword: Option<&str>) -> Result<Joined, CastError> {
    let (me, id, _) = register(ip).map_err(lost)?;
    let (Some(mac), Some(name)) = (id.mac, id.name.clone()) else {
        return Err(lost(io::Error::new(io::ErrorKind::InvalidData, "no name or MAC reported")));
    };
    std::thread::sleep(Duration::from_millis(100));
    let mut s = open(ip, PORT_CONTROL).map_err(lost)?;
    s.write_all(&auth_payload(me, ip, &mac, &name, keyword, &computer_name())).map_err(lost)?;
    Ok(Joined { me, ip, id, s, ctl: EempBuf::default(), users: None })
}

impl Joined {
    // stay without showing anything while keep says so. on_list gets projector name, our address and everyone
    // connected, first at login and then on every change. 0x000A keeps us in: without it x39 closes after 61 s
    pub fn wait(&mut self, keep: &dyn Fn() -> bool, on_list: &mut dyn FnMut(&str, Ipv4Addr, &[User])) -> Result<(), CastError> {
        let name = String::from_utf8_lossy(self.id.name.as_deref().unwrap_or_default()).into_owned();
        self.s.set_read_timeout(Some(Duration::from_millis(200))).map_err(lost)?;
        let (start, mut beat) = (Instant::now(), Instant::now());
        let mut chunk = [0u8; 4096];
        while keep() {
            if beat.elapsed() >= KEEPALIVE_EVERY {
                self.s.write_all(&eemp_header(self.me, CMD_KEEPALIVE, 0)).map_err(lost)?;
                beat = Instant::now();
            }
            match self.s.read(&mut chunk) {
                Ok(0) => return Err(lost(io::Error::new(io::ErrorKind::ConnectionAborted, "it closed the connection"))),
                Ok(n) => self.ctl.push(&chunk[..n]),
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted) => {}
                Err(e) => return Err(lost(e)),
            }
            for (cmd, p) in self.ctl.take() {
                if cmd == CMD_AUTH_OK && p.get(30).is_some_and(|&b| b != 0) {
                    return Err(CastError { kind: FailKind::Rejected, message: "The projector refused the connection.".into() });
                }
                if cmd != CMD_STATUS_QUERY {
                    continue;
                }
                if let Some(users) = parse_users(&p).filter(|u| self.users.as_ref() != Some(u)) {
                    on_list(&name, self.me, &users);
                    self.users = Some(users);
                }
            }
            if self.users.is_none() && start.elapsed() > Duration::from_secs(8) {
                self.leave();
                return Err(lost(io::Error::new(io::ErrorKind::TimedOut, "no list of computers")));
            }
        }
        Ok(())
    }

    pub fn leave(&mut self) {
        leave(&mut self.s, &mut self.ctl, self.me);
    }
}

// goodbye, then wait for the answer so the projector frees our place
fn leave(s: &mut TcpStream, ctl: &mut EempBuf, me: Ipv4Addr) {
    if s.write_all(&eemp_header(me, CMD_DISCONNECT, 0)).is_err() {
        return;
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || !fill(s, ctl, left) || ctl.take().iter().any(|m| m.0 == CMD_DISCONNECT_OK) {
            return;
        }
    }
}
