//! Against a plain-HTTP server on 127.0.0.1, which only
//! [`Schemes::LoopbackHttp`] may reach. Every other address must be HTTPS.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use parking_lot::Mutex;
use semver::Version;

use super::HttpTransport;
use super::redirect::{self, Schemes};
use crate::consts::DOWNLOAD_TIMEOUT;
use crate::error::{NetworkError, UpdateError};
use crate::transport::Transport;

/// What the server sends for a path.
#[derive(Clone)]
enum Reply {
    Ok(&'static str),
    Status(u16),
    Redirect(String),
    /// Sends the head and part of the body, then stalls with the
    /// connection open.
    Stall,
}

/// Serves `route(path)` on a loopback port; counts requests and keeps the
/// last request's head.
struct Server {
    base:     String,
    requests: Arc<AtomicUsize>,
    last:     Arc<Mutex<String>>,
}

impl Server {
    fn start(route: impl Fn(&str) -> Reply + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let requests = Arc::new(AtomicUsize::new(0));
        let last = Arc::new(Mutex::new(String::new()));
        let (counter, head) = (Arc::clone(&requests), Arc::clone(&last));
        // Detached: it lives until the test process exits.
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                counter.fetch_add(1, Ordering::SeqCst);
                serve(stream, &route, &head);
            }
        });
        Self { base,
               requests,
               last }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    fn requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }
}

fn serve(stream: TcpStream, route: &impl Fn(&str) -> Reply, last: &Mutex<String>) {
    let mut reader = BufReader::new(stream);
    let mut request = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        request.push_str(&line);
    }
    let path = request.split_whitespace().nth(1).unwrap_or("/").to_owned();
    *last.lock() = request;
    let reply = route(&path);
    let stall = matches!(reply, Reply::Stall);
    let response = match reply {
        Reply::Ok(body) => {
            format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len())
        }
        Reply::Status(code) => {
            format!("HTTP/1.1 {code} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        }
        Reply::Stall => {
            "HTTP/1.1 200 OK\r\nContent-Length: 1000\r\nConnection: close\r\n\r\npartial".to_owned()
        }
        Reply::Redirect(location) => {
            format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        }
    };
    let mut stream = reader.into_inner();
    stream.write_all(response.as_bytes())
          .expect("write response");
    if stall {
        // Hold the socket open with the body unfinished.
        std::thread::sleep(STALL);
    }
}

fn transport() -> HttpTransport {
    HttpTransport::build(&Version::new(1, 47, 0),
                         Schemes::LoopbackHttp,
                         DOWNLOAD_TIMEOUT)
}

fn read(body: crate::transport::Body) -> String {
    let mut text = String::new();
    let mut body = body;
    body.read_to_string(&mut text).expect("read body");
    text
}

#[test]
fn success_returns_the_body_and_sends_only_the_user_agent() {
    let server = Server::start(|_| Reply::Ok("manifest"));

    let body = transport().open(&server.url("/latest.json"))
                          .expect("ok")
                          .expect("found");

    assert_eq!(read(body), "manifest");
    let request = server.last.lock().to_lowercase();
    assert!(request.contains("user-agent: knot/1.47.0\r\n"), "{request}");
    assert!(!request.contains("cookie"), "{request}");
    assert!(!request.contains("authorization"), "{request}");
}

#[test]
fn not_found_is_none() {
    let server = Server::start(|_| Reply::Status(404));

    assert!(transport().open(&server.url("/latest.json"))
                       .expect("ok")
                       .is_none());
}

#[test]
fn not_found_after_a_redirect_is_none() {
    let server = Server::start(|path| {
        if path == "/latest" {
            Reply::Redirect("/download/latest.json".to_owned())
        }
        else {
            Reply::Status(404)
        }
    });

    assert!(transport().open(&server.url("/latest"))
                       .expect("ok")
                       .is_none());
    assert_eq!(server.requests(), 2);
}

#[test]
fn other_status_is_a_network_error() {
    let server = Server::start(|_| Reply::Status(500));

    assert!(matches!(transport().open(&server.url("/latest.json")),
                     Err(UpdateError::Network(NetworkError::Status(500)))));
}

#[test]
fn absolute_path_redirect_is_followed() {
    let server = Server::start(|path| match path {
        "/start" => Reply::Redirect("/end".to_owned()),
        _ => Reply::Ok("arrived"),
    });

    let body = transport().open(&server.url("/start"))
                          .expect("ok")
                          .expect("found");

    assert_eq!(read(body), "arrived");
}

