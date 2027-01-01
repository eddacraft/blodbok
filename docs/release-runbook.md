# Releasing blodbok

A merge, a GitHub draft, binary publication and a docs deployment each need their own evidence. This runbook grants no authority to tag, publish or switch traffic.

## v0.2.0-preview.4 trusted-input exception

The operator approved a public source prerelease and one Linux x86-64 Blood binary after rehearsal. This tag skips the Rust draft job. Keep all other tags on the existing path.

1. Require successful native and CodeQL checks on the reviewed main commit. Verify the tag is unused. Download the Linux Blood artifact from that push, match the digest to the job log and sidecar, inspect the archive and compare documents with Git and the pinned compiler.
2. Test the extracted binary with both contract suites, the worker interruption test, a standalone demo and rollback to the previous development build. Record the dynamic dependencies and build run.
3. Push only the approved tag at that commit. Verify the tag checks and repeat the rehearsal on the tag artifact. Prepare a GitHub prerelease draft with just the Linux tarball and SHA256SUMS. Download the draft and verify both files before publishing. Check the public downloads and tagged source anonymously.
4. Publish the manual from the matching main revision. Verify installation, navigation and the version label. If withdrawal is necessary, stop distribution and direct users to the previous reviewed source revision. There is no earlier public binary to restore. Never move the tag.

## Blood development builds

Use `just package` for local checks. The Linux development archive stays outside the Rust release directory and tag workflow. Its notices come from the pinned Blood compiler and the reader. A Blood release requires separate review of supported platforms, notices, diagram isolation, publication policy and the intended channel. Keep the Rust preview available while those decisions are open.

## Release the Rust compatibility generator

1. **Select the commit.** Record the approver, intended audience, preview or stable channel, exact commit and proposed unused tag. Review [Cargo.toml](../Cargo.toml), the lockfile, [changelog](../CHANGELOG.md), [Rust README](../RUST.md), licences, notices and known limitations together. Update the version and release notes through review before tagging. The crate has `publish = false`. Distribution here uses GitHub archives.
2. **Verify the candidate.** Use a clean checkout at that commit. Run the [native checks](../.github/workflows/test.yml) and inspect their actual jobs for that SHA. Include formatting, metadata, script syntax, Clippy, locked tests, example build and reader checks, acknowledgements freshness and Linux, macOS and Windows packaging. Record toolchains, targets, counts, skips and run URLs. A local packaging rehearsal in an empty release directory follows.

   ```sh
   export CARGO_TARGET_DIR="$PWD/target"
   cargo build --locked --release
   ./target/release/blodbok --version
   cargo run --locked --release -- check example
   just package-reference
   ```

   To rehearse before a tag, match `RUN` to the successful Native checks **push** on `main` for the full `SHA`. Inspect the required job results and the three packaging logs. Check that each native job compiles the pinned Blood tools and prints the archive digest. The upload action has its own JavaScript runtime. Expect the draft job to be skipped. Download into a new directory and use Python 3.11+ to inspect the archives without extracting. Compare the resulting digests with the job logs. The archive check compares the packaged documents against Git and relies on the native jobs for executable behaviour.

   ```sh
   set -eu
   work=$(mktemp -d)
   gh run download "$RUN" --pattern 'blodbok-*' --dir "$work/downloads"
   python3 scripts/check-archives.py "$work/downloads" "$SHA" > "$work/SHA256SUMS"
   cp "$work"/downloads/*/*.tar.gz "$work/"
   (cd "$work" && sha256sum --check SHA256SUMS)
   ```

3. **Prepare the draft.** With explicit tag authority, verify the remote tag is absent and push only `v<version>` at the accepted commit. Match the executable's version exactly. Confirm the remote tag resolves to that commit. Only a matching tag push through the existing workflow produces a usable draft. Check all native jobs again and confirm the draft job succeeded. On failure inspect the failed job and existing draft before retrying. Never move a released tag.
4. **Inspect the download.** Download all draft assets into a fresh directory. Expect three distinct `blodbok-<version>-<rust-host>.tar.gz` archives and one `SHA256SUMS`. Compare the exact names and digests with the three native job outputs. On Linux run `sha256sum --check SHA256SUMS` with all three archives present. Require three successes. Inspect contents before extraction. Each archive contains only the matching executable, README, changelog, licence files, acknowledgements, third-party notices and Inter licence. Reject site data, credentials, fixtures or proprietary assets. The [packager](../scripts/tasks/archive.blood) checks the unpacked version, demo and check commands. Repeat on each corresponding platform with the downloaded binary. Do not infer static musl support from a native Linux build.
5. **Publish and confirm.** Only with publication approval, set the reviewed channel and notes and publish the verified draft. Recheck the visible release, tag SHA, asset list and downloaded digests as the intended reader. Retain the evidence and prior known-good release reference. For a defect, pause distribution, direct consumers to the last approved version and follow the release owner's withdrawal or superseding-version decision. Keep the original evidence and use a fresh version for changed bytes.

A documentation host cutover is a separate decision. It is outside this generator release.
