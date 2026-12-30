//! A private assessment of an explicit operator selection. The public CLI
//! emits only aggregate counts or a fixed error code.
mod history;

use crate::{
    Result,
    publication::{self, input},
};
use blodbok_docs::PublicationScope;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, Write},
    num::NonZeroU64,
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    #[serde(deserialize_with = "input::object")]
    scope: PublicationScope,
    now: Option<u64>,
    #[serde(deserialize_with = "input::records")]
    records: Vec<Record>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Record {
    id: String,
    paths: Vec<String>,
    reviewed: String,
    reviewed_at: u64,
    #[serde(
        default,
        deserialize_with = "interval",
        skip_serializing_if = "Option::is_none"
    )]
    interval_days: Option<NonZeroU64>,
}

// Omission disables the interval. An explicit null must not turn a due
// review into a passing assessment.
fn interval<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> std::result::Result<Option<NonZeroU64>, D::Error> {
    NonZeroU64::deserialize(input).map(Some)
}

#[derive(Serialize)]
struct Assessment {
    #[serde(flatten)]
    record: Record,
    drift: &'static str,
    age: &'static str,
    current: bool,
}

#[derive(Serialize)]
struct Report {
    kind: &'static str,
    scope: PublicationScope,
    now: Option<u64>,
    records: Vec<Assessment>,
}

impl Report {
    fn summary(&self, json: bool) -> (String, bool) {
        let total = self.records.len();
        let current = self.records.iter().filter(|r| r.current).count();
        let drift = |reason| self.records.iter().filter(|r| r.drift == reason).count();
        let age = |reason| self.records.iter().filter(|r| r.age == reason).count();
        let (same, changed, history) = (drift("unchanged"), drift("changed"), drift("unknown"));
        let (within, overdue, disabled, clock) = (
            age("within-interval"),
            age("overdue"),
            age("no-interval"),
            age("unknown"),
        );
        let line = if json {
            serde_json::json!({
                "total":total, "current":current,
                "drift":{"unchanged":same,"changed":changed,"unknown":history},
                "age":{"within-interval":within,"overdue":overdue,"no-interval":disabled,"unknown":clock}
            }).to_string()
        } else {
            format!(
                "{current} of {total} current\nDrift  unchanged {same}  changed {changed}  unknown {history}\nAge  within-interval {within}  overdue {overdue}  no-interval {disabled}  unknown {clock}"
            )
        };
        (line, total == current)
    }
}

// Invalidate the last result before reading any inputs. Never follow a
// redirected output or reuse a file left behind by an interrupted writer.
fn retire(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => fs::remove_file(path),
        Ok(_) => Err(io::ErrorKind::InvalidInput.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = path.with_extension("tmp");
    let mut options = fs::File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.write(true).create_new(true).open(&temp)?;
    let written = file.write_all(bytes);
    drop(file);
    let result = written.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn assess(project: &Path, operator: &Path) -> Result<Report> {
    let mut review: Review = publication::load(&operator.join("review.json"))?;
    let history = history::History::open(project, &review.scope.source)?;
    let mut listed = publication::listed(project, operator, &review.scope)?;
    review.records.sort_by(|a, b| a.id.cmp(&b.id));
    let mut records = Vec::new();
    for record in review.records {
        if !listed.remove(&record.id)
            || record.paths.is_empty()
            || record.paths.iter().collect::<BTreeSet<_>>().len() != record.paths.len()
        {
            return Err("E_POLICY".into());
        }
        let drift = history.drift(&record.reviewed, &record.paths)?;
        let elapsed = review.now.and_then(|t| t.checked_sub(record.reviewed_at));
        let age = match (record.interval_days, elapsed) {
            (None, _) => "no-interval",
            (_, None) => "unknown",
            (Some(days), Some(seconds)) if seconds / 86_400 >= days.get() => "overdue",
            _ => "within-interval",
        };
        records.push(Assessment {
            record,
            drift,
            age,
            current: drift == "unchanged" && matches!(age, "within-interval" | "no-interval"),
        });
    }
    Ok(Report {
        kind: "freshness",
        scope: review.scope,
        now: review.now,
        records,
    })
}

fn command() -> Result<i32> {
    let mut args = env::args_os().skip(2);
    let project = args.next().ok_or("E_POLICY")?;
    if args.next().is_none_or(|arg| arg != "--policy") {
        return Err("E_POLICY".into());
    }
    let operator = args.next().ok_or("E_POLICY")?;
    let (mut json, mut strict) = (false, false);
    for arg in args {
        match arg.to_str() {
            Some("--strict") if !strict => strict = true,
            Some("--json") if !json => json = true,
            _ => return Err("E_POLICY".into()),
        }
    }
    let (project, operator) = publication::directories(Path::new(&project), Path::new(&operator))?;
    let path = operator.join("freshness.json");
    retire(&path).map_err(|_| "E_REPORT")?;
    let report = assess(&project, &operator)?;
    save(&path, &serde_json::to_vec(&report)?).map_err(|_| "E_REPORT")?;
    let (summary, current) = report.summary(json);
    if writeln!(io::stdout(), "{summary}").is_err() {
        let _ = fs::remove_file(&path);
        return Err("E_REPORT".into());
    }
    Ok(i32::from(strict && !current))
}

pub fn run() -> i32 {
    match command() {
        Ok(status) => status,
        Err(error) => {
            let text = error.to_string();
            let code = match text.as_str() {
                "E_POLICY" | "E_REVISION" | "E_AUDIENCE" | "E_LINK" | "E_ASSET" | "E_ROUTE"
                | "E_METADATA" | "E_REDISTRIBUTE" | "E_HISTORY" | "E_REPORT" => &text,
                _ => "E_POLICY",
            };
            let _ = writeln!(io::stderr(), "blodbok: {code}");
            2
        }
    }
}
