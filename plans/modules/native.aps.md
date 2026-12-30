# Blood generator

| ID | Owner | Priority | Status |
| --- | --- | --- | --- |
| NATIVE | eddacraft | high | In Progress |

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

- **Status:** In Progress
- **Intent:** Build and exercise the Blood CLI without invoking a Rust generator.
- **Expected Outcome:** The default build produces the Blood CLI. The demo and public publishing contracts pass. Unsupported policy requests fail before writing. The development archive includes its own notices and stays outside tag drafts.
- **Validation:** Run `make test`, extract and smoke-test `make package`, inspect linked libraries and run the existing native matrix. Record platform limits separately. Keep the Rust compatibility checks green.

### NATIVE-002: Improve authoring and rendering

- **Status:** Draft
- **Intent:** Close reader and authoring gaps in pure Blood.
- **Expected Outcome:** Local preview retains the last valid site on errors. Diagram processing has bounded execution. Highlighting and navigation work across the demo and a larger real project.
- **Validation:** Exercise failed rebuilds, resource limits, code spans, heading fragments, keyboard navigation and narrow viewports. Repeat the paired comparison after changes.
- **Dependencies:** NATIVE-001

### NATIVE-003: Verify governed publishing

- **Status:** Draft
- **Intent:** Reimplement governed workflows in Blood before moving any private collection.
- **Expected Outcome:** The publication boundary, agent exports, versions, freshness, example verification and offline workflows meet their original obligations. Unsupported combinations fail closed.
- **Validation:** Replay the relevant NEXT fixtures and negative controls against Blood. Check private output separation and revocation independently before requesting adoption.
- **Dependencies:** NATIVE-001

### NATIVE-004: Qualify distribution

- **Status:** Draft
- **Intent:** Establish a separate Blood release decision.
- **Expected Outcome:** Native packages, checksums, provenance, licence inventory and a tested rollback path are available on each proposed platform.
- **Validation:** Rehearse the [release procedure](../../docs/release-runbook.md) against reviewed Blood inputs. Require separate approval before any tag or deployment.
- **Dependencies:** NATIVE-002, NATIVE-003

### NATIVE-005: Move to newer Blood compilers

- **Status:** Draft
- **Intent:** Pick up compiler releases without surprises in the generator.
- **Expected Outcome:** A documented procedure updates the pinned version and every archive digest in `scripts/build.mjs`. A replacement for the predecessor's four-hourly release check is either approved with its cost or rejected.
- **Validation:** Run `make test` and the native matrix with the new compiler, then run the Benchmark workflow before and after the change.
- **Dependencies:** NATIVE-001
