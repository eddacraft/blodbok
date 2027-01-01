# Contributing

Thank you for improving blodbok.

## Before you start

Read the [README](README.md) and the [Rust compatibility preview](RUST.md). Blood is the primary implementation. Use the Rust executable when you need live reload or governed collections.

By contributing, you agree that your contribution is licensed under the [Apache License 2.0](LICENSE).

## Checks

Install Just 1.46, Python 3.11+, Clang and the archive tools listed in the README. From a clean checkout:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked -- check example
cargo run --locked -- build example
just check-example
```

Run the Blood CLI and publishing contracts with the pinned compiler:

```sh
just test
```

Keep `Cargo.lock` unchanged unless the change updates a dependency on purpose.

## Pull requests

- Describe the behaviour change and the checks you ran.
- Keep unrelated edits out of the same change.
- Do not commit generated `dist/` output, local archives, credentials or private manuals.
- Update [CHANGELOG.md](CHANGELOG.md) when the change affects users of the generator.
- Follow [SECURITY.md](SECURITY.md) for vulnerability reports.

## Fixtures

`plans/verification/` contains synthetic fixtures required by the tests. Change those files only with the tests and pinned digests that depend on them.

## Plans and benchmarks

Open generator work is in the [delivery plan](plans/index.aps.md). To compare speed and size, follow [benchmarks](benchmarks/README.md).
