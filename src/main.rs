//! 依存クレートなし (std のみ) の極小 HTTP サーバー。
//! フロントエンド (index.html / wind-utils.js) はバイナリに埋め込み済みで、
//! 外部 API はすべてブラウザ側から叩くため、サーバーは静的配信だけを行う。
//!
//! 使い方:
//!   highway-weather            # 0.0.0.0:$PORT (既定 8080) で待ち受け
//!   highway-weather --health   # 自分自身に GET して死活確認 (scratch イメージの HEALTHCHECK 用)

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

struct Asset {
    path: &'static str,
    mime: &'static str,
    body: &'static [u8],
}

const ASSETS: &[Asset] = &[
    Asset { path: "/", mime: "text/html; charset=utf-8", body: include_bytes!("../index.html") },
    Asset { path: "/index.html", mime: "text/html; charset=utf-8", body: include_bytes!("../index.html") },
    Asset { path: "/wind-utils.js", mime: "text/javascript; charset=utf-8", body: include_bytes!("../wind-utils.js") },
];

/// 同時接続の上限。超えた分は即 503 を返してスレッドを増やさない。
const MAX_CONNS: usize = 32;
const IO_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_HEADER_BYTES: usize = 8 * 1024;

fn port() -> u16 {
    std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080)
}

fn main() {
    if std::env::args().any(|a| a == "--health") {
        std::process::exit(if health_check() { 0 } else { 1 });
    }

    let addr = SocketAddr::from(([0, 0, 0, 0], port()));
    let listener = TcpListener::bind(addr).unwrap_or_else(|e| {
        eprintln!("bind {addr} failed: {e}");
        std::process::exit(1);
    });
    eprintln!("listening on http://{addr}");

    let active = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        if active.fetch_add(1, Ordering::AcqRel) >= MAX_CONNS {
            active.fetch_sub(1, Ordering::AcqRel);
            let _ = stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        }
        let counter = Arc::clone(&active);
        // 小さいスタックで十分 (既定 2MiB → 64KiB) にしてメモリを抑える
        let spawned = thread::Builder::new().stack_size(64 * 1024).spawn(move || {
            let _ = handle(stream);
            counter.fetch_sub(1, Ordering::AcqRel);
        });
        if spawned.is_err() {
            active.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let mut reader = BufReader::new(stream.try_clone()?);

    // keep-alive: 1 接続で複数リクエストを順に処理
    loop {
        let mut request_line = String::new();
        if reader.by_ref().take(MAX_HEADER_BYTES as u64).read_line(&mut request_line)? == 0 {
            return Ok(());
        }
        let mut header_bytes = request_line.len();
        let mut close = false;
        loop {
            let mut line = String::new();
            let n = reader.by_ref().take(MAX_HEADER_BYTES as u64).read_line(&mut line)?;
            header_bytes += n;
            if n == 0 || header_bytes > MAX_HEADER_BYTES {
                return respond(&mut stream, 431, "text/plain", b"header too large", true, true);
            }
            let l = line.trim_end();
            if l.is_empty() {
                break;
            }
            let lower = l.to_ascii_lowercase();
            if lower.starts_with("connection:") && lower.contains("close") {
                close = true;
            }
        }
        let mut parts = request_line.split_whitespace();
        let (method, target, version) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if version == "HTTP/1.0" {
            close = true;
        }
        let path = target.split(['?', '#']).next().unwrap_or("/");
        let head_only = method == "HEAD";

        if method != "GET" && !head_only {
            return respond(&mut stream, 405, "text/plain", b"method not allowed", true, true);
        }
        match ASSETS.iter().find(|a| a.path == path) {
            Some(a) => respond(&mut stream, 200, a.mime, a.body, !head_only, close)?,
            None => respond(&mut stream, 404, "text/plain; charset=utf-8", b"not found", !head_only, close)?,
        }
        if close {
            return Ok(());
        }
    }
}

fn respond(stream: &mut TcpStream, status: u16, mime: &str, body: &[u8], with_body: bool, close: bool) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: {}\r\n\r\n",
        body.len(),
        if close { "close" } else { "keep-alive" }
    );
    stream.write_all(header.as_bytes())?;
    if with_body {
        stream.write_all(body)?;
    }
    stream.flush()
}

fn health_check() -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port())), Duration::from_secs(3)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    if s.write_all(b"HEAD / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").is_err() {
        return false;
    }
    let mut buf = [0u8; 12];
    s.read_exact(&mut buf).is_ok() && &buf == b"HTTP/1.1 200"
}
