#![forbid(unsafe_code)]
mod diagram;
mod freshness;
mod markdown;
mod migration;
mod publication;
mod publishing;
mod render;
mod serve;
mod site;

use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEMO: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/demo.rs"));
const START: &[(&str, &[u8])] = &[
    ("blodbok.toml", b"name = \"My docs\"\ntheme = \"system\"\n"),
    ("docs/index.md", b"---\nicon: book\nsidebar_position: 1\n---\n# Welcome\n\nThis is your new documentation site. Edit this page in `docs/index.md`.\n\n## Next steps\n\nRead [the guide](guide.md) or add another Markdown file to the docs directory.\n"),
    ("docs/guide.md", b"---\nicon: compass\n---\n# First guide\n\n## Preview locally\n\n```sh\nblodbok serve\n```\n\n## Build the site\n\n```sh\nblodbok build\n```\n\nPublish the contents of `dist/` to a static host.\n")
];

fn initialise(dir: &Path, demo: bool) -> Result<()> {
    if dir.try_exists()? && dir.read_dir()?.next().is_some() {
        return Err(format!(
            "{} must be empty. Choose a new project folder.",
            dir.display()
        )
        .into());
    }
    for &(name, bytes) in if demo { DEMO } else { START } {
        let file = dir.join(name);
        fs::create_dir_all(file.parent().unwrap())?;
        fs::File::create_new(file)?.write_all(bytes)?;
    }
    println!(
        "Created {}. Run blodbok serve {:?} to preview.",
        dir.display(),
        dir
    );
    Ok(())
}

fn run() -> Result<()> {
    let mut args = env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    match cmd.as_str() {
        "" | "help" | "-h" | "--help" => {
            println!(
                "blodbok {VERSION}   Markdown documentation, compiled locally\n\n  blodbok init <folder>                  Create a small starter\n  blodbok demo <folder>                  Create the illustrated manual\n  blodbok migrate <docs> <new folder>    Import a Docusaurus Markdown tree\n  blodbok check [folder] [--routes file] Validate pages and old routes\n  blodbok build [folder]                 Publish a static site to dist/\n  blodbok build [folder] --policy <dir>  Build one collection in a private run directory\n  blodbok verify-examples <folder> --policy <dir>\n                                       Check a private synthetic batch under supervision\n  blodbok versions <bare-repo> --policy <dir>\n                                       Build a locked version set in a private run directory\n  blodbok freshness <folder> --policy <dir> [--json] [--strict]\n                                       Assess a private review against local Git\n  blodbok serve [folder] [--port 3131]   Preview with live reload\n  blodbok --version\n\nThe default project is the current directory. Edit blodbok.toml and docs/*.md."
            );
            return Ok(());
        }
        "--version" | "-V" => {
            println!("blodbok {VERSION}");
            return Ok(());
        }
        "migrate" => {
            let from = args.next().ok_or("expected docs source")?;
            let dest = args.next().ok_or("expected new project path")?;
            if args.next().is_some() {
                return Err("expected only source and destination".into());
            }
            return migration::import(Path::new(&from), Path::new(&dest));
        }
        "versions" => return publication::versions::run(env::args_os().skip(2)),
        "--render-mermaid" => return diagram::worker(),
        "check" | "build" | "serve" | "init" | "demo" => (),
        _ => return Err(format!("unknown command {cmd:?}. Run blodbok --help").into()),
    }
    let mut dir = None;
    let mut routes = None;
    let mut policy = None;
    let mut port = 3131;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--policy" if cmd == "build" && policy.is_none() => {
                policy = Some(PathBuf::from(args.next().ok_or("E_POLICY")?))
            }
            "--routes" if cmd == "check" && routes.is_none() => {
                routes = Some(args.next().ok_or("expected route list path")?)
            }
            "--port" if cmd == "serve" => {
                port = args.next().ok_or("expected port number")?.parse()?
            }
            _ if dir.is_none() && !arg.starts_with('-') => dir = Some(PathBuf::from(arg)),
            _ => return Err(format!("unexpected argument {arg:?}").into()),
        }
    }
    let dir = dir.unwrap_or_else(|| PathBuf::from("."));
    if cmd == "init" || cmd == "demo" {
        return initialise(&dir, cmd == "demo");
    }
    if cmd == "serve" {
        return serve::start(dir, port);
    }
    if let Some(operator) = policy {
        return publication::build(&dir, &operator);
    }
    let start = Instant::now();
    let site = site::compile(&dir, None)?;
    if let Some(file) = routes {
        migration::check(&site, &fs::read_to_string(file)?)?
    }
    if cmd == "build" {
        site.publish(&dir)?
    }
    println!(
        "{} {} pages, {} diagrams, {} files in {:.2} ms{}",
        if cmd == "build" { "Built" } else { "Checked" },
        site.count,
        site.diagrams,
        site.files.len(),
        start.elapsed().as_secs_f64() * 1000.,
        if cmd == "build" {
            format!(" → {}", dir.join("dist").display())
        } else {
            String::new()
        }
    );
    Ok(())
}

fn main() {
    if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("verify-examples")) {
        std::process::exit(publication::examples::run());
    }
    if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("freshness")) {
        std::process::exit(freshness::run());
    }
    if let Err(error) = run() {
        eprintln!("blodbok: {error}");
        std::process::exit(1)
    }
}
