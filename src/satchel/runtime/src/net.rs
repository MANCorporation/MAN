//! The only way out. The app has no network at all; inside the sandbox a small
//! relay listens where programs look for a proxy and passes everything to this
//! gatekeeper outside, which asks the user the first time.
use crate::broker::{Answer, Broker, What};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

const MAX_HEAD: u64 = 64 << 10;
const MAX_OPEN: usize = 256;

/// The home network, this computer and other special ranges stay closed.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let [x, y, z, _] = a.octets();
            !(a.is_private()
                || a.is_loopback()
                || a.is_link_local()
                || a.is_multicast()
                || a.is_broadcast()
                || a.is_documentation()
                || x == 0
                || x >= 240
                || (x == 100 && (64..128).contains(&y))
                || (x == 192 && y == 0 && z == 0)
                || (x == 198 && (y == 18 || y == 19)))
        }
        IpAddr::V6(a) => {
            let s = a.segments();
            // Only 2000::/3 is the internet; addresses there that carry an IPv4 one are judged by it.
            if s[0] & 0xe000 != 0x2000 {
                return a.to_ipv4_mapped().is_some_and(|v4| is_public(v4.into())) || (s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0; 4] && is_public(v4(s[6], s[7])));
            }
            match (s[0], s[1]) {
                (0x2002, _) => is_public(v4(s[1], s[2])),
                (0x2001, 0) | (0x2001, 0xdb8) => false,
                _ => true,
            }
        }
    }
}

fn v4(a: u16, b: u16) -> IpAddr {
    let ([a, b], [c, d]) = (a.to_be_bytes(), b.to_be_bytes());
    Ipv4Addr::new(a, b, c, d).into()
}

fn split_host(s: &str, port: u16) -> Option<(String, u16)> {
    let (host, rest) = match s.strip_prefix('[') {
        Some(r) => {
            let (h, r) = r.split_once(']')?;
            h.parse::<Ipv6Addr>().ok()?;
            (h, r.strip_prefix(':'))
        }
        None => match s.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (s, None),
        },
    };
    let port = rest.map_or(Some(port), |p| p.parse().ok())?;
    let fine = |c: char| c.is_ascii_alphanumeric() || "-._:".contains(c);
    (!host.is_empty() && host.len() < 254 && host.chars().all(fine) && port != 0).then(|| (host.to_ascii_lowercase(), port))
}

#[derive(Debug, PartialEq)]
pub struct Ask {
    pub host: String,
    pub port: u16,
    /// Plain http: what to send on instead of what the app wrote.
    pub head: Option<Vec<u8>>,
}

/// Understands `CONNECT host:port` and `GET http://host/…`.
pub fn parse(head: &[u8]) -> Option<Ask> {
    let text = std::str::from_utf8(head).ok()?;
    let mut lines = text.split("\r\n");
    let first: Vec<&str> = lines.next()?.split(' ').collect();
    let [method, target, version @ ("HTTP/1.1" | "HTTP/1.0")] = first[..] else { return None };
    if method == "CONNECT" {
        let (host, port) = split_host(target, 443)?;
        return Some(Ask { host, port, head: None });
    }
    let rest = target.strip_prefix("http://")?;
    let cut = rest.find(['/', '?']).unwrap_or(rest.len());
    let (host, port) = split_host(&rest[..cut], 80)?;
    let path = &rest[cut..];
    let mut out = format!("{method} {}{path} {version}\r\nHost: {}\r\nConnection: close\r\n", if path.starts_with('/') { "" } else { "/" }, &rest[..cut]);
    for l in lines.take_while(|l| !l.is_empty()) {
        let name = l.split(':').next()?.to_ascii_lowercase();
        if !matches!(name.as_str(), "host" | "connection" | "proxy-connection" | "proxy-authorization" | "keep-alive") {
            out.push_str(l);
            out.push_str("\r\n");
        }
    }
    out.push_str("\r\n");
    Some(Ask { host, port, head: Some(out.into_bytes()) })
}

fn refuse(mut s: &UnixStream, code: &str, why: &str) {
    let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: text/plain\r\nX-Satchel: {why}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{why}", why.len());
}

fn connect(host: &str, port: u16) -> Result<TcpStream, &'static str> {
    // The checked address is the one connected to; the name is not looked up again.
    let all = (host, port).to_socket_addrs().map_err(|_| "This address was not found.")?;
    let mut why = "Satchels cannot reach this computer or the home network.";
    for a in all.filter(|a| is_public(a.ip())) {
        match TcpStream::connect_timeout(&a, Duration::from_secs(10)) {
            Ok(s) => return Ok(s),
            Err(_) => why = "The server did not answer.",
        }
    }
    Err(why)
}

