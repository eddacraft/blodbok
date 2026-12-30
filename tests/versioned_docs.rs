//! NEXT-006@1. Synthetic local Git history and a separate operator authority.
#[path = "versioned_docs/fixture.rs"]
mod fixture;
#[path = "versioned_docs/host.rs"]
mod host;
use host::Host;
#[path = "versioned_docs/oracle.rs"]
mod oracle;
use fixture::{Case, git};
use oracle::State;
use serde_json::json;
use std::fs;

fn accepted(name: &str) {
    println!("NEXT-006/{name} accepted");
}

fn rejected(name: &str, phase: &str, code: &str) {
    println!("refusal {name} during {phase}");
    println!("NEXT-006/{name} rejected {code}");
}

#[test]
fn version_collision() {
    let mut case = Case::new();
    case.accept();
    accepted("collision-twin");
    for destination in [
        "V1",
        "v1",
        "v1/",
        "v1/index.html",
        "index.html",
        "assets",
        "LLMS.txt",
        "v1.",
        "v1/../v1",
    ] {
        case.selection["versions"][1]["destination"] = json!(destination);
        case.reject("routing", "E_ROUTE");
    }
    rejected("collision", "routing", "E_ROUTE");

    // Reserving an agent endpoint cannot depend on the current opt-in. It
    // would turn a withdrawn export into a redirect under the same URL.
    let mut case = Case::new();
    case.selection["agent"] = json!(false);
    case.accept();
    for path in [
        "/LLMS.txt/",
        "/llms-full.txt/sub/",
        "/index.md/",
        "/one/index.html/",
        "/one/index.md/",
        "/assets/",
        "/con.svg/",
    ] {
        let first = case.historical["snapshots"][0]["bindings"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| row["id"] == "first")
            .unwrap();
        first["alias"] = json!(path);
        case.reject("routing", "E_ROUTE");
    }
}

#[test]
fn version_moved() {
    for format in ["sha1", "sha256"] {
        let mut case = Case::at(format, "east", "public", "/", "base");
        let original = case.selection["versions"].clone();
        let commit = original[0]["commit"].as_str().unwrap();
        let new_tag=git(&case.repo,&["hash-object","-t","tag","-w","--stdin"],
            format!("object {commit}\ntype commit\ntag v1\ntagger blodbok Fixture <fixture@example.invalid> 1798329600 +0000\n\nReplacement\n").as_bytes());
        assert_eq!(
            git(
                &case.repo,
                &["rev-parse", &format!("{new_tag}^{{commit}}")],
                &[]
            ),
            commit
        );
        assert_ne!(new_tag, original[0]["object"]);
        for (name, label, oid) in [
            ("moved", "v2", commit),
            ("wrong-tag-object", "v1", &new_tag),
        ] {
            case.accept();
            let path = case.repo.join("refs/tags").join(label);
            let previous = fs::read(&path).unwrap();
            fs::write(&path, format!("{oid}\n")).unwrap();
            case.reject("resolution", "E_REVISION");
            fs::write(&path, previous).unwrap();
            println!("resolution {format} {name} accepted original, refused changed ref");
        }
        for field in ["commit", "tree"] {
            case.selection["versions"][1][field] = original[0][field].clone();
            case.reject("resolution", "E_REVISION");
            case.selection["versions"] = original.clone();
        }
    }
    for name in ["moved", "wrong-tag-object"] {
        accepted(&format!("{name}-twin"));
        rejected(name, "resolution", "E_REVISION");
    }
}

