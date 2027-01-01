# blodbok delivery plan

## Overview

blodbok turns Markdown into searchable documentation. Blood is the primary implementation and the Rust build is the compatibility preview. This plan holds the open generator work.

It continues the plan from the predecessor repository, `eddacraft/fjord`, and keeps the same item IDs. Completed items, reviews and approvals stay there as the historical record. The move changed no item status and granted no new authority.

## Problem & Success Criteria

**Problem:** Blood builds public sites, but live reload, governed publishing, agent exports, freshness checks, verified examples and versioned docs still need the Rust build.

**Success Criteria:**

- [ ] Each workflow that depends on the Rust build has a verified Blood replacement.
- [ ] Blood packages are qualified separately on each proposed platform before any release.

## Modules

| Module | ID | Status | Dependencies |
| --- | --- | --- | --- |
| [Blood generator](./modules/native.aps.md) | NATIVE | In Progress | — |
| [Section queries](./modules/query.aps.md) | NEXT | Draft | — |

[NATIVE-007](./modules/native.aps.md#native-007-replace-make-and-migrate-the-development-scripts) records the Just migration and its verification obligations.

## Completed before the move

| Items | Result |
| --- | --- |
| LAB-001 to LAB-003 | Blood experiment and release tracking. See [benchmarks](../benchmarks/README.md). |
| PUB-001 to PUB-009 | Navigation, feeds, redirects, admonitions, code tabs, edit links, highlighting and import |
| NEXT-001 to NEXT-006 | Publication boundary, agent exports, freshness, verified examples, offline rehearsal and versioned docs, on the Rust build |
| PILOT-001, PILOT-006, PILOT-007 | Migration inventory, release rehearsal and import diagnostics |

PILOT-002, PILOT-003 and PILOT-005 cover moving eddacraft's own documentation sites. They belong with those sites and are not tracked here.

## Decisions in force

- Blood was selected for ongoing development on 29 December 2026. Rust preview approvals do not transfer to Blood.
- Keep existing Rust behaviour covered by tests. Direct new generator work to Blood.
- Tagging, publishing and deployment each need a separate decision. See the [release runbook](../docs/release-runbook.md).
- Keep the generator small and deterministic. React, general MDX execution, a JavaScript plugin ecosystem, mandatory hosted search and an application framework are outside the roadmap.
- Record the cost of any new recurring job before adding it.

Run `aps lint plans` from the repository root after changing this plan.
