//! A native reader for a single privately approved public manual.
#![forbid(unsafe_code)]

mod digest;
mod view;

use std::{
    collections::BTreeMap,
    env,
    io::{self, Write},
    str,
};

type Files = BTreeMap<&'static str, &'static [u8]>;

fn decode(data: &'static [u8]) -> Option<Files> {
    let mut rest = data.strip_prefix(b"BLODBOK\0")?;
    let mut files = Files::new();
    while !rest.is_empty() {
        let (header, body) = rest.split_at_checked(6)?;
        let names = u16::from_be_bytes(header[..2].try_into().ok()?);
        let size = u32::from_be_bytes(header[2..].try_into().ok()?);
        let (key, content) = body.split_at_checked(names.into())?;
        let (file, next) = content.split_at_checked(size as usize)?;
        let name = str::from_utf8(key).ok()?;
        if files.insert(name, file).is_some() {
            return None;
        }
        rest = next;
    }
    Some(files)
}

fn search(files: &Files, query: &str) {
    let words: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
    let mount = str::from_utf8(files["mount.txt"]).unwrap();
    let index = str::from_utf8(files["search.tsv"]).unwrap();
    for row in index.lines() {
        let (route, text) = row.split_once('\t').unwrap();
        let text = text.to_lowercase();
        if words.iter().all(|word| text.contains(word)) {
            println!("{mount}{route}");
        }
    }
}

fn main() {
    let bytes = std::hint::black_box(include_bytes!("manual.bin"));
    let Some(files) =
        decode(bytes).filter(|_| digest::sha256(bytes) == env!("BLODBOK_PAYLOAD_SHA256"))
    else {
        eprintln!("E_INTEGRITY");
        std::process::exit(1);
    };
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [action, query] if action == "search" && !query.trim().is_empty() => search(&files, query),
        [action] if action == "serve" => {
            if view::serve(files).is_err() {
                eprintln!("E_READER");
                std::process::exit(1);
            }
        }
        [action] if action == "licences" => {
            let mut output = io::stdout().lock();
            for file in [
                "LICENSE",
                "site/assets/Inter-OFL.txt",
                "THIRD-PARTY-NOTICES.txt",
                "ACKNOWLEDGEMENTS.md",
            ] {
                writeln!(output, "\n{file}\n").unwrap();
                output.write_all(files[file]).unwrap();
            }
        }
        _ => {
            eprintln!("usage: reader search <words> | serve | licences");
            std::process::exit(2);
        }
    }
}
