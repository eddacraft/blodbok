//! Development server. Serves a validated, immutable snapshot on loopback only.
use crate::{
    Result,
    site::{self, Site},
};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex, RwLock, mpsc},
    thread,
    time::Duration,
};

type Preview = Arc<RwLock<(u64, Arc<Site>)>>;

pub fn start(dir: PathBuf, port: u16) -> Result<()> {
    let socket = TcpListener::bind(("127.0.0.1", port))?;
    let mut last = site::snapshot(&dir)?;
    let state = Arc::new(RwLock::new((1, Arc::new(site::compile(&dir, Some(1))?))));
    println!(
        "blodbok  http://{}/   Watching {}   Ctrl+C to stop",
        socket.local_addr()?,
        dir.display()
    );
    let current = state.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_millis(500));
            let Ok(next) = site::snapshot(&dir) else {
                continue;
            };
            if next == last {
                continue;
            }
            last = next;
            let revision = current.read().unwrap().0 + 1;
            match site::compile(&dir, Some(revision)) {
                Ok(site) => {
                    println!("Refreshed {} pages", site.count);
                    let mut p = current.write().unwrap();
                    *p = (revision, Arc::new(site));
                }
                Err(e) => eprintln!("Showing last good build. {e}"),
            }
        }
    });
    let (tx, rx) = mpsc::sync_channel::<TcpStream>(32);
    let queue = Arc::new(Mutex::new(rx));
    for _ in 0..6 {
        let queue = queue.clone();
        let shared = state.clone();
        thread::spawn(move || {
            loop {
                let stream = queue.lock().unwrap().recv();
                let Ok(s) = stream else { break };
                let _ = reply(s, &shared);
            }
        });
    }
    for s in socket.incoming().flatten() {
        tx.send(s)?;
    }
    Ok(())
}

fn decode(input: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = input.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hi = (bytes.next()? as char).to_digit(16)?;
            let lo = (bytes.next()? as char).to_digit(16)?;
            out.push((hi * 16 + lo) as u8)
        } else {
            out.push(b)
        }
    }
    String::from_utf8(out).ok()
}

fn reply(mut stream: TcpStream, state: &Preview) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut request = [0; 8192];
    let mut size = 0;
    while size < request.len() {
        let n = stream.read(&mut request[size..])?;
        if n == 0 {
            return Ok(());
        }
        size += n;
        if request[..size].windows(4).any(|b| b == b"\r\n\r\n") {
            break;
        }
    }
    let req = std::str::from_utf8(&request[..size])?;
    let mut words = req.lines().next().unwrap_or_default().split_whitespace();
    let method = words.next().unwrap_or_default();
    let raw = words
        .next()
        .unwrap_or_default()
        .split('?')
        .next()
        .unwrap_or_default();
    let path = decode(raw.strip_prefix('/').ok_or("bad path")?).ok_or("bad encoding")?;
    let file = if path.is_empty() || path.ends_with('/') {
        format!("{path}index.html")
    } else {
        path.clone()
    };
    let (revision, site) = state.read().unwrap().clone();
    let rev = revision.to_string();
    let mut extra = String::new();
    let (status, kind, body): (&str, &str, &[u8]) = if !matches!(method, "GET" | "HEAD") {
        (
            "405 Method Not Allowed",
            "text/plain",
            b"Only GET and HEAD are supported",
        )
    } else if path == "_blodbok/revision" {
        ("200 OK", "text/plain", rev.as_bytes())
    } else if let Some(bytes) = site.files.get(&file) {
        (
            "200 OK",
            site::mime(&file).unwrap_or("application/octet-stream"),
            bytes,
        )
    } else if site.files.contains_key(&format!("{path}/index.html")) {
        extra = format!("Location: /{path}/\r\n");
        ("308 Permanent Redirect", "text/plain", b"")
    } else {
        (
            "404 Not Found",
            "text/html; charset=utf-8",
            &site.files["404.html"],
        )
    };
    let headers = format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(headers.as_bytes())?;
    if method == "GET" {
        stream.write_all(body)?
    }
    Ok(())
}
