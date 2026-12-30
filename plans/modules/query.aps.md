# Section queries

| ID | Owner | Priority | Status |
| --- | --- | --- | --- |
| NEXT | eddacraft | medium | Draft |

## Purpose

Let agents look up documentation locally without scraping HTML.

## In Scope

- Query documentation by section

## Out of Scope

A hosted search service, bundled model or access to more than one collection.

## Work Items

### NEXT-007: Query documentation by section

- **Status:** Draft
- **Approval Gate:** Requires separate operator authorisation for promotion.
- **Intent:** Let agents retrieve bounded, attributable answers locally.
- **Expected Outcome:** Define a versioned JSON result with collection, revision, page, heading ID, source range and text. Return distinct missing, ambiguous and truncated outcomes. Keep lookup offline and scope it to a single build.
- **Validation:** Test repeated headings, Unicode, nested sections, code containing heading syntax, byte limits, missing versions and forbidden records. Round-trip IDs to canonical headings. Require stable ordering and no data outside the selected collection.
- **Cross-module prerequisites:** NEXT-002 and NEXT-006, both completed before the move
