#![allow(deprecated)] // ring's provider, as in phone_send.rs

use super::*;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};

/// The phone's rule: only the certificate named by the QR code.
#[derive(Debug)]
struct Pinned(String);

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(&self, cert: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        if hex(&Sha256::digest(cert)) == self.0 {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General("another PC".into()))
        }
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &rustls::DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &rustls::crypto::ring::default_provider().signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &rustls::DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &rustls::crypto::ring::default_provider().signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        rustls::crypto::ring::default_provider().signature_verification_algorithms.supported_schemes()
    }
}

fn get(port: u16, fingerprint: &str, secret: &str, path: &str) -> std::io::Result<(String, Vec<u8>)> {
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pinned(fingerprint.into())))
        .with_no_client_auth();
    let conn = rustls::ClientConnection::new(Arc::new(config), ServerName::try_from("ie-recomp").unwrap()).unwrap();
    let mut tls = rustls::StreamOwned::new(conn, TcpStream::connect(("127.0.0.1", port))?);
    write!(tls, "GET {path} HTTP/1.1\r\nHost: x\r\nX-IE-Recomp-Code: {secret}\r\n\r\n")?;
    let mut all = Vec::new();
    tls.read_to_end(&mut all)?;
    let end = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&all[..end]).into_owned();
    Ok((head.lines().next().unwrap().to_string(), all[end + 4..].to_vec()))
}

