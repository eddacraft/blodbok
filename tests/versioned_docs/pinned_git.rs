//! Standalone test witness for version_tags. Built only in its private fixture.
use std::{env, fs, path::Path, process};

fn main() {
    let work = Path::new(env!("FIXTURE_OPERATOR")).join(".blodbok-history");
    assert_eq!(
        env::current_dir().unwrap().canonicalize().unwrap(),
        work.canonicalize().unwrap()
    );
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.iter().any(|arg| arg == "fsck") {
        // Only the synthetic loose ref changes. Real Git still verifies
        // the graph and supplies every object to the unmodified process.
        fs::write(env!("FIXTURE_TAG"), env!("FIXTURE_NEXT")).unwrap();
    }
    let status = process::Command::new(env!("FIXTURE_GIT"))
        .args(args)
        .status()
        .unwrap();
    process::exit(status.code().unwrap_or(1));
}
