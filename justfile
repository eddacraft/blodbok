# Build the native Blood preview by default.
build:
    {{python}} scripts/bootstrap.py build

python := if os() == "windows" { "python" } else { "python3" }

# Compile only the development tools.
tools:
    {{python}} scripts/bootstrap.py tasks 1>&2

# Run the smoke checks and both Rust contract drivers.
test: build
    target/tasks test

# Run the public site checks without Rust.
smoke: build
    target/tasks smoke

# Build the Rust compatibility preview.
reference:
    cargo build --release --locked

# Exercise the Blood preview before packaging it locally.
package: smoke
    target/tasks package --blood

# Package an existing Rust release build.
package-reference triple='': tools
    target/tasks package {{quote(triple)}}

# Check a generated site.
check-example root='example/dist': tools
    target/tasks check-example {{quote(root)}}

# Write comparison JSON for the two existing builds.
compare root='example': tools
    target/tasks compare {{quote(root)}}

# Create the standalone HTML preview from example/dist.
preview output='blodbok.html': tools
    target/tasks preview {{quote(output)}}

# Measure the demo, synthetic sites and an optional project.
benchmark bin='target/release/blodbok' project='': tools
    target/tasks benchmark {{quote(bin)}} {{quote(project)}}
