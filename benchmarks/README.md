# Benchmarks

Compare timings only within one run, because machines differ between runs. None of these results approves a release.

## Compare the current builds

```sh
make build reference
node scripts/compare-sites.mjs > results.json
```

This rebuilds the [example](../example/) 51 times with each executable, after five warm-ups. It fails if the two sites differ in files, assets or search targets. Pass another trusted public project folder to measure that instead. The timings and sizes are for the executables in `target/`.

The [Benchmark workflow](../.github/workflows/benchmark.yml) does the same on one GitHub runner. Start it by hand from the Actions tab. It also runs when a pull request changes the workflow or the script. The job summary shows the results and the artifact keeps every sample.

## Standalone comparison, 29 December 2026

This was the last matched run before Blood became the primary build. Both executables ran on one Linux x86-64 runner. Rust was 0.2.0-preview.2. Blood was the standalone experiment, compiled with Blood 0.0.26. Times are milliseconds.

| Workload | Rust median | Blood median | Rust p95 | Blood p95 |
| --- | ---: | ---: | ---: | ---: |
| 15 pages, no diagrams | 7.379 | 6.906 | 7.765 | 7.174 |
| Example manual, three diagrams | 8.418 | 4.877 | 9.350 | 5.126 |

The Rust executable was 4,956,792 bytes and the Blood executable was 2,554,272. The Rust build has more commands. It also starts a child process for each distinct diagram, while Blood renders diagrams in process, so the diagram result is not like for like.

## Blood release history

These runs tracked Blood compiler releases with an early, frozen prototype. **They do not measure the current generator.** Each run used the same 15 pages, five warm-ups and 51 alternating runs per executable on Linux x86-64. The page fixture stays private, so these runs cannot be repeated from this repository.

- **Rust Markdown** and **Blood Markdown** only convert Markdown. Compare these two first.
- **Rust site** is the generator before Phase 1, when it was called Fjord. The data files use the key `fjord`.
- **Blood site** used precomputed page shells and lacked several production features.

Times are median milliseconds. Sizes are bytes. Rows are in run order.

| Blood | Quality check | Rust Markdown | Blood Markdown | Rust site | Blood site | Blood Markdown size | Blood site size |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [v0.0.23](blood-releases/baseline.json) | baseline | 2.49 | 17.33 | 6.17 | 44.69 | 665,928 | 878,920 |
| [v0.0.23](blood-releases/v0.0.23-51950498812-1.json) | pass | 3.79 | 9.47 | 6.68 | 30.15 | 665,944 | 878,936 |
| [v0.0.24](blood-releases/v0.0.24-52003814325-1.json) | pass | 4.33 | 10.91 | 7.13 | 30.48 | 629,152 | 825,760 |
| [v0.0.25](blood-releases/v0.0.25-52081231551-1.json) | pass | 4.50 | 11.89 | 9.22 | 31.40 | 629,152 | 825,760 |
| [v0.0.26](blood-releases/v0.0.26-52378704988-1.json) | pass | 4.42 | 13.05 | 6.28 | 36.19 | 645,536 | 846,240 |
| [v0.0.23](blood-releases/v0.0.23-52410117087-1.json) | pass | 4.62 | 11.12 | 8.39 | 32.29 | 665,944 | 878,936 |
| [v0.0.27](blood-releases/v0.0.27-52679049563-1.json) | pass | 4.94 | 11.99 | 9.81 | 29.96 | 666,016 | 862,624 |

The `baseline` row came from a different machine and had weaker Blood syntax colouring.
