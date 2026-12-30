//! A private host double with one cache shared across all tenants, mounts and
//! output kinds. The independently current authority accompanies every read.
use super::{
    fixture::{Case, Files, git},
    oracle::manifest,
};
use blodbok_docs::PublicationScope;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const NOW: u64 = 1_798_329_600;

#[derive(Clone, Copy)]
struct Access {
    signed_in: bool,
    licensed: bool,
    expiry: u64,
    revoked: bool,
}
const GRANT: Access = Access {
    signed_in: true,
    licensed: true,
    expiry: NOW + 30,
    revoked: false,
};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Generation {
    scope: PublicationScope,
    digest: String,
    configuration: String,
}

impl Generation {
    fn new(case: &Case) -> Self {
        Self {
            scope: serde_json::from_value(case.selection["scope"].clone()).unwrap(),
            digest: git(
                &case.repo,
                &["hash-object", "--stdin"],
                case.selection.to_string().as_bytes(),
            ),
            configuration: json!([case.selection, case.current, case.historical]).to_string(),
        }
    }

    fn partition(&self) -> (&str, &str, &str) {
        (
            &self.scope.collection,
            &self.scope.audience,
            &self.scope.mount,
        )
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    generation: Arc<Generation>,
    version: String,
    destination: String,
    kind: &'static str,
}

// Compare the set-valued grants regardless of order. All other fields
// (including the ordered lock list and asset bindings) are exact.
fn normalize(doc: &mut Value) {
    if let Some(bindings) = doc["bindings"].as_array_mut() {
        for row in bindings {
            for name in ["styles", "diagrams"] {
                if row[name].is_null() {
                    row[name] = json!([]);
                }
            }
            if row.get("alias").is_none() {
                row["alias"] = Value::Null;
            }
        }
    }
    if doc["policy"]["absentAssets"].is_null() {
        doc["policy"]["absentAssets"] = json!([]);
    }
    for list in doc["policy"].as_object_mut().unwrap().values_mut() {
        list.as_array_mut().unwrap().sort_by_key(Value::to_string);
    }
}

struct Read<'a> {
    case: &'a Case,
    files: &'a Files,
    actual: Value,
    stored: PublicationScope,
    expected: Arc<Generation>,
    matches: bool,
}

impl<'a> Read<'a> {
    fn new(case: &'a Case, files: &'a Files) -> Self {
        let expected = Arc::new(Generation::new(case));
        let mut actual = manifest(files);
        let stored = serde_json::from_value(actual["selection"]["scope"].clone()).unwrap();
        let mut current = case.current.clone();
        let mut historical = case.historical.clone();
        normalize(&mut current);
        normalize(&mut actual["current"]);
        for archive in [&mut historical, &mut actual["archive"]] {
            for version in archive["snapshots"].as_array_mut().unwrap() {
                normalize(version);
            }
        }
        let matches = actual["selection"] == case.selection
            && actual["lockDigest"] == expected.digest
            && actual["current"] == current
            && actual["archive"] == historical;
        Self {
            case,
            files,
            actual,
            stored,
            expected,
            matches,
        }
    }

    fn key(&self, path: &str) -> Key {
        let suffix = path.strip_prefix("site/").unwrap_or_default();
        let version = suffix.split_once('/').map_or("default", |(label, _)| label);
        let kind = if suffix.ends_with("llms.txt") {
            "index"
        } else if suffix.ends_with("llms-full.txt") {
            "aggregate"
        } else if suffix.ends_with(".md") {
            "markdown"
        } else if suffix.ends_with(".html") {
            "html"
        } else if suffix.ends_with(".xml") {
            "discovery"
        } else if suffix.ends_with("search.json") {
            "search"
        } else {
            "asset"
        };
        Key {
            generation: self.expected.clone(),
            version: version.to_owned(),
            destination: path.to_owned(),
            kind,
        }
    }

