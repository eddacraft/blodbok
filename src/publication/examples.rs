//! Private protocol with an independently pinned supervisor. Only indices
//! cross back to it. blodbok has no launcher, registry path or shell here.
use super::{Reason, Request, Scope, current_bundle, directories, input, load, site};
use crate::markdown;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, BufRead, IsTerminal, Read, Write},
    path::Path,
};

type Check<T> = Result<T, &'static str>;
const REVISION: &str = "E_REVISION";
const COMMAND: &str = "E_COMMAND";
const ISOLATION: &str = "E_ISOLATION";
const CLEANUP: &str = "E_CLEANUP";
const LIMIT: u64 = 65_536;
const TIME_MS: u64 = 2_000;

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Selection {
    enabled: bool,
    current: bool,
    #[serde(deserialize_with = "input::object")]
    scope: Scope,
    revision: String,
    run: String,
    profile: String,
    #[serde(deserialize_with = "input::records")]
    selection: Vec<Choice>,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Choice {
    record: String,
    route: String,
    occurrence: usize,
    id: String,
    argv: Vec<String>,
    consent: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    #[serde(deserialize_with = "input::object")]
    scope: Scope,
    revision: String,
    run: String,
    profile: String,
    tool: String,
    input: String,
    #[serde(deserialize_with = "input::records")]
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    record: String,
    route: String,
    occurrence: usize,
    id: String,
    argv: Vec<String>,
    blob: String,
    display: String,
    processes: u32,
    exit: i32,
    stdout: String,
    stderr: String,
}

fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn sealed(path: &Path) -> Check<()> {
    if path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().readonly())
    {
        Ok(())
    } else {
        Err(REVISION)
    }
}

fn selection(operator: &Path) -> Check<Selection> {
    let path = operator.join("examples.json");
    sealed(&path)?;
    load(&path).map_err(|_| COMMAND)
}

fn snapshot(operator: &Path) -> Check<Vec<Vec<u8>>> {
    ["request.json", "policy.json", "dist/manifest.json"]
        .into_iter()
        .map(|name| {
            let path = operator.join(name);
            sealed(&path)?;
            fs::read(path).map_err(|_| REVISION)
        })
        .collect()
}

impl Review {
    // Validate the *whole* batch before a control probe. A late bad choice
    // must never turn earlier entries into a partially approved request.
    fn bind(&self, grant: &Selection) -> Check<()> {
        if !grant.current
            || grant.revision.trim().is_empty()
            || grant.revision != self.revision
            || grant.run != self.run
        {
            return Err(REVISION);
        }
        if grant.profile != self.profile {
            return Err(ISOLATION);
        }
        grant.scope.verify(&self.scope).map_err(|_| REVISION)?;
        if self.rows.is_empty()
            || self.rows.len() != grant.selection.len()
            || ![&self.run, &self.profile, &self.tool, &self.input]
                .into_iter()
                .all(|v| digest(v))
        {
            return Err(COMMAND);
        }
        let mut ids = BTreeSet::new();
        let mut locations = BTreeSet::new();
        for (row, choice) in self.rows.iter().zip(&grant.selection) {
            if !choice.consent
                || choice.record != row.record
                || choice.route != row.route
                || choice.occurrence != row.occurrence
            {
                return Err(REVISION);
            }
            if choice.id != row.id
                || !row.id.starts_with("synthetic.")
                || choice.argv != row.argv
                || row.argv.is_empty()
                || row.argv.iter().any(|a| a.contains('\0'))
                || !ids.insert(&row.id)
                || !locations.insert((&row.record, row.occurrence))
                || !digest(&row.stdout)
                || !digest(&row.stderr)
                || !matches!(row.processes, 1 | 2)
                || !(0..=255).contains(&row.exit)
            {
                return Err(COMMAND);
            }
        }
        Ok(())
    }