#[test]
fn version_unknown() {
    for format in ["sha1", "sha256"] {
        let mut case = Case::at(format, "west", "signed-in", "/manual/", "base");
        let lock = &case.selection["versions"][0];
        let commit = lock["commit"].as_str().unwrap();
        let object = |id: &str| case.repo.join("objects").join(&id[..2]).join(&id[2..]);
        let path = |file: &str| {
            object(&git(
                &case.repo,
                &["rev-parse", &format!("{commit}:{file}")],
                &[],
            ))
        };
        for (name, file) in [
            ("unknown", case.repo.join("refs/tags/v1")),
            ("subtree", path("docs")),
            ("missing-blob", path("docs/one.md")),
            (
                "missing-tag-object",
                object(lock["object"].as_str().unwrap()),
            ),
            ("missing-commit", object(commit)),
            ("root-tree", object(lock["tree"].as_str().unwrap())),
        ] {
            case.accept();
            let backup = case.operator.join("removed");
            fs::rename(&file, &backup).unwrap();
            case.reject("resolution", "E_HISTORY");
            fs::rename(backup, file).unwrap();
            println!("resolution {format} {name} clean twin, then missing input");
        }
        // Preserve the expected name of a required blob but substitute
        // another valid Git blob. Connectivity alone cannot detect this.
        let first = path("docs/one.md");
        fs::rename(&first, case.operator.join("original")).unwrap();
        fs::copy(path("docs/two.md"), &first).unwrap();
        case.reject("resolution", "E_HISTORY");
        fs::rename(&first, case.operator.join("other")).unwrap();
        fs::rename(case.operator.join("original"), first).unwrap();

        // Exercise packed refs and require an unselected parent as well.
        let ancestor = object(commit);
        fs::rename(
            object(lock["object"].as_str().unwrap()),
            case.operator.join("tag"),
        )
        .unwrap();
        fs::remove_file(case.repo.join("refs/tags/v1")).unwrap();
        git(&case.repo, &["pack-refs", "--all"], &[]);
        case.selection["versions"].as_array_mut().unwrap().remove(0);
        case.current["versions"] = case.selection["versions"].clone();
        case.historical["snapshots"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        case.accept();
        fs::rename(ancestor, case.operator.join("parent")).unwrap();
        case.reject("resolution", "E_HISTORY");
    }
    let mut exact = Case::new();
    exact.accept();
    exact.selection["versions"][0]["reference"] = json!("refs/tags/V1");
    exact.reject("resolution", "E_HISTORY");
    exact.selection["versions"][0]["reference"] = json!("refs/tags/v1");
    let stale = exact.repo.join("refs/tags/v1");
    let approved = exact.selection["versions"][0]["object"].as_str().unwrap();
    fs::write(&stale, format!("{approved}  \n")).unwrap();
    exact.reject("resolution", "E_HISTORY");

    for name in [
        "unknown",
        "subtree",
        "missing-blob",
        "missing-tag-object",
        "missing-commit",
    ] {
        accepted(&format!("{name}-twin"));
        rejected(name, "resolution", "E_HISTORY");
    }
}

#[test]
fn version_policy() {
    let mut case = Case::new();
    let historical = case.historical.clone();
    let current = case.current.clone();
    for name in [
        "policy",
        "no-h2",
        "no-current",
        "no-identity",
        "duplicate",
        "wrong-scope",
    ] {
        case.accept();
        accepted(&format!("{name}-twin"));
        let snapshots = &mut case.historical["snapshots"];
        match name {
            "policy" | "no-h2" => {
                snapshots
                    .as_array_mut()
                    .unwrap()
                    .remove(usize::from(name == "no-h2"));
            }
            "no-current" => case.current = json!(null),
            "no-identity" => {
                snapshots[0]["bindings"].as_array_mut().unwrap().remove(0);
            }
            "duplicate" => {
                let bindings = snapshots[0]["bindings"].as_array_mut().unwrap();
                bindings.push(bindings[0].clone());
            }
            "wrong-scope" => snapshots[0]["scope"]["audience"] = json!("licensed"),
            _ => unreachable!(),
        }
        case.reject("classification", "E_POLICY");
        rejected(name, "classification", "E_POLICY");
        case.historical = historical.clone();
        case.current = current.clone();
    }
    case.selection["scope"]["audience"] = json!("unknown");
    case.reject("classification", "E_AUDIENCE");
    case.selection["scope"] = current["scope"].clone();

    // Independently missing or conflicting authority must fail closed even
    // when the resulting path would otherwise produce a valid site.
    for defect in 0..9 {
        let snapshot = &mut case.historical["snapshots"][0];
        match defect {
            0 => case.current["scope"]["source"] = json!("S2"),
            1 => snapshot["scope"]["policy"] = json!("H2"),
            2 => snapshot["lock"]["object"] = historical["snapshots"][1]["lock"]["object"].clone(),
            3 => snapshot["policy"]["grant"]
                .as_array_mut()
                .unwrap()
                .push(json!("first")),
            4 => case.current["policy"]["deny"]
                .as_array_mut()
                .unwrap()
                .push(json!("first")),
            5 => case.current["policy"]["deniedAssets"] = json!([]),
            6 => snapshot["bindings"][0]["path"] = snapshot["bindings"][1]["path"].clone(),
            7 => {
                let row = snapshot["bindings"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|row| row["path"].is_null())
                    .unwrap();
                row.as_object_mut().unwrap().remove("path");
            }
            8 => {
                let rows = snapshot["bindings"].as_array_mut().unwrap();
                let a = rows.iter().position(|row| row["id"] == "first").unwrap();
                let b = rows.iter().position(|row| row["id"] == "home").unwrap();
                rows[a]["path"] = json!("index.md");
                rows[b]["path"] = json!("one.md");
            }
            _ => unreachable!(),
        }
        case.reject("classification", "E_POLICY");
        case.historical = historical.clone();
        case.current = current.clone();
    }
}

#[test]
fn version_historical_code() {
    let case = Case::new();
    case.accept();
    let baseline = case.bundle();
    // Install inert tripwires outside history. No historical command, policy
    // or checkout configuration can legitimately reach either one.
    let marker = case.operator.join("invoked");
    let bin = case.operator.join("bin");
    fs::create_dir(&bin).unwrap();
    let trap = bin.join("synthetic.unapproved");
    fs::write(&trap, b"#!/bin/sh\necho called >> \"$FJ_IGNORED\"\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&trap, fs::Permissions::from_mode(0o700)).unwrap();
    }
    fs::write(
        bin.join("synthetic.unapproved.cmd"),
        b"@echo called >> \"%FJ_IGNORED%\"\r\n",
    )
    .unwrap();
    fs::create_dir(case.repo.join("hooks")).unwrap();
    fs::copy(&trap, case.repo.join("hooks/post-checkout")).unwrap();
    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let replace = case.repo.join("refs/replace");
    fs::create_dir(&replace).unwrap();
    let locks = &case.selection["versions"];
    fs::write(
        replace.join(locks[0]["commit"].as_str().unwrap()),
        locks[1]["commit"].as_str().unwrap(),
    )
    .unwrap();
    fs::write(case.repo.join("config"), "not valid Git configuration\n").unwrap();
    let output = case
        .command()
        .env("PATH", path)
        .env("FJ_IGNORED", &marker)
        .env("GIT_CONFIG_GLOBAL", case.repo.join("config"))
        .env("GIT_DIR", &case.operator)
        .env("GIT_OBJECT_DIRECTORY", &case.operator)
        .output()
        .unwrap();
    case.assert_success(output);
    assert!(!marker.exists());
    assert!(case.bundle() == baseline);
    for (name, data) in baseline
        .iter()
        .filter(|(name, _)| name.starts_with("site/"))
    {
        let text = String::from_utf8_lossy(data);
        for denied in [
            "historical.invalid",
            "synthetic.unapproved",
            "-historical",
            "-denied",
        ] {
            assert!(!name.contains(denied) && !text.contains(denied));
        }
    }
    println!("historical command and checkout hook invocations 0, unchanged output");
    accepted("historical-code");
}

#[test]
fn version_default() {
    for mount in ["/", "/manual/"] {
        let mut case = Case::at("sha256", "east", "licensed", mount, "base");
        case.accept();
        let mut host = Host::default();
        let warm = case.checked(State::Initial);
        host.exercise(&case, &warm);
        let entry = case.text("index.html");
        assert!(entry.contains(&format!("url={mount}v2/\"")));
        assert!(!entry.contains("v1"));
        let switch = |name: &str| {
            let html = case.text(name);
            html.split_once("<nav aria-label=\"Versions\">")
                .unwrap()
                .1
                .split_once("</nav>")
                .unwrap()
                .0
                .to_owned()
        };
        let first = switch("v1/one/index.html");
        assert!(first.contains(&format!(r#"href="{mount}v2/moved/""#)));
        assert!(switch("v2/moved/index.html").contains(&format!(r#"href="{mount}v1/one/""#)));
        let second = switch("v1/two/index.html");
        assert!(second.contains("v2 unavailable"));
        assert!(second.contains(&format!(r#"href="{mount}v2/""#)));
        assert_eq!(second.matches("href=").count(), 1);
        assert!(
            !second.contains("second") && !second.contains("two/") && !second.contains("title")
        );
        assert!(
            !case
                .text("v1/direct/index.html")
                .contains("aria-label=\"Versions\"")
        );
        case.selection["default"] = json!("v1");
        case.accept();
        assert!(
            case.text("index.html")
                .contains(&format!("url={mount}v1/\""))
        );
        case.selection["default"] = json!("v2");
        case.step("S2/P3");
        case.accept();
        host.withheld(&case, &warm);
        host.exercise(&case, &case.checked(State::Empty));
        let empty = case.text("index.html");
        assert!(empty.contains("unavailable"));
        for denied in ["href", "url", "title", "v1", "v2", "-home", "refresh"] {
            assert!(!empty.contains(denied));
        }
    }
    accepted("default");
    accepted("no-default");
}

fn matrix(variant: &str, mut observe: impl FnMut(Case)) {
    for format in ["sha1", "sha256"] {
        for collection in ["east", "west"] {
            for audience in ["public", "signed-in", "licensed"] {
                for mount in ["/", "/manual/"] {
                    observe(Case::at(format, collection, audience, mount, variant));
                }
            }
        }
    }
}

#[test]
fn version_tags() {
    for variant in ["base", "pair"] {
        matrix(variant, |case| {
            case.accept();
            let baseline = case.checked(State::Initial);
            case.accept();
            assert!(
                case.bundle() == baseline,
                "rebuilding the same lock changed output bytes"
            );
        });
    }
    for format in ["sha1", "sha256"] {
        let case = Case::at(format, "west", "licensed", "/manual/", "base");
        case.accept();
        let baseline = case.checked(State::Initial);
        // The first Git operation follows all ref comparisons. Move the
        // fixture ref synchronously there, before Git traverses any objects.
        // No polling window depends on the test thread being scheduled.
        let bin = case.operator.join("witness");
        fs::create_dir(&bin).unwrap();
        let git = if cfg!(windows) { "git.exe" } else { "git" };
        let path = std::env::var_os("PATH").unwrap();
        let real = std::env::split_paths(&path)
            .filter(|p| p.is_absolute())
            .map(|p| p.join(git))
            .find(|p| p.is_file())
            .expect("Git executable");
        let tag = case.repo.join("refs/tags/v2");
        let next = case.selection["versions"][0]["commit"].as_str().unwrap();
        assert_ne!(fs::read_to_string(&tag).unwrap().trim(), next);
        let built = std::process::Command::new("rustc")
            .args(["--edition=2024", "tests/versioned_docs/pinned_git.rs", "-o"])
            .arg(bin.join(git))
            .env("FIXTURE_GIT", real)
            .env("FIXTURE_OPERATOR", &case.operator)
            .env("FIXTURE_TAG", &tag)
            .env("FIXTURE_NEXT", next)
            .status()
            .unwrap();
        assert!(built.success());
        let paths = std::iter::once(bin).chain(std::env::split_paths(&path));
        let output = case
            .command()
            .env("PATH", std::env::join_paths(paths).unwrap())
            .output()
            .unwrap();
        case.assert_success(output);
        assert_eq!(fs::read_to_string(&tag).unwrap(), next);
        assert!(case.bundle() == baseline);
        case.reject("resolution", "E_REVISION");
    }
    println!(
        "48 complete sets, repeated bytes and post-resolution movement in both object formats"
    );
    accepted("tags");
    accepted("discovery");
}

#[test]
fn version_mounted_agent() {
    let mut host = Host::default();
    for variant in ["base", "pair"] {
        matrix(variant, |mut case| {
            let authority = case.authority();
            case.accept();
            let original = case.checked(State::Initial);
            host.exercise(&case, &original);
            for (control, expected) in [
                ("H1-B", State::HistoricalOff),
                ("P6", State::CurrentOff),
                ("opt-out", State::OptOut),
            ] {
                case.restore(&authority);
                if control == "opt-out" {
                    case.selection["agent"] = json!(false);
                } else {
                    case.control(control);
                }
                host.withheld(&case, &original);
                case.accept();
                let result = case.checked(expected);
                for (name, data) in original.iter().filter(|(p, _)| p.ends_with(".html")) {
                    assert!(result[name] == *data);
                }
                host.exercise(&case, &result);
            }
        });
    }
    println!(
        "48 sets with both indexes and every link, then historical, current and request opt-outs"
    );
    accepted("mounted-agent");
    accepted("historical-agent-disabled");
    accepted("current-agent-disabled");
}

#[test]
fn version_grant() {
    let mut host = Host::default();
    for variant in ["base", "pair"] {
        matrix(variant, |mut case| {
            let authority = case.authority();
            case.control("H1-C");
            case.accept();
            host.exercise(&case, &case.checked(State::HistoricalDeny));
            for (control, unused) in [
                ("H1-A", State::HistoricalAssetOff),
                ("P5", State::CurrentAssetOff),
            ] {
                case.restore(&authority);
                case.accept();
                let original = case.checked(State::Initial);
                host.exercise(&case, &original);
                case.control(control);
                if !case.pair {
                    case.accept();
                    host.exercise(&case, &case.checked(unused));
                    continue;
                }
                case.reject("classification", "E_ASSET");
                host.badge_denial(&case, &case.bundle(), control == "H1-A");
                case.restore(&authority);
                case.revision(if control == "H1-A" { "H1-R" } else { "P5-R" });
                case.accept();
                let restored = case.checked(State::Initial);
                assert!(
                    original
                        .iter()
                        .filter(|(p, _)| p.starts_with("site/"))
                        .all(|(path, data)| restored[path] == *data)
                );
                host.exercise(&case, &restored);
            }
        });
    }
    // Independent operator restrictions must also suppress a source that
    // has no draft or unlisted front matter in the locked blob.
    for now in [true, false] {
        for restriction in ["directOnly", "draft"] {
            let mut case = Case::new();
            let policy = if now {
                &mut case.current["policy"]
            } else {
                &mut case.historical["snapshots"][0]["policy"]
            };
            policy[restriction]
                .as_array_mut()
                .unwrap()
                .push(json!("first"));
            case.accept();
            let files = case.bundle();
            let m = oracle::manifest(&files);
            for label in ["v1", "v2"] {
                let record = &m["versions"][label]["records"]["first"];
                if label == "v2" && !now {
                    assert_eq!(record["reason"], "listed");
                    continue;
                }
                let direct = restriction == "directOnly";
                assert_eq!(
                    record["reason"],
                    if direct { "direct-only" } else { "draft" }
                );
                assert_eq!(record["html"], direct);
                assert_eq!(record["agent"], false);
                assert!(
                    !case
                        .text(&format!("{label}/llms-full.txt"))
                        .contains("-first")
                );
                let route = if label == "v1" { "one" } else { "moved" };
                let path = format!("{label}/{route}/index.html");
                assert_eq!(files.contains_key(&format!("site/{path}")), direct);
                if direct {
                    assert!(case.text(&path).contains("noindex"));
                }
            }
        }
    }
    accepted("grant");
    for name in ["deny-asset", "current-asset"] {
        accepted(&format!("{name}-twin"));
        rejected(name, "classification", "E_ASSET");
    }
}

#[test]
fn version_revoked() {
    let mut host = Host::with_neighbour();
    matrix("base", |mut case| {
        case.accept();
        let initial = case.checked(State::Initial);
        oracle::independent_controls(&case, &initial);
        host.exercise(&case, &initial);
        case.accept();
        assert!(case.bundle() == initial);
        host.exercise(&case, &initial);

        case.step("S2/P1");
        case.accept();
        let removed = case.checked(State::Removed);
        host.stale_controls(&case, &initial, &removed);
        host.exercise(&case, &removed);

        case.step("S2/P2");
        host.withheld(&case, &removed);
        case.accept();
        let denied = case.checked(State::Denied);
        host.exercise(&case, &denied);

        case.step("S2/P3");
        host.interrupted(&case, &denied);
        case.accept();
        let empty = case.checked(State::Empty);
        host.exercise(&case, &empty);
        assert!(!case.text("index.html").contains("href"));
    });
    println!(
        "24 base scopes, source removal, policy denial, cold and warm refusal, intact neighbours and successful retry"
    );
    accepted("revoked");
    for name in ["stale-manifest", "stale-cache"] {
        accepted(&format!("{name}-twin"));
        rejected(name, "lookup", "E_REVISION");
    }
    accepted("home-swap-twin");
    rejected("home-swap", "replacement", "E_REPLACE");
}

#[test]
fn version_revoked_agent() {
    let mut host = Host::with_neighbour();
    matrix("pair", |mut case| {
        case.accept();
        let original = case.checked(State::Initial);
        host.exercise(&case, &original);
        case.step("S1/P4");
        case.accept();
        let control = case.checked(State::RevokedFirst);
        host.exercise(&case, &control);

        // Reset this isolated simulation and change only swap availability.
        case.step("S1/P1");
        case.accept();
        assert!(case.bundle() == original);
        host.exercise(&case, &original);
        case.step("S1/P4");
        host.interrupted(&case, &original);
        case.accept();
        let recovered = case.checked(State::RevokedFirst);
        assert!(recovered == control);
        host.exercise(&case, &recovered);
    });
    println!(
        "24 independent pairs, prior indexes, first and badge withheld on cold and warmed reads before recovery"
    );
    accepted("revoked-agent-twin");
    rejected("revoked-agent", "replacement", "E_REPLACE");
}