    fn permitted(&self, key: &Key) -> bool {
        let path = &key.destination;
        if !self.files.contains_key(path) {
            return false;
        }
        if key.version == "default" {
            return path == "site/index.html";
        }
        let Some(relative) = path.strip_prefix(&format!("site/{}/", key.version)) else {
            return false;
        };
        let Some(slot) = ["v1", "v2"].iter().position(|label| **label == key.version) else {
            return false;
        };
        let snapshot = &self.case.historical["snapshots"][slot];
        let now = &self.case.current["policy"];
        let then = &snapshot["policy"];
        let both = |field: &str, id: &str| {
            [then, now]
                .iter()
                .all(|p| p[field].as_array().unwrap().iter().any(|s| s == id))
        };
        let version = &self.actual["versions"][&key.version];
        let root = format!("{}{}/", self.expected.scope.mount, key.version);
        let route = format!("{root}{relative}");
        let agents = matches!(key.kind, "index" | "aggregate" | "markdown");
        if agents && (self.case.selection["agent"] != true || !both("enabled", "agent")) {
            return false;
        }
        if relative.starts_with("assets/media/") || relative.starts_with("assets/diagram-") {
            return snapshot["bindings"].as_array().unwrap().iter().any(|row| {
                let id = row["id"].as_str().unwrap();
                let Some(file) = row["path"].as_str() else {
                    return false;
                };
                let asset = &version["assets"][file];
                asset["assets"] == true && asset["route"] == route && both("approvedAssets", id)
            });
        }
        if relative.starts_with("assets/") || relative == "404.html" {
            return true;
        }
        version["records"]
            .as_object()
            .unwrap()
            .iter()
            .any(|(id, row)| {
                if row["html"] != true || !both("grant", id) || !both("enabled", "html") {
                    return false;
                }
                let url = row["route"].as_str().unwrap();
                match relative {
                    "llms.txt" | "llms-full.txt" => row["agent"] == true,
                    "sitemap.xml" => row["sitemap"] == true && both("enabled", "sitemap"),
                    "atom.xml" | "rss.xml" => row["feed"] == true && both("enabled", "feed"),
                    _ if agents => row["agent"] == true && route == format!("{url}index.md"),
                    _ if relative.starts_with("old-") => {
                        row["alias"] == true
                            && both("enabled", "alias")
                            && relative == format!("old-{id}/index.html")
                    }
                    _ => route == format!("{url}index.html"),
                }
            })
    }
}

#[derive(Default)]
pub struct Host {
    cache: BTreeMap<Key, (Key, Arc<Vec<u8>>)>,
}

impl Host {
    fn read(
        &mut self,
        input: &Read<'_>,
        path: &str,
        access: Access,
    ) -> Result<Arc<Vec<u8>>, &'static str> {
        let key = input.key(path);
        let scope = &input.expected.scope;
        if scope.audience != "public"
            && (!access.signed_in
                || access.expiry <= NOW
                || access.revoked
                || (scope.audience == "licensed" && !access.licensed))
        {
            return Err("E_DENIED");
        }
        input.stored.verify(scope)?;
        if !input.matches {
            return Err("E_REVISION");
        }
        if !input.permitted(&key) {
            return Err("E_DENIED");
        }
        let (binding, data) = self
            .cache
            .entry(key.clone())
            .or_insert_with(|| (key.clone(), Arc::new(input.files[path].clone())));
        if binding != &key || **data != input.files[path] {
            return Err("E_REVISION");
        }
        Ok(data.clone())
    }

    fn retire(&mut self, current: &Generation) {
        let before = self.cache.clone();
        self.cache.retain(|key, _| {
            key.generation.partition() != current.partition() || *key.generation == *current
        });
        for (key, (_, bytes)) in before {
            if key.generation.partition() != current.partition() {
                assert!(Arc::ptr_eq(&bytes, &self.cache[&key].1));
            } else if *key.generation != *current {
                assert!(!self.cache.contains_key(&key));
            }
        }
    }

    pub fn exercise(&mut self, case: &Case, files: &Files) {
        let input = Read::new(case, files);
        self.retire(&input.expected);
        for (path, bytes) in files.iter().filter(|(name, _)| name.starts_with("site/")) {
            if input.expected.scope.audience != "public" {
                let anonymous = Access {
                    signed_in: false,
                    ..GRANT
                };
                assert!(matches!(
                    self.read(&input, path, anonymous),
                    Err("E_DENIED")
                ));
            }
            let cold = self.read(&input, path, GRANT).unwrap();
            assert!(cold.as_ref() == bytes);
            let warm = self.read(&input, path, GRANT).unwrap();
            assert!(Arc::ptr_eq(&cold, &warm));
            if input.expected.scope.audience != "public" {
                for access in [
                    Access {
                        signed_in: false,
                        ..GRANT
                    },
                    Access {
                        expiry: NOW,
                        ..GRANT
                    },
                    Access {
                        revoked: true,
                        ..GRANT
                    },
                ] {
                    assert!(matches!(self.read(&input, path, access), Err("E_DENIED")));
                }
                assert_eq!(
                    self.read(
                        &input,
                        path,
                        Access {
                            licensed: false,
                            ..GRANT
                        }
                    )
                    .is_ok(),
                    input.expected.scope.audience == "signed-in"
                );
            }
        }
        for label in ["v1", "v2"] {
            for path in [
                "draft/index.html",
                "held/index.html",
                "direct/index.md",
                "old-link/index.html",
                "two/index.html",
                "one/index.html",
                "moved/index.html",
                "index.html",
                "llms.txt",
                "llms-full.txt",
                "assets/media/held.svg",
                "assets/media/badge.svg",
                "assets/media/icon.svg",
                "assets/media/unused.svg",
                "assets/media/fonts/regular.woff2",
                "assets/diagram-0.svg",
            ] {
                let file = format!("site/{label}/{path}");
                if !files.contains_key(&file) {
                    assert!(matches!(self.read(&input, &file, GRANT), Err("E_DENIED")));
                }
            }
        }
        assert!(matches!(
            self.read(&input, "manifest.json", GRANT),
            Err("E_DENIED")
        ));
    }

    pub fn badge_denial(&mut self, case: &Case, files: &Files, historical_only: bool) {
        let read = Read::new(case, files);
        for (path, still_authorised) in [
            ("site/v1/assets/media/badge.svg", false),
            ("site/v2/assets/media/icon.svg", historical_only),
        ] {
            let key = read.key(path);
            assert_eq!(read.permitted(&key), still_authorised);
            // Even the sibling with both grants stays unavailable until the
            // set as a whole has been classified and published successfully.
            assert!(matches!(self.read(&read, path, GRANT), Err("E_REVISION")));
        }
        self.withheld(case, files);
    }

    pub fn withheld(&mut self, case: &Case, files: &Files) {
        let read = Read::new(case, files);
        for path in files.keys().filter(|name| name.starts_with("site/")) {
            assert!(matches!(self.read(&read, path, GRANT), Err("E_REVISION")));
        }
        self.retire(&read.expected);
        assert!(
            self.cache
                .keys()
                .all(|key| key.generation.partition() != read.expected.partition())
        );
    }
}

