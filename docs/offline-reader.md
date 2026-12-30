# Rehearse offline search with Lantern

The standalone reader is not part of an ordinary generator archive. This rehearsal covers one synthetic manual and does not authorise distribution.

Lantern@1 is a three-page fictional harbour guide. Only the standalone reader travels between the build and the offline check. **Distributed copies cannot be recalled.** Do not sign, upload, distribute or deploy the reader. Revoking consent prevents future packaging. Delete local copies when consent ends or the check finishes.

Changing the inventory or payload invalidates earlier digests. Use only the values below for this snapshot.

## Run the native check

Review the [source and policy](../plans/verification/offline/manual.json) and the [file inventory](../plans/verification/offline/inventory.json). The ordinary `blodbok build` command can record offline eligibility. Creating a reader requires a separate step.

In **Native checks**, choose **Run workflow** on the reviewed branch. Fill in both fields.

| Field | Required value |
| --- | --- |
| `offline_revision` | Full reviewed commit at the branch tip |
| `offline_inventory` | `c7dcf2e490e5f12eb35c79fbe17b02559ceaa61d2748b2d69b2d96c38de0d54f` |

The job checks the checkout, builds and verifies the regular generator archive, then runs `scripts/rehearse-offline.py` with isolated Python. It creates a disposable operator directory and materialises only the approved fixture. The reader runs alone after the project and staging files are gone. Only the regular generator archive and checksum enter the existing upload step. Pushes, pull requests and dispatches with both fields blank skip this observation.

Linux x86-64, macOS arm64 and Windows x86-64 must each show the two expected results within two seconds on **every** fresh launch, at most 10 MiB over the 214,333 file bytes and zero external requests. The observation requires working negative controls, five native timings, local fonts and images, both deep links and a closed listener. A missing observation fails the rehearsal. Windows uses a temporary outbound block and audit settings only on a disposable hosted runner.

## Inspect one private build

Use a trusted checkout with Rust 1.100.0 and Python 3. The [fixture helper](../tests/offline_reader/lantern.py) shows the exact LF encoding, directory layout and operator inputs. Keep the project and operator directories separate and private. The operator supplies `request.json`, `policy.json` and an independent `approval.json`. Use the following grant only for this synthetic exercise.

```json
{
  "approved": true,
  "cannotRecall": true,
  "destination": "private-rehearsal",
  "inventorySha256": "c7dcf2e490e5f12eb35c79fbe17b02559ceaa61d2748b2d69b2d96c38de0d54f",
  "payloadSha256": "8f36a41c0dd6b9beeef5c147fe5664f5892c679fe6217188e22a05a1669e48f8",
  "scope": {
    "audience": "public",
    "collection": "east",
    "mount": "/manual/",
    "policy": "P1",
    "source": "S1"
  }
}
```

Run these commands from the checkout with absolute paths in `PROJECT` and `OPERATOR`. On Windows use `python` and the corresponding `.exe` paths.

```sh
cargo build --locked --release
BLODBOK="$PWD/target/release/blodbok"
"$BLODBOK" build "$PROJECT" --policy "$OPERATOR"
python3 -I scripts/offline.py "$BLODBOK" "$PROJECT" "$OPERATOR" --check
python3 -I scripts/offline.py "$BLODBOK" "$PROJECT" "$OPERATOR"
"$OPERATOR/reader" search saffron
"$OPERATOR/reader" licences
"$OPERATOR/reader" serve
```

Expect `/manual/east/#colour-key` and `/manual/west/#colour-key`. The first two reader commands run without a server. For the browser view, open the printed loopback URL and press Enter in the terminal to stop. Keep the browser offline. A manual spot check alone cannot establish the network and timing results.

The packager regenerates the governed site and checks its manifest, every selected byte and the current grant. It refuses to overwrite an existing reader. On refusal, withhold earlier copies, discard staging and inspect the decision or rebuild the current projection. Never fall back to stale output. The embedded digest detects payload damage. Trust in the executable itself still depends on the reviewed build and custody of the file.