    fn current(&self, project: &Path, operator: &Path, initial: &Selection) -> Check<()> {
        if &selection(operator)? != initial {
            return Err(REVISION);
        }
        for marker in [".blodbok-building", ".blodbok-previous"] {
            if !matches!(operator.join(marker).symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
            {
                return Err(REVISION);
            }
        }
        let (site, manifest) =
            current_bundle(project, operator, &self.scope).map_err(|_| REVISION)?;
        let inventory: Request = load(&operator.join("request.json")).map_err(|_| REVISION)?;
        inventory.scope.verify(&self.scope).map_err(|_| REVISION)?;
        let published = operator.join("dist/site");
        for row in &self.rows {
            let decision = manifest.records.get(&row.record).ok_or(REVISION)?;
            if decision.reason != Reason::Listed || decision.route != row.route {
                return Err(REVISION);
            }
            let record = inventory
                .records
                .iter()
                .find(|r| r.id == row.record)
                .ok_or(REVISION)?;
            if !site::valid(&record.path)
                || !record.path.ends_with(".md")
                || row.route != format!("{}{}", self.scope.mount, site::route(&record.path))
            {
                return Err(REVISION);
            }
            let source = project.join("docs").join(&record.path);
            sealed(&source)?;
            if fs::read(source).map_err(|_| REVISION)? != row.blob.as_bytes()
                || markdown::examples(&row.blob)
                    .map_err(|_| "E_EXAMPLE")?
                    .get(row.occurrence)
                    != Some(&row.display)
            {
                return Err("E_EXAMPLE");
            }
            let file = format!("{}index.html", site::route(&record.path));
            let page = published.join(&file);
            if page.canonicalize().map_err(|_| REVISION)? != page
                || !page.symlink_metadata().is_ok_and(|m| m.is_file())
                || &fs::read(page).map_err(|_| REVISION)?
                    != site.files.get(&file).ok_or(REVISION)?
            {
                return Err(REVISION);
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Attestation {
    run: String,
    profile: String,
    tool: String,
    input: String,
    time_ms: u64,
    combined_bytes: u64,
    scratch_bytes: u64,
    controls: Vec<String>,
}

impl Attestation {
    fn verify(self, review: &Review) -> Result<(), String> {
        if self.run != review.run {
            return Err(REVISION.into());
        }
        let mut errors = Vec::new();
        if self.tool != review.tool || self.input != review.input {
            errors.push(COMMAND);
        }
        if self.profile != review.profile
            || self.time_ms != TIME_MS
            || self.combined_bytes != LIMIT
            || self.scratch_bytes != 1_048_576
            || self.controls
                != [
                    "probe",
                    "namespaces",
                    "no-nesting",
                    "no-capabilities",
                    "filter",
                    "no-network",
                    "read-only-root",
                    "private-scratch",
                    "no-credentials",
                    "closed-fds",
                    "fixed-stdin",
                    "bounded-pipes",
                    "monotonic",
                    "image-parent",
                    "process-tree",
                    "scratch-watch",
                ]
        {
            errors.push(ISOLATION);
        }
        result(errors)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Receipt {
    run: String,
    index: usize,
    monitored: u32,
    reaped: bool,
    scratch: Vec<String>,
    elapsed_ms: u64,
    bytes: [u64; 2],
    hashes: [String; 2],
    exit: i32,
    outcome: String,
}

impl Receipt {
    fn verify(self, run: &str, index: usize, row: &Row) -> Result<(), String> {
        if self.run != run || self.index != index {
            return Err(REVISION.into());
        }
        let mut errors = Vec::new();
        if self.outcome == "cancelled" {
            errors.push("E_CANCELLED");
        }
        if self.outcome == "E_TIMEOUT" || self.elapsed_ms >= TIME_MS {
            errors.push("E_TIMEOUT");
        }
        if self.outcome == "E_LIMIT" || self.bytes[0].saturating_add(self.bytes[1]) > LIMIT {
            errors.push("E_LIMIT");
        }
        // A forced exit or truncated capture cannot prove a comparison
        // failure. A complete exit can independently disagree on both.
        if self.outcome == "exited" && errors.is_empty() {
            if self.exit != row.exit {
                errors.push("E_EXIT");
            }
            if self.hashes[0] != row.stdout || self.hashes[1] != row.stderr {
                errors.push("E_OUTPUT");
            }
        }
        if !matches!(
            self.outcome.as_str(),
            "exited" | "cancelled" | "E_TIMEOUT" | "E_LIMIT"
        ) || !self.reaped
            || self.monitored != row.processes
            || self.scratch != ["create", "close-write", "unmount", "watch-removed"]
        {
            errors.push(CLEANUP);
        }
        result(errors)
    }
}

// The private channel carries only known codes, one per line. Never send
// dynamic error text, source bytes or captured streams through it.
fn result(errors: Vec<&'static str>) -> Result<(), String> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn receive<T: serde::de::DeserializeOwned>(error: &'static str, limit: u64) -> Check<T> {
    let mut line = Vec::new();
    io::stdin()
        .lock()
        .take(limit)
        .read_until(b'\n', &mut line)
        .map_err(|_| error)?;
    if line.last() != Some(&b'\n') {
        return Err(error);
    }
    let input::Object(value) = serde_json::from_slice(&line).map_err(|_| error)?;
    Ok(value)
}

fn send(message: &str) -> Check<()> {
    let mut pipe = io::stdout().lock();
    writeln!(pipe, "{message}")
        .and_then(|_| pipe.flush())
        .map_err(|_| ISOLATION)
}

fn action() -> Result<(), String> {
    let args = env::args_os().skip(2).collect::<Vec<_>>();
    let [project, flag, operator] = args.as_slice() else {
        return Err(COMMAND.into());
    };
    if flag != "--policy" {
        return Err(COMMAND.into());
    }
    if [project, operator]
        .iter()
        .any(|p| !Path::new(p).symlink_metadata().is_ok_and(|m| m.is_dir()))
    {
        return Err(REVISION.into());
    }
    let (project, operator) =
        directories(Path::new(project), Path::new(operator)).map_err(|_| REVISION)?;
    let grant = selection(&operator)?;
    if !grant.enabled {
        return Ok(());
    }
    if io::stdin().is_terminal()
        || io::stdout().is_terminal()
        || io::stdin()
            .lock()
            .fill_buf()
            .map_err(|_| ISOLATION)?
            .is_empty()
    {
        return Err(ISOLATION.into());
    }
    let review: Review = receive(COMMAND, 8 * 1024 * 1024)?;
    review.bind(&grant)?;
    let frozen = snapshot(&operator)?;
    let current = || {
        if snapshot(&operator)? != frozen {
            return Err(REVISION);
        }
        review.current(&project, &operator, &grant)
    };
    current()?;
    send("attest")?;
    receive::<Attestation>(ISOLATION, LIMIT)?.verify(&review)?;
    for (index, row) in review.rows.iter().enumerate() {
        current()?;
        send(&format!("start {index}"))?;
        receive::<Receipt>(CLEANUP, LIMIT)?.verify(&review.run, index, row)?;
    }
    current()?;
    send(&format!("verified {}", review.rows.len()))?;
    Ok(())
}

pub(crate) fn run() -> i32 {
    match action() {
        Ok(()) => 0,
        Err(code) => {
            eprintln!("{code}");
            1
        }
    }
}
