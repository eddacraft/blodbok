//! Serve only the approved, mounted files. No filesystem fallback or client.
use super::Files;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    str,
    sync::Arc,
    thread,
    time::Duration,
};

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css",
        Some("js") => "text/javascript",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        _ => "text/plain; charset=utf-8",
    }
}

fn respond(mut stream: TcpStream, files: &Files) -> io::Result<()> {
    let timeout = Some(Duration::from_secs(3));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    let mut input = BufReader::new((&stream).take(16 * 1024)).lines();
    let Some(Ok(request)) = input.next() else {
        return Ok(());
    };
    let mut host = None;
    loop {
        let Some(Ok(header)) = input.next() else {
            return Ok(());
        };
        if header.is_empty() {
            break;
        }
        let Some((name, value)) = header.split_once(':') else {
            return Ok(());
        };
        if name.eq_ignore_ascii_case("host") && host.replace(value.trim().to_string()).is_some() {
            return Ok(());
        }
    }
    if host != Some(stream.local_addr()?.to_string()) {
        return stream.write_all(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n");
    }
    let Some(target) = request
        .strip_prefix("GET ")
        .and_then(|s| s.strip_suffix(" HTTP/1.1"))
    else {
        return stream.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
    };
    let mount = str::from_utf8(files["mount.txt"]).unwrap();
    let index = if target.ends_with('/') {
        "index.html"
    } else {
        ""
    };
    let file = target
        .strip_prefix(mount)
        .and_then(|path| files.get_key_value(format!("site/{path}{index}").as_str()));
    let Some((key, body)) = file else {
        return stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
         img-src 'self'; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\n\
         Connection: close\r\n\r\n",
        mime(key),
        body.len()
    )?;
    stream.write_all(body)
}

pub fn serve(files: Files) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let url = format!(
        "http://{}{}",
        listener.local_addr()?,
        str::from_utf8(files["mount.txt"]).unwrap()
    );
    let files = Arc::new(files);
    // A bounded pool handles browser preconnects. The reader owns the
    // listener for the lifetime of the foreground process, never a daemon.
    for _ in 0..4 {
        let socket = listener.try_clone()?;
        let files = Arc::clone(&files);
        thread::spawn(move || {
            for stream in socket.incoming() {
                let Ok(stream) = stream else { break };
                let _ = respond(stream, &files);
            }
        });
    }
    println!("{url}");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    Ok(())
}
