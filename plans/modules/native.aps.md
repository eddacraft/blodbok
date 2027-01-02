# Blood generator

| ID | Owner | Priority | Status |
| --- | --- | --- | --- |
| NATIVE | eddacraft | high | In Progress |

**Last reviewed:** 2027-01-01

## Purpose

Make Blood the primary generator. Preserve the Rust preview and its test suites until each dependent workflow has a verified replacement.

## In Scope

Source builds, public projects, validation, rendering and the transition of existing capabilities.

## Out of Scope

Deleting Rust, releasing archives or changing access to any collection.

## Verification contract

For performance comparisons, run both implementations on one runner against identical inputs, including writes and rebuilds. Use the [benchmark procedure](../../benchmarks/README.md). Check search anchors, assets, visible text and diagrams before interpreting timing. Keep private fixtures out of this repository. Reuse the native check jobs.

## Work Items

### NATIVE-001: Switch the default build

- **Status:** Merged: 2027-01-01
- **Intent:** Build and exercise the Blood CLI without invoking a Rust generator.
- **Expected Outcome:** The default build produces the Blood CLI. The demo and public publishing contracts pass. Unsupported policy requests fail before writing. The development archive includes its own notices and stays outside tag drafts.
- **Validation:** Run `just test`, extract and smoke-test `just package`, inspect linked libraries and run the existing native matrix. Record platform limits separately. Keep the Rust compatibility checks green.
- **Evidence:** [Native checks on b726b5d](https://github.com/eddacraft/blodbok/actions/runs/53098050939) passed on Linux, macOS and Windows. Both the local Linux x86-64 build and the extracted Blood 0.0.28 development archive passed 17 CLI and 23 publishing tests. The archive matched the job checksum and the eight documents matched Git or the pinned compiler. The binary needs glibc including GLIBC_ABI_DT_RELR. Switching back to the previous development binary rebuilt both manuals unchanged. This evidence covers the default build only. Recheck changed archives before distribution.

### NATIVE-002: Improve authoring and rendering

- **Status:** In Progress
- **Diagram evidence:** On Linux, `python3 scripts/test-diagram-worker.py` interrupted real workers during check and build. The parent reaped both, reported the page, timed out the stopped worker after four seconds and preserved the previous output. The paired example comparison matched 33 files and 71 search targets. Local preview and larger-project checks remain open.
- **Intent:** Close reader and authoring gaps in pure Blood.
- **Expected Outcome:** Local preview retains the last valid site on errors. Diagram processing has bounded execution. Highlighting and navigation work across the demo and a larger real project.
- **Validation:** Exercise failed rebuilds, resource limits, code spans, heading fragments, keyboard navigation and narrow viewports. Repeat the paired comparison after changes.
- **Dependencies:** NATIVE-001

### NATIVE-003: Verify governed publishing

- **Status:** In Progress
- **Intent:** Reimplement governed workflows in Blood before moving any private collection.
- **Expected Outcome:** The publication boundary, agent exports, versions, freshness, example verification and offline workflows meet their original obligations. Unsupported combinations fail closed.
- **Validation:** Replay the relevant NEXT fixtures and negative controls against Blood. Check private output separation and revocation independently before requesting adoption.
- **Dependencies:** NATIVE-001
- **Scope (2027-01-02):** [Lantern-only native qualification](../verification/offline/native.md) authorised. No consumer cutover, new approvals or release.
- **Evidence:** [Private Linux observation and reproduction](../../tests/native_lantern/README.md) passed for the pinned synthetic input. The general policy and distribution gates remain open.

### NATIVE-004: Qualify distribution

- **Status:** Draft
- **Intent:** Establish a separate Blood release decision.
- **Expected Outcome:** Native packages, checksums, provenance, licence inventory and a tested rollback path are available on each proposed platform.
- **Validation:** Rehearse the [release procedure](../../docs/release-runbook.md) against reviewed Blood inputs. Require separate approval before any tag or deployment.
- **Dependencies:** NATIVE-002, NATIVE-003
- **Preview exception (2027-01-01):** The operator approved v0.2.0-preview.4 source and one Linux x86-64 Blood archive for trusted public projects after rehearsal. This does not qualify other platforms, private collections or subsequent versions. The general distribution dependencies remain open.

### NATIVE-005: Move to newer Blood compilers

- **Status:** Draft
- **Intent:** Pick up compiler releases without surprises in the generator.
- **Expected Outcome:** A documented procedure updates the pinned version and every archive digest in `scripts/bootstrap.py`. A replacement for the predecessor's four-hourly release check is either approved with its cost or rejected.
- **Validation:** Run `just test` and the native matrix with the new compiler, then run the Benchmark workflow before and after the change.
- **Dependencies:** NATIVE-001

### NATIVE-006: Share public Markdown articles with edda-web

- **Status:** Merged: 2026-12-30
- **Intent:** Let authors reuse public article bodies without treating unsupported visibility metadata as prose.
- **Expected Outcome:** The [portable article example](../../docs/portable-markdown.md) builds with valid sibling links and fragments. The Blood CLI rejects leading TOML frontmatter during check, build and migration. A rejection preserves the previous site and creates no import.
- **Files:** blood/main.blood, scripts/tasks/test_cli.blood, README.md, docs/portable-markdown.md, CHANGELOG.md
- **Validation:** `just test` covers public links, native draft exclusion, TOML diagnostics, a preserved search index and migration refusal.
- **Local evidence:** Blood 0.0.26 with Clang 22 on Linux x86-64 passed the smoke checks and all 39 CLI and publishing tests. The same TOML draft initially passed validation as a searchable third page.
- **Merge evidence:** [PR 5](https://github.com/eddacraft/blodbok/pull/5) landed at `5f9ae49f5d253c18313d38b632aaa63ecaa25eb8a21c16c573d8d8a36955fc41`. [Branch CI](https://github.com/eddacraft/blodbok/actions/runs/52707585906) and [PR CI](https://github.com/eddacraft/blodbok/actions/runs/52707593689) passed all ten applicable checks across Linux, macOS and Windows. Both tag-only draft jobs were skipped.
- **Interoperability evidence:** With Blood 0.0.26 the generator rendered the [edda-web handbook](https://github.com/eddacraft/edda-web/pull/16) from 11 reviewed pages. The shared tutorial matched its standalone edda-web rendering on the title, three section IDs and four paragraphs. This is source compatibility evidence only. Existing release gates remain in force.

### NATIVE-007: Replace Make and migrate the development scripts

- **Status:** In Progress
- **Intent:** Give contributors and CI the same Just recipes. Use the pinned Blood compiler for development tools without introducing a second compiler installation.
- **Expected Outcome:** Plain `just` builds the Blood executable. Smoke and local Blood packaging require neither Cargo nor Node. Keep the two browser drivers isolated from ordinary builds and retain the Rust contracts and release boundary.
- **Files:** justfile, scripts/bootstrap.py, scripts/tasks/, .github/workflows/
- **Validation:** Apply the obligations below to the same revision. A failure blocks the change. Reuse Native checks and Benchmark. The three native runners now compile the tools. No new scheduled workflow.
- **Rollback:** Revert the migration as a unit, including the recipes, workflow calls, documentation and script sources. Discard generated tools before retesting.

| Obligation | Observable result | Verification |
| --- | --- | --- |
| TOOL-01 | Default, smoke, test, reference and package retain their prerequisites. | Inspect `just --dry-run package` and run the native matrix, including the two Rust contract suites on Linux. |
| TOOL-02 | Only verified archives reach extraction. Embedded demo and reader bytes are reproducible. | Reject a corrupt cached compiler and source. Exercise Windows archive extraction from a drive-letter checkout under Just. Compare generated files against the original generator on identical inputs. Run the diagram worker test. |
| TOOL-03 | Broken links, invalid sites and missing search anchors fail. | Smoke, example checks on both implementations and a negative fixture with a missing target. |
| TOOL-04 | Archives contain the right executable and notices. Invalid versions and tags fail. | Test a wrong tag, unpack and exercise each native archive, check SHA-256 sidecars and compare document bytes. Keep Blood outside Rust drafts. |
| TOOL-05 | Compare isolated project copies before and after timing. | Require identical paths, assets, search targets, anchors and diagrams. Check 5 warm-ups and 51 alternating samples per implementation with median and p95. |
| TOOL-06 | Preserve the standalone preview and synthetic benchmark. | Compare preview output with the prior helper on one example. Measure 11 rebuilds after one warm-up for the demo, 100 and 1,000 pages. |

**Linux verification, 1 January 2027.** With Blood 0.0.30 and Rust 1.100.0, the 17 CLI and 23 publishing tests passed against Blood and 137 tests passed in the Rust suite. The old and new generators produced identical embedded sources on the same inputs. The standalone preview matched byte for byte. The comparison matched 33 files and 71 search targets and reported 51 samples per binary. Corrupt cached archives, missing anchors, changed assets and mismatched tags were rejected. The Linux archive checksum passed. The native CI matrix remains the authority for platform behaviour and Linux worker interruption.