struct Case {
    offer: Offer,
    events: Arc<Mutex<Vec<Event>>>,
    data: Vec<u8>,
    dir: PathBuf,
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Case {
    fn new(name: &str) -> Case {
        let dir = std::env::temp_dir().join(format!("ie-phone-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let data: Vec<u8> = (0..700_001u32).map(|i| (i * 31 % 251) as u8).collect();
        std::fs::write(dir.join("ie1.iemod"), &data).unwrap();
        let item = Item { file: "ie1.iemod".into(), title: "Inazuma Eleven".into(), subtitle: String::new(), size: data.len() as u64, engine_version: "0.1.64".into(), game_code: "YEEF".into(), signer: String::new(), path: dir.join("ie1.iemod") };
        let events = Arc::new(Mutex::new(Vec::new()));
        let log = events.clone();
        let offer = Offer::open_on(vec![item], &[Ipv4Addr::LOCALHOST], Ipv4Addr::LOCALHOST, Arc::new(move |e| log.lock().unwrap().push(e))).unwrap();
        Case { offer, events, data, dir }
    }
    fn parts(&self) -> (String, String) {
        let p: Vec<&str> = self.offer.code.split(':').collect();
        assert_eq!((p.len(), p[0], p[1], p[2], p[3]), (6, "IERECOMP", "1", self.offer.port.to_string().as_str(), "127.0.0.1"));
        (p[4].into(), p[5].into())
    }
}

#[test]
fn a_phone_lists_and_downloads() {
    let c = Case::new("ok");
    let (fp, secret) = c.parts();
    let (status, body) = get(c.offer.port, &fp, &secret, "/modules").unwrap();
    assert_eq!(status, "HTTP/1.1 200 OK");
    let list: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(list["modules"][0]["file"], "ie1.iemod");
    assert_eq!(list["modules"][0]["size"], c.data.len());
    assert!(list["modules"][0].get("path").is_none(), "the PC's folders stay on the PC");
    let (status, body) = get(c.offer.port, &fp, &secret, "/modules/ie1.iemod").unwrap();
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(body == c.data);
    assert_eq!(get(c.offer.port, &fp, &secret, "/installed/ie1.iemod").unwrap().0, "HTTP/1.1 200 OK");
    std::thread::sleep(Duration::from_millis(100));
    let events = c.events.lock().unwrap();
    assert_eq!(events.first(), Some(&Event::Connected));
    assert_eq!(events.iter().filter(|e| **e == Event::Connected).count(), 1);
    assert!(events.contains(&Event::Sent { file: "ie1.iemod".into() }));
    assert_eq!(events.last(), Some(&Event::Installed { file: "ie1.iemod".into() }));
}

#[test]
fn nothing_without_the_code() {
    let c = Case::new("code");
    let (fp, secret) = c.parts();
    for wrong in ["", "00", &"0".repeat(32), &format!("{secret}0")] {
        let (status, body) = get(c.offer.port, &fp, wrong, "/modules/ie1.iemod").unwrap();
        assert_eq!((status.as_str(), body.len()), ("HTTP/1.1 403 Forbidden", 0), "{wrong}");
    }
    assert!(c.events.lock().unwrap().is_empty());
    for path in ["/modules/../ie1.iemod", "/modules/ie2.iemod", "/modules/", "/installed/x", "/", "/etc/passwd"] {
        assert_eq!(get(c.offer.port, &fp, &secret, path).unwrap().0, "HTTP/1.1 404 Not Found", "{path}");
    }
    // Another certificate than the code's: the phone does not go on.
    assert!(get(c.offer.port, &"0".repeat(64), &secret, "/modules").is_err());
}

#[test]
fn one_phone_only() {
    let c = Case::new("one");
    let (_, secret) = c.parts();
    let request = Request { path: "/modules".into(), secret };
    let ip = |n| IpAddr::V4(Ipv4Addr::new(192, 168, 1, n));
    assert!(allowed(&c.offer.shared, &request, ip(20)));
    assert!(!allowed(&c.offer.shared, &request, ip(21)));
    assert!(allowed(&c.offer.shared, &request, ip(20)));
}

#[test]
fn a_crowd_does_not_shut_the_phone_out() {
    let c = Case::new("crowd");
    let ip = |n| IpAddr::V4(Ipv4Addr::new(192, 168, 1, n));
    let s = &c.offer.shared;
    assert!(s.enter(ip(66)) && s.enter(ip(66)) && !s.enter(ip(66)), "two places for one address");
    assert!(s.enter(ip(20)));
    s.leave(ip(66));
    assert!(s.enter(ip(66)));
    // The phone is known: nobody else comes in any more.
    *lock(&s.phone) = Some(ip(20));
    s.leave(ip(66));
    assert!(!s.enter(ip(66)) && s.enter(ip(20)));
}

/// One byte now and then does not keep a connection open (each byte restarts a socket's timeout).
#[test]
fn a_slow_talker_is_cut() {
    let (mut near, far) = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        (near, listener.accept().unwrap().0)
    };
    let start = Instant::now();
    let mut timed = Timed { stream: far, end: start + Duration::from_millis(300) };
    std::thread::spawn(move || while near.write_all(b"x").is_ok() { std::thread::sleep(Duration::from_millis(50)) });
    let mut all = Vec::new();
    assert!(timed.read_to_end(&mut all).is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn time_goes_on_while_a_phone_is_served() {
    let c = Case::new("time");
    let (fp, secret) = c.parts();
    *lock(&c.offer.shared.until) = Instant::now() + Duration::from_millis(400);
    get(c.offer.port, &fp, &secret, "/modules").unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert!(!c.offer.over());
    *lock(&c.offer.shared.until) = Instant::now();
    assert!(c.offer.over());
}

#[cfg(target_os = "linux")]
#[test]
fn every_address_of_a_linux_pc() {
    let table = "Main:\n  +-- 0.0.0.0/0 3 0 5\n     |-- 0.0.0.0\n        /0 universe UNICAST\nLocal:\n        |-- 10.8.0.2\n           /32 host LOCAL\n        |-- 192.168.1.0\n           /24 link UNICAST\n        |-- 192.168.1.20\n           /32 host LOCAL\n        |-- 192.168.1.255\n           /32 link BROADCAST\n";
    assert_eq!(linux_addresses(table), [Ipv4Addr::new(192, 168, 1, 20), Ipv4Addr::new(10, 8, 0, 2)]);
}

#[test]
fn closed_when_dropped() {
    let c = Case::new("closed");
    let (fp, secret) = c.parts();
    let port = c.offer.port;
    drop(c);
    std::thread::sleep(Duration::from_millis(300));
    assert!(get(port, &fp, &secret, "/modules").is_err());
}

#[test]
fn a_code_a_camera_reads() {
    let c = Case::new("qr");
    assert!(c.offer.code.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase() || b":+.".contains(&b)));
    assert!(c.offer.text().unwrap().starts_with("████"), "the margin is light on a dark console");
    assert!(c.offer.svg().unwrap().contains("<svg"));
    // Four addresses at most still make a code of a readable size (version 10: 57 modules a side).
    let long = format!("IERECOMP:1:65535:{}:{}:{}", ["192.168.100.100"; 4].join("+"), "F".repeat(64), "F".repeat(32));
    assert!(qrcode::QrCode::new(long.as_bytes()).unwrap().width() <= 57);
}

#[test]
fn nothing_to_send() {
    assert!(Offer::open_on(Vec::new(), &[Ipv4Addr::LOCALHOST], Ipv4Addr::LOCALHOST, Arc::new(|_| {})).is_err());
    assert!(modules(Path::new("/nowhere"), None).is_empty());
}
