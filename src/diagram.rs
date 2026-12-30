//! Run the pinned renderer in a separate invocation of this executable.
//! A panic, abort or slow layout cannot publish a partial site.
use crate::Result;
use mermaid_svg::Theme;
use std::{
    io::{self, Read, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

const LIMIT: usize = 16 * 1024;

pub fn worker() -> Result<()> {
    let mut src = String::new();
    io::stdin()
        .take(LIMIT as u64 + 1)
        .read_to_string(&mut src)?;
    if src.len() > LIMIT || src.lines().count() > 300 {
        return Err("diagram exceeds 16 KiB or 300 lines".into());
    }
    let theme = Theme {
        fg: "#152846".into(),
        flow_node_fill: "#eef5ff".into(),
        flow_node_stroke: "#457cf0".into(),
        flow_edge_stroke: "#607393".into(),
        actor_fill: "#eef5ff".into(),
        actor_stroke: "#457cf0".into(),
        ..Theme::neutral().with_font("Arial, sans-serif")
    };
    let svg = mermaid_svg::render_with(&src, &theme)?;
    io::stdout().write_all(svg.as_bytes())?;
    Ok(())
}

pub fn render(code: &str, private: bool) -> Result<Vec<u8>> {
    if code.len() > LIMIT {
        return Err("diagram exceeds 16 KiB".into());
    }
    let mut child = Command::new(std::env::current_exe()?)
        .arg("--render-mermaid")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if private {
            Stdio::null()
        } else {
            Stdio::inherit()
        })
        .spawn()?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::sync_channel(1);
    let input = code.to_owned();
    thread::spawn(move || {
        let result = (|| -> io::Result<Vec<u8>> {
            stdin.write_all(input.as_bytes())?;
            drop(stdin);
            let mut svg = Vec::new();
            stdout.take(4 * 1024 * 1024 + 1).read_to_end(&mut svg)?;
            Ok(svg)
        })();
        let _ = tx.send(result);
    });
    let data = rx.recv_timeout(Duration::from_secs(4));
    if !matches!(data, Ok(Ok(_))) {
        let _ = child.kill();
    }
    let status = child.wait()?;
    let svg = data.map_err(|_| "Mermaid renderer did not finish in 4 seconds")??;
    if !status.success() || !svg.starts_with(b"<svg") || svg.len() > 4 * 1024 * 1024 {
        return Err("Mermaid rendering failed or output exceeded 4 MiB".into());
    }
    Ok(svg)
}