#[test]
fn plain_http_redirect_hop_is_refused_before_it_is_requested() {
    let server = Server::start(|_| Reply::Redirect("http://example.invalid/asset".to_owned()));

    assert!(matches!(transport().open(&server.url("/latest.json")),
                     Err(UpdateError::Network(NetworkError::InsecureUrl(_)))));
    assert_eq!(server.requests(), 1);
}

#[test]
fn more_than_five_redirects_fail() {
    let server = Server::start(|path| {
        let hop: u32 = path.trim_start_matches("/hop/").parse().unwrap_or(0);
        Reply::Redirect(format!("/hop/{}", hop + 1))
    });

    assert!(matches!(transport().open(&server.url("/hop/0")),
                     Err(UpdateError::Network(NetworkError::TooManyRedirects))));
    // The first request and five followed hops.
    assert_eq!(server.requests(), 6);
}

#[test]
fn five_redirects_are_followed() {
    let server = Server::start(|path| {
        let hop: u32 = path.trim_start_matches("/hop/").parse().unwrap_or(0);
        if hop < 5 {
            Reply::Redirect(format!("/hop/{}", hop + 1))
        }
        else {
            Reply::Ok("arrived")
        }
    });

    let body = transport().open(&server.url("/hop/0"))
                          .expect("ok")
                          .expect("found");

    assert_eq!(read(body), "arrived");
}

#[test]
fn redirect_without_location_fails() {
    let server = Server::start(|_| Reply::Redirect(String::new()));

    assert!(matches!(transport().open(&server.url("/latest.json")),
                     Err(UpdateError::Network(NetworkError::BadRedirect))));
}

#[test]
fn the_real_transport_refuses_plain_http_even_on_loopback() {
    let server = Server::start(|_| Reply::Ok("manifest"));
    for transport in [HttpTransport::feed(&Version::new(1, 47, 0)),
                      HttpTransport::download(&Version::new(1, 47, 0))]
    {
        assert!(matches!(transport.open(&server.url("/latest.json")),
                         Err(UpdateError::Network(NetworkError::InsecureUrl(_)))));
    }
    assert_eq!(server.requests(), 0);
}

#[test]
fn only_https_with_a_host_is_allowed() {
    assert!(redirect::check("https://objects.githubusercontent.com/x",
                            Schemes::HttpsOnly).is_ok());
    for bad in ["http://github.com/x",
                "ftp://github.com/x",
                "file:///etc/passwd",
                "https:///x",
                "not a url"]
    {
        assert!(redirect::check(bad, Schemes::HttpsOnly).is_err(), "{bad}");
    }
    assert!(redirect::check("http://example.com/x", Schemes::LoopbackHttp).is_err());
}

#[test]
fn resolve_keeps_the_origin_for_an_absolute_path_and_refuses_relative_forms() {
    let current = "https://github.com/o/r/releases/latest/download/latest.json";

    assert_eq!(redirect::resolve(current, "/o/r/releases/download/v1/latest.json").expect("ok"),
               "https://github.com/o/r/releases/download/v1/latest.json");
    assert_eq!(redirect::resolve(current, "https://objects.githubusercontent.com/a").expect("ok"),
               "https://objects.githubusercontent.com/a");
    for bad in ["latest.json", "//evil.example/x", ""] {
        assert!(redirect::resolve(current, bad).is_err(), "{bad:?}");
    }
}

/// How long a stalled reply holds its connection: past the short timeout the
/// stall test sets, and short enough not to keep the server thread long.
const STALL: Duration = Duration::from_secs(3);

#[test]
fn a_stalled_body_is_cut_off_at_the_request_timeout() {
    let server = Server::start(|_| Reply::Stall);
    let transport = HttpTransport::build(&Version::new(1, 47, 0),
                                         Schemes::LoopbackHttp,
                                         Duration::from_millis(300));
    let started = std::time::Instant::now();

    let mut body = transport.open(&server.url("/latest.json"))
                            .expect("head arrives")
                            .expect("found");
    let mut text = String::new();

    assert!(body.read_to_string(&mut text).is_err());
    assert!(started.elapsed() < STALL,
            "cut off by the timeout, not the server");
}
