.PHONY: build test smoke package reference
build:
	node scripts/build.mjs

test: build
	node scripts/test-blood.mjs

smoke: build
	node scripts/test-blood.mjs --smoke

reference:
	cargo build --release --locked

package: smoke
	node scripts/package.mjs --blood
