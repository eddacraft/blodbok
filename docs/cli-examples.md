# Check a synthetic CLI example

The Rust executable can compare explicitly selected examples with a reviewed registry. Only a separate, trusted supervisor can start that check. Ordinary builds, previews and migrations never execute example text. The [portable tests](../tests/cli_examples.rs) use a counted double and have no execution authority.

Use this protocol only with a synthetic fixture. An operator runs the supervisor outside the checkout. The supervisor holds the registry, isolated fixture, immutable input, control probe, independent process observer and private receipt store.

## Prepare a private run

1. Check the source revision and the current policy independently. Make a [governed build](../RUST.md#build-one-governed-collection) in a fresh private directory. Keep the source, request, policy, selection and manifest read-only for the whole run. Use regular files inside sealed directories. Stop on a failed build or interrupted replacement.
2. Select only a listed record from that exact scope. The private reviewer identifies a code block with the fence info string `sh verify`. Count only those blocks, starting at zero in the reviewed source blob. The [renderer](../src/markdown.rs) removes one final line break. Preserve all remaining whitespace in the reviewed UTF-8 display. The mark identifies text for comparison. Only the operator can grant consent.
3. Issue a fresh run ID and create `examples.json` beside `request.json`. Use a named JSON object with the following fields. Reject duplicate keys, duplicate command IDs or locations, unknown fields and positional objects.

| Field | Required value |
| --- | --- |
| `enabled`, `current` | Both true. Setting `enabled` to false disables the action and yields no result. |
| `scope` | Current `collection`, `audience`, `mount`, `source` and `policy` as in the governed request. |
| `revision`, `profile` | Reviewed registry revision and SHA-256 of the externally pinned registry, which also identifies the runner profile. |
| `run` | One-time 256-bit ID from the supervisor. Encode this and all digests as 64 lower-case hexadecimal digits. |
| `selection` | Non-empty ordered array of objects with `record`, mounted canonical `route`, integer `occurrence`, synthetic command `id`, literal string array `argv` and boolean `consent`. Each entry needs explicit consent. |

## Connect the supervisor

The supervisor starts `blodbok verify-examples <project> --policy <private-directory>` on private pipes. Keep the candidate isolated from the runner files, observer and receipt store. Pin the reviewed verifier bytes and the candidate revision independently. No executable, shell, registry file or environment is selected by blodbok.

Messages to blodbok are single-line UTF-8 JSON objects ending in LF. The review has an 8 MiB limit. Other messages have a 64 KiB limit, including LF. Replies are single lines. Impose a supervisor deadline on the exchange and terminate the verifier on disconnect or protocol error.

1. Send an independent review with `scope`, `revision`, `profile`, `run`, `tool` and `input` digests where applicable, and `rows` in selection order. Each row carries `record`, `route`, `occurrence`, `id`, `argv`, exact source `blob`, exact `display`, expected `processes` (one or two), integer `exit` and distinct `stdout` and `stderr` digest fields. Derive it from the sealed table and reviewed sources. Never copy expectations from the project.
2. On `attest`, independently check every isolation control below and run the separate probe. Send `run`, `profile`, `tool`, `input`, `timeMs` (2000), `combinedBytes` (65536), `scratchBytes` (1048576) and the ordered `controls` array only after a successful probe.
3. On `start N`, require the next zero-based index. Recheck the entire grant, source, manifest, current policy and runner pins independently before launch. Resolve only the already selected registry row. Pass its fixed arguments directly, keep raw streams private and discard them after measurement. On revocation cancel the entire process tree and withhold the batch.
4. Send a receipt with `run`, `index`, observed process count `monitored`, boolean `reaped`, `scratch` events, monotonic `elapsedMs` in whole milliseconds, retained `bytes` and SHA-256 `hashes` arrays in stdout then stderr order, integer `exit` and `outcome`. Report `exited`, `E_TIMEOUT`, `E_LIMIT` or `cancelled`. Signal overflow on the first excess byte even when retained output is exactly at the cap. Require exit handles for every expected process and the observed events `create`, `close-write`, `unmount`, `watch-removed` on the same scratch instance.
5. Accept `verified N` only with the full count, successful exit, unchanged authority, and a complete independently verified receipt for this run and candidate. A transcript alone proves nothing. Store only restricted references, digests, safe outcomes, counts, timings and cleanup observations. Never cache a success across runs.

~~~json
["probe","namespaces","no-nesting","no-capabilities","filter","no-network","read-only-root","private-scratch","no-credentials","closed-fds","fixed-stdin","bounded-pipes","monotonic","image-parent","process-tree","scratch-watch"]
~~~

## Stop and recover

Any failure discards the whole batch. The private error stream carries one safe code per line. Retain all independently observed failures. A timed out, cancelled or truncated capture cannot establish a normal exit or stream mismatch. Check the reviewed binding for `E_COMMAND` or `E_EXAMPLE`, refresh the entire authorised snapshot for `E_REVISION` and investigate controls for `E_ISOLATION` or `E_CLEANUP`. Compare measurements for `E_LIMIT`, `E_TIMEOUT`, `E_EXIT`, `E_OUTPUT` or `E_CANCELLED`. Disable the action and invalidate receipts until the issue is resolved. Never fall back to a host command. Changes to the registry, runner or fixture require fresh review.
