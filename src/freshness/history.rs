//! Compare pinned tree entries directly. Never run a checkout, diff driver,
//! or the project's configured filters to obtain the contents of a file.
use crate::Result;
use std::{
    env,
    path::Path,
    process::{Command, Output, Stdio},
};

pub(super) struct History<'a> {
    project: &'a Path,
    source: &'a str,
}

fn valid_pin(id: &str, width: usize) -> bool {
    id.len() == width
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn valid_path(path: &str) -> bool {
    !path.contains('\\')
        && !matches!(path.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z', b':', ..])
        && !path.chars().any(char::is_control)
        && path.split('/').all(|p| !matches!(p, "" | "." | ".."))
}

impl<'a> History<'a> {
    fn command(&self, args: &[&str]) -> Command {
        // The operator provides Git and repository metadata. Ignore ambient
        // repository overrides, replacements and settings that can fetch.
        let mut cmd = Command::new("git");
        cmd.current_dir(self.project).env_clear();
        for key in ["PATH", "SystemRoot", "WINDIR"] {
            if let Some(value) = env::var_os(key) {
                cmd.env(key, value);
            }
        }
        let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
        cmd.env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", null)
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_GRAFT_FILE", null)
            .args([
                "--no-replace-objects",
                "--literal-pathspecs",
                "--git-dir=.git",
            ])
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        cmd
    }

    fn git(&self, args: &[&str]) -> Result<Output> {
        Ok(self.command(args).output().map_err(|_| "E_HISTORY")?)
    }

    pub(super) fn open(project: &'a Path, source: &'a str) -> Result<Self> {
        let history = Self { project, source };
        let out = history.git(&["rev-parse", "--verify", "HEAD^{commit}"])?;
        if !out.status.success() {
            return Err("E_REVISION".into());
        }
        let head = std::str::from_utf8(&out.stdout)
            .map_err(|_| "E_REVISION")?
            .trim();
        if !valid_pin(source, head.len()) {
            return Err("E_POLICY".into());
        }
        if source != head {
            return Err("E_REVISION".into());
        }
        // Require a readable current tree before any early drift decision.
        // Walk tree objects once without reading blobs or retaining names.
        if !history
            .command(&["ls-tree", "-r", "-z", "--name-only", source])
            .stdout(Stdio::null())
            .status()
            .map_err(|_| "E_HISTORY")?
            .success()
        {
            return Err("E_HISTORY".into());
        }
        Ok(history)
    }

    // -z preserves literal names. The complete entry binds mode, type, ID and
    // path, so moving a file counts even if every byte stayed the same.
    fn entry(&self, commit: &str, path: &str) -> Result<Option<Vec<u8>>> {
        let out = self.git(&["ls-tree", "-z", "--full-tree", commit, "--", path])?;
        if !out.status.success() && commit == self.source {
            return Err("E_HISTORY".into());
        }
        Ok(out.status.success().then_some(out.stdout))
    }

    pub(super) fn drift(&self, reviewed: &str, paths: &[String]) -> Result<&'static str> {
        if !valid_pin(reviewed, self.source.len()) || !paths.iter().all(|path| valid_path(path)) {
            return Err("E_POLICY".into());
        }
        if reviewed != self.source {
            let kind = self.git(&["cat-file", "-t", reviewed])?;
            if !kind.status.success() {
                return Ok("unknown");
            }
            if kind.stdout.trim_ascii() != b"commit" {
                return Err("E_POLICY".into());
            }
            if !self
                .git(&["merge-base", "--is-ancestor", reviewed, self.source])?
                .status
                .success()
            {
                return Ok("unknown");
            }
        }
        let mut drift = "unchanged";
        for path in paths {
            let before = self.entry(reviewed, path)?;
            // A path must name a file in the reviewed tree. ls-tree writes
            // "<mode> <type> <object>\t<name>\0" for an exact match.
            let kind = before
                .as_ref()
                .and_then(|line| line.split(|&b| b == b' ').nth(1));
            if kind != Some(b"blob") {
                drift = "unknown";
                continue;
            }
            if reviewed != self.source && before != self.entry(self.source, path)? {
                return Ok("changed");
            }
        }
        Ok(drift)
    }
}