impl Host {
    pub fn stale_controls(&mut self, case: &Case, prior: &Files, current: &Files) {
        let input = Read::new(case, current);
        let path = "site/v1/llms.txt";
        let key = input.key(path);
        let old = self
            .cache
            .iter()
            .find(|(k, _)| {
                k.generation.partition() == input.expected.partition() && k.destination == path
            })
            .unwrap()
            .1
            .clone();
        assert!(old.1.as_ref() == &prior[path] && old.1.as_ref() != &current[path]);
        self.retire(&input.expected);
        assert!(self.read(&input, path, GRANT).unwrap().as_ref() == &current[path]);
        let mut stale = current.clone();
        stale.insert("manifest.json".into(), prior["manifest.json"].clone());
        let stale = Read::new(case, &stale);
        assert!(matches!(self.read(&stale, path, GRANT), Err("E_REVISION")));
        // Keep scope and destination fixed and replace only the positive value
        // in the current slot with the one previously served at S1/P1.
        assert!(self.read(&input, path, GRANT).unwrap().as_ref() == &current[path]);
        self.cache.insert(key.clone(), old);
        assert!(matches!(self.read(&input, path, GRANT), Err("E_REVISION")));
        self.cache.remove(&key);
        assert!(self.read(&input, path, GRANT).unwrap().as_ref() == &current[path]);
    }

    pub fn interrupted(&mut self, case: &Case, old: &Files) {
        let blocker = case.operator.join(".blodbok-building");
        std::fs::create_dir(&blocker).unwrap();
        case.reject("replacement", "E_REPLACE");
        assert!(case.bundle() == *old);
        assert!(blocker.read_dir().unwrap().next().is_none());
        // Try cold and warm reads of the actual prior directory before retry.
        let on_disk = case.bundle();
        Host::default().withheld(case, &on_disk);
        self.withheld(case, &on_disk);
        assert!(
            !self.cache.is_empty(),
            "neighbouring warm partition was evicted"
        );
        std::fs::remove_dir(blocker).unwrap();
    }

    pub fn with_neighbour() -> Self {
        let mut host = Host::default();
        let case = Case::at("sha256", "west", "licensed", "/manual/", "base");
        case.accept();
        host.exercise(&case, &case.checked(super::oracle::State::Initial));
        host
    }
}
