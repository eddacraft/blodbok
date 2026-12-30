//! Read exact refs once. Git sees a private empty repository, never the
//! supplied repository's HEAD, config, replacement refs, grafts or hooks.
use super::{Lock, Selection, portable};
use crate::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{ChildStdin, ChildStdout, Command, Stdio},
};

pub(super) type Documents = BTreeMap<String, Vec<u8>>;

pub(super) struct Workspace(PathBuf);

impl Drop for Workspace {
    fn drop(&mut self) {
        // On Windows the last Git process can still hold its working
        // directory briefly after wait. Retry only ERROR_SHARING_VIOLATION.
        #[cfg(windows)]
        for delay in [5, 10, 20, 40, 80] {
            match fs::remove_dir_all(&self.0) {
                Err(error) if error.raw_os_error() == Some(32) => {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                }
                _ => return,
            }
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Workspace {
    pub(super) fn materialize(&self, index: usize, docs: Documents) -> Result<PathBuf> {
        let project = self.0.join(index.to_string());
        let root = project.join("docs");
        fs::create_dir_all(&root)?;
        for (path, bytes) in docs {
            let dest = root.join(path);
            fs::create_dir_all(dest.parent().ok_or("E_HISTORY")?)?;
            fs::File::create_new(dest)?.write_all(&bytes)?;
        }
        Ok(project)
    }
}

fn object_id(value: &str, width: usize) -> bool {
    value.len() == width
        && value
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn packed_ref(repo: &Path, name: &str) -> Result<String> {
    let packed = repo.join("packed-refs");
    if !packed.symlink_metadata()?.is_file() {
        return Err("E_HISTORY".into());
    }
    let data = fs::read_to_string(packed)?;
    let mut matches = data
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(_, key)| *key == name);
    let (id, _) = matches.next().ok_or("E_HISTORY")?;
    if matches.next().is_some() {
        return Err("E_HISTORY".into());
    }
    Ok(id.to_owned())
}

fn read_ref(repo: &Path, name: &str) -> Result<String> {
    let mut path = repo.to_owned();
    for part in name.split('/') {
        // A case-insensitive filesystem must not resolve an unapproved spelling.
        let mut found = false;
        for entry in path.read_dir()? {
            if entry?.file_name() == part {
                found = true;
                break;
            }
        }
        if !found {
            return packed_ref(repo, name);
        }
        path.push(part);
        if path.symlink_metadata()?.is_symlink() {
            return Err("E_HISTORY".into());
        }
    }
    if !path.symlink_metadata()?.is_file() {
        return Err("E_HISTORY".into());
    }
    let raw = fs::read_to_string(path)?;
    Ok(raw.strip_suffix('\n').unwrap_or(&raw).to_owned())
}

struct Reader {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    width: usize,
}

impl Reader {
    fn object(&mut self, oid: &str, expected: &str) -> Result<Vec<u8>> {
        if !object_id(oid, self.width) {
            return Err("E_HISTORY".into());
        }
        writeln!(self.input, "{oid}")?;
        self.input.flush()?;
        let mut header = String::new();
        self.output.read_line(&mut header)?;
        let mut fields = header.split_ascii_whitespace();
        if fields.next() != Some(oid) {
            return Err("E_HISTORY".into());
        }
        match fields.next() {
            None | Some("missing") => return Err("E_HISTORY".into()),
            Some(kind) if kind != expected => return Err("E_REVISION".into()),
            _ => (),
        }
        let size = fields.next().ok_or("E_HISTORY")?.parse()?;
        let mut data = vec![0; size];
        self.output.read_exact(&mut data)?;
        let mut end = [0];
        self.output.read_exact(&mut end)?;
        if end[0] != b'\n' {
            return Err("E_HISTORY".into());
        }
        Ok(data)
    }

    fn verify(&mut self, lock: &Lock) -> Result<()> {
        if lock.object != lock.commit {
            let tag = self.object(&lock.object, "tag")?;
            if !tag.starts_with(format!("object {}\ntype commit\n", lock.commit).as_bytes()) {
                return Err("E_REVISION".into());
            }
        }
        let commit = self.object(&lock.commit, "commit")?;
        if !commit.starts_with(format!("tree {}\n", lock.tree).as_bytes()) {
            return Err("E_REVISION".into());
        }
        Ok(())
    }

    // Git tree entries are mode, space, basename, NUL, then the binary ID.
    // Validate all paths and modes, but expose only documents to the renderer.
    fn documents(&mut self, tree: &str) -> Result<Documents> {
        let mut todo = vec![(String::new(), tree.to_owned())];
        let mut seen = BTreeSet::new();
        let mut files = Documents::new();
        while let Some((base, oid)) = todo.pop() {
            let bytes = self.object(&oid, "tree")?;
            let mut rest = bytes.as_slice();
            while !rest.is_empty() {
                let nul = rest.iter().position(|&c| c == 0).ok_or("E_HISTORY")?;
                let (mode, name) = std::str::from_utf8(&rest[..nul])?
                    .split_once(' ')
                    .ok_or("E_HISTORY")?;
                if !portable(name) || name.contains('/') {
                    return Err("E_HISTORY".into());
                }
                let path = format!("{base}{name}");
                if !seen.insert(path.to_ascii_lowercase()) {
                    return Err("E_ROUTE".into());
                }
                let (raw, tail) = rest[nul + 1..]
                    .split_at_checked(self.width / 2)
                    .ok_or("E_HISTORY")?;
                rest = tail;
                let id = raw.iter().map(|b| format!("{b:02x}")).collect::<String>();
                match mode {
                    "40000" => todo.push((format!("{path}/"), id)),
                    "100644" | "100755" => {
                        if let Some(relative) = path.strip_prefix("docs/") {
                            files.insert(relative.to_owned(), self.object(&id, "blob")?);
                        }
                    }
                    _ => return Err("E_HISTORY".into()),
                }
            }
        }
        Ok(files)
    }
}

pub(super) struct History {
    pub workspace: Workspace,
    pub versions: Vec<Documents>,
    pub digest: String,
}

pub(super) fn resolve(repo: &Path, operator: &Path, selection: &Selection) -> Result<History> {
    let width = match selection.format.as_str() {
        "sha1" => 40,
        "sha256" => 64,
        _ => return Err("E_POLICY".into()),
    };
    let mut names = BTreeSet::new();
    for lock in &selection.versions {
        let name = &lock.reference;
        if !name.starts_with("refs/tags/")
            || !portable(name)
            || name.contains("..")
            || name.split('/').any(|part| part.ends_with(".lock"))
            || !names.insert(name.to_ascii_lowercase())
            || ![&lock.object, &lock.commit, &lock.tree]
                .into_iter()
                .all(|id| object_id(id, width))
        {
            return Err("E_POLICY".into());
        }
        let resolved = read_ref(repo, name)?;
        if !object_id(&resolved, width) {
            return Err("E_HISTORY".into());
        }
        if resolved != lock.object {
            return Err("E_REVISION".into());
        }
    }

    let objects = repo.join("objects");
    if !objects.symlink_metadata()?.is_dir() || objects.join("info/alternates").try_exists()? {
        return Err("E_HISTORY".into());
    }
    // Git appends forward slashes to GIT_OBJECT_DIRECTORY. Windows verbatim
    // paths reject those separators. Only use the ordinary drive path when
    // it resolves back to the exact directory that we just checked.
    #[cfg(windows)]
    let objects = {
        let raw = objects.to_str().ok_or("E_HISTORY")?;
        let plain = Path::new(raw.strip_prefix(r"\\?\").unwrap_or(raw));
        if !plain.is_absolute() || plain.canonicalize()? != objects {
            return Err("E_HISTORY".into());
        }
        plain.to_owned()
    };
    let work = operator.join(".blodbok-history");
    fs::create_dir(&work)?;
    let workspace = Workspace(work.clone());
    fs::create_dir(work.join("refs"))?;
    fs::write(work.join("HEAD"), "ref: refs/heads/empty\n")?;
    fs::write(
        work.join("config"),
        format!(
            "[core]\nrepositoryFormatVersion = 1\nbare = true\n[extensions]\nobjectFormat = {}\n",
            selection.format
        ),
    )?;
    let git = || {
        let mut command = Command::new("git");
        command.current_dir(&work).env_clear();
        for name in ["PATH", "SystemRoot", "WINDIR"] {
            if let Some(value) = env::var_os(name) {
                command.env(name, value);
            }
        }
        let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", null)
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OBJECT_DIRECTORY", &objects)
            .args([
                "--no-replace-objects",
                "--git-dir=.",
                "-c",
                "core.hooksPath=disabled",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    };
    // Check object contents as well as the complete parent and tree graph.
    // Never use a ref, checkout, archive attribute, or revision expression here.
    if !git()
        .args([
            "fsck",
            "--strict",
            "--no-reflogs",
            "--no-dangling",
            "--no-progress",
        ])
        .args(selection.versions.iter().map(|lock| &lock.object))
        .status()?
        .success()
    {
        return Err("E_HISTORY".into());
    }
    let mut child = git()
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut reader = Reader {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        width,
    };
    let versions: Result<Vec<_>> = selection
        .versions
        .iter()
        .map(|lock| {
            reader.verify(lock)?;
            reader.documents(&lock.tree)
        })
        .collect();
    drop(reader);
    let status = child.wait()?;
    let versions = versions?;
    if !status.success() {
        return Err("E_HISTORY".into());
    }
    fs::write(
        work.join("selection"),
        serde_json::to_vec(&serde_json::to_value(selection)?)?,
    )?;
    let hash = git()
        .args(["hash-object", "--no-filters", "selection"])
        .stdout(Stdio::piped())
        .output()?;
    let digest = std::str::from_utf8(&hash.stdout)?.trim().to_owned();
    if !hash.status.success() || !object_id(&digest, width) {
        return Err("E_HISTORY".into());
    }
    Ok(History {
        workspace,
        versions,
        digest,
    })
}