fn serve(broker: &Broker, client: UnixStream) {
    let _ = client.set_read_timeout(Some(Duration::from_secs(30)));
    let mut r = BufReader::new(client.try_clone().expect("socket")).take(MAX_HEAD);
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        match r.read_until(b'\n', &mut head) {
            Ok(n) if n > 0 => {}
            _ => return refuse(&client, "400 Bad Request", "Not understood."),
        }
    }
    let Some(ask) = parse(&head) else { return refuse(&client, "400 Bad Request", "Not understood.") };
    let Some(wish) = &broker.manifest.permissions.internet else {
        eprintln!("satchel: {} was refused: the app does not say it uses the internet.\n  How to fix it: add this to satchel.toml:\n    [permissions.internet]\n    reason = \"why the app needs it\"", ask.host);
        return refuse(&client, "403 Forbidden", "The app does not list the internet in satchel.toml.");
    };
    if !wish.covers(&ask.host) {
        eprintln!("satchel: {} was refused.\n  How to fix it: add it to `hosts` under [permissions.internet] in satchel.toml.", ask.host);
        return refuse(&client, "403 Forbidden", "This address is not listed in satchel.toml.");
    }
    if broker.request(What::Internet) != Answer::Allowed {
        return refuse(&client, "403 Forbidden", "The user did not allow the internet.");
    }
    let server = match connect(&ask.host, ask.port) {
        Ok(s) => s,
        Err(why) => return refuse(&client, "502 Bad Gateway", why),
    };
    let _ = client.set_read_timeout(None);
    let sent = match &ask.head {
        Some(h) => (&server).write_all(h),
        None => (&client).write_all(b"HTTP/1.1 200 OK\r\n\r\n"),
    };
    if sent.is_err() {
        return;
    }
    // What was read together with the head belongs to the server.
    let early = r.into_inner();
    let _ = (&server).write_all(early.buffer());
    let (c2, s2) = (client.try_clone().expect("socket"), server.try_clone().expect("socket"));
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut &c2, &mut &s2);
        let _ = s2.shutdown(Shutdown::Write);
    });
    let _ = std::io::copy(&mut &server, &mut &client);
    let _ = client.shutdown(Shutdown::Both);
    let _ = server.shutdown(Shutdown::Both);
}

pub fn listen(broker: Arc<Broker>, listener: UnixListener) {
    let open = Arc::new(AtomicUsize::new(0));
    for client in listener.incoming().flatten() {
        if open.fetch_add(1, Ordering::SeqCst) >= MAX_OPEN {
            open.fetch_sub(1, Ordering::SeqCst);
            refuse(&client, "503 Service Unavailable", "Too many connections at once.");
            continue;
        }
        let (broker, open) = (broker.clone(), open.clone());
        std::thread::spawn(move || {
            serve(&broker, client);
            open.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

/// Inside the sandbox: 127.0.0.1 there to the gatekeeper's socket.
pub fn relay(socket: &'static str) -> std::io::Result<u16> {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = l.local_addr()?.port();
    std::thread::spawn(move || {
        for a in l.incoming().flatten() {
            let Ok(b) = UnixStream::connect(socket) else { continue };
            let (Ok(a2), Ok(b2)) = (a.try_clone(), b.try_clone()) else { continue };
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut &a2, &mut &b2);
                let _ = b2.shutdown(Shutdown::Write);
            });
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut &b, &mut &a);
                let _ = a.shutdown(Shutdown::Both);
            });
        }
    });
    Ok(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_internet() {
        for a in ["127.0.0.1", "10.1.2.3", "192.168.50.59", "172.16.0.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "255.255.255.255", "224.0.0.1", "::1", "::", "fe80::1", "fd00::1", "::ffff:127.0.0.1", "::ffff:192.168.1.1", "2002:7f00:1::", "2002:c0a8:101::", "64:ff9b::7f00:1", "ff02::1"] {
            assert!(!is_public(a.parse().unwrap()), "{a}");
        }
        for a in ["1.1.1.1", "93.184.216.34", "2606:4700::1111", "::ffff:1.1.1.1", "64:ff9b::101:101"] {
            assert!(is_public(a.parse().unwrap()), "{a}");
        }
    }

    #[test]
    fn requests() {
        let a = parse(b"CONNECT Example.com:443 HTTP/1.1\r\nHost: other\r\n\r\n").unwrap();
        assert_eq!((a.host.as_str(), a.port, a.head), ("example.com", 443, None));
        let a = parse(b"GET http://example.com?q=1 HTTP/1.1\r\nHost: evil.test\r\nProxy-Authorization: x\r\nAccept: */*\r\n\r\n").unwrap();
        assert_eq!(a.head.unwrap(), b"GET /?q=1 HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\nAccept: */*\r\n\r\n");
        assert_eq!(parse(b"CONNECT [::1]:80 HTTP/1.1\r\n\r\n").unwrap().host, "::1");
        for bad in ["GET / HTTP/1.1\r\n\r\n", "CONNECT a@b:1 HTTP/1.1\r\n\r\n", "CONNECT :1 HTTP/1.1\r\n\r\n", "GET http://u:p@h/ HTTP/1.1\r\n\r\n", "CONNECT h:0 HTTP/1.1\r\n\r\n", "x"] {
            assert!(parse(bad.as_bytes()).is_none(), "{bad}");
        }
    }
}
