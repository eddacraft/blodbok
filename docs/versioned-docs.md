# Build a locked documentation set

Use a dedicated, private run directory and a separate bare Git repository. The local command builds every selected version for one collection, audience and mount.

```sh
blodbok versions /private/manual.git --policy /private/manual-run
```

The synthetic rehearsal runs with `cargo test --locked --test versioned_docs`. It creates disposable local history from the fixtures under `plans/verification/`. Real content needs its own independently authenticated locks, identity register and current and historical permissions. A tag, a digest supplied by a project, or a successful build cannot confer those rights.

## Prepare the inputs

Use a trusted Git executable and an isolated, complete, read-only object store. Keep operator inputs outside every content checkout and repository. Freeze their revisions before invoking blodbok and keep them immutable through the build. Give only the operator access to the run directory, including temporary files. Use one writer per directory.

Prepare three JSON objects. The [fixture builder](../tests/versioned_docs/fixture.rs) shows the complete two-version example. The short examples below use placeholders for full lowercase Git object IDs. Replace each placeholder with an independently verified value from the selected object format.

### `versions.json`

```json
{
  "scope": {
    "collection": "manual", "audience": "licensed", "mount": "/manual/",
    "source": "S1", "policy": "P1"
  },
  "format": "sha256",
  "origin": "https://docs.example.org",
  "default": "v2",
  "agent": false,
  "versions": [{
    "label": "v2", "destination": "v2", "reference": "refs/tags/v2",
    "object": "<tag-or-commit>", "commit": "<commit>", "tree": "<root-tree>",
    "snapshot": "H2"
  }]
}
```

- Use `public`, `signed-in` or `licensed` for the audience. The source and policy in this scope identify the **current** authority. Supply the HTTP(S) origin separately from the mount.
- Use `sha1` or `sha256` throughout a set. For a lightweight tag, `object` and `commit` are identical. For an annotated tag, pin its own object and the commit it directly names. Use exact full tag refs in loose or packed files.
- Give each version a unique label and a unique single-directory destination. The order determines the switch order. Select a label explicitly as the default. blodbok reserves its generated paths, including agent endpoints even when disabled.
- Use portable ASCII names with letters, digits, hyphens, underscores and internal dots. Avoid dotfiles, Windows device names and case-insensitive collisions. Supply ordinary trees and file blobs only. Provision a complete store without alternates, symlinks, submodules, shallow history or lazy fetches.

blodbok compares the refs once and uses only pinned objects afterward. It checks local Git object integrity and ancestry using isolated Git metadata. Only the classified `docs/` files enter the current renderer. Historical configuration, policy files, hooks, scripts and examples have no authority.

### `current.json`

Supply the independently approved `scope`, `format` and ordered `versions` fields with the exact values selected above. Add a `policy` object like this one.

```json
{
  "grant": ["home"], "deny": [], "absent": [],
  "approvedAssets": ["figure"], "deniedAssets": [], "absentAssets": [],
  "directOnly": [], "draft": [],
  "enabled": ["html", "embeddedSource", "navigation", "pager", "search",
              "sitemap", "feed", "alias", "summary", "agent"]
}
```

Each page ID belongs to exactly one of `grant`, `deny` and `absent`. Each asset ID belongs to exactly one of the three asset lists. `absentAssets` defaults to empty. `directOnly` and `draft` further restrict pages. Include `html` to allow reader pages. The example enables `feed`. Give every listed post a title and a valid `YYYY-MM-DD` date in its front matter, or omit `feed` for undated pages. Agent files require a separate `"agent": true` request and both snapshots must enable `agent`.

### `historical.json`

Supply a `snapshots` array in the same order as `versions`. Each object has these five fields.

| Field | Required value |
| --- | --- |
| `format` | The selected object format |
| `lock` | The complete corresponding object from `versions` |
| `scope` | The same collection, audience and base mount, with `source` equal to the pinned commit and `policy` equal to the historical snapshot revision |
| `policy` | Independent permissions at that lock, using the same fields as the current policy |
| `bindings` | Every stable ID, its kind and its exact path relative to `docs/`, or an explicit `null` for absence |

For the two identities in the example, a bindings array could be

```json
[
  {"id": "home", "kind": "page", "path": "index.md", "alias": "/old-home/"},
  {"id": "figure", "kind": "asset", "path": "figure.svg"}
]
```

Give a moved page or asset the same ID and a new path. Never infer identity from a title, URL or matching bytes. Each snapshot must account for every file under `docs/`. A page can list stylesheet IDs in `styles` and ordered generated diagram IDs in `diagrams`. Give each generated diagram its own `kind` of `diagram` and a unique `.svg` name without a corresponding blob. Authorise the full dependency chain, including nested fonts.

## Inspect the result

The private `dist/manifest.json` binds the selection, current decisions, historical snapshots and per-version manifests. `lockDigest` is the Git blob ID of the compact, key-sorted effective selection, including the defaulted agent switch. It identifies the lock set for caching. Keep the manifest and the run directory private.

The candidate site is `dist/site/`. Supply the mount once at the host. In the example, `site/v2/index.html` maps to `/manual/v2/`. The unversioned entry selects the approved default home. If that home lacks navigation permission the entry shows unavailable. Switches follow stable IDs, show missing versions explicitly and offer only independently permitted homes. Direct-only readers remain unlisted. The build creates no offline package and runs no historical examples.

On each host read, including a cache hit, check the independently current scope, object and surface grants, version, historical revision, identity and entitlement. Bind the full scope, lock digest, configuration, version, destination and output kind to both the cache key and its value. A real host must also pin the approved generation and renderer. The [test host](../tests/versioned_docs/host.rs) exercises these checks locally. Serving the whole directory without access checks would bypass them.

## Recover from a failure

A failed invocation exits nonzero. `E_HISTORY` indicates missing, corrupt or unsupported history. `E_REVISION` indicates a changed lock. Check identity and scope for `E_POLICY`, required dependencies for `E_ASSET` and destinations for `E_ROUTE`. The existing governed link and metadata checks also apply.

blodbok stages the entire selection and swaps it as one directory. An interruption or occupied staging slot can produce `E_REPLACE`. Withhold the affected generation and retire its cache entries immediately, even if previous bytes remain on disk. Keep unrelated scopes warm. Inspect any `.blodbok-history`, `.blodbok-building` or `.blodbok-previous` directory privately and rule out a concurrent writer before recovery. Retry with verified inputs. Only resume from a complete generation revalidated against current authority.
