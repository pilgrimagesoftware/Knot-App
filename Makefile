.PHONY: all fmt fmt-check size-check declared-check pins-check lint clippy lint-ratchet test build run package print-rustfmt-nightly

# Load .env if present, for anything a local toolchain wants configured.
-include .env
export

# Default: the whole gate, in the order CI runs it.
default: all

all: fmt-check size-check declared-check pins-check lint test build

# The largest a Rust source file may get before it has to be split. See
# scripts/check-file-size.sh for why this is enforced rather than advised.
RUST_FILE_LINE_LIMIT ?= 500

size-check:
	@./scripts/check-file-size.sh $(RUST_FILE_LINE_LIMIT)

# A file beside a mod.rs that never declares it is not compiled, and nothing
# else in the gate notices. See scripts/check-declared-modules.sh.
declared-check:
	@./scripts/check-declared-modules.sh

# Every third-party action and reusable workflow is used at a full commit SHA.
# See scripts/check-action-pins.sh.
pins-check:
	@./scripts/check-action-pins.sh

# The single source of truth for the rustfmt toolchain. rustfmt.toml enables
# unstable options, so formatting is only reproducible against one exact
# nightly. CI installs whatever this names (via print-rustfmt-nightly) and then
# runs these same targets, so a bump here is picked up everywhere -- just run
# `make fmt` and commit the reformat alongside it.
RUSTFMT_NIGHTLY ?= nightly-2026-09-21

# Used by CI to install the pinned toolchain before running fmt-check.
print-rustfmt-nightly:
	@echo $(RUSTFMT_NIGHTLY)

fmt:
	# --all to match fmt-check; run twice because rustfmt is not
	# idempotent in one pass under indent_style = "Visual".
	rustup run $(RUSTFMT_NIGHTLY) cargo fmt --all
	rustup run $(RUSTFMT_NIGHTLY) cargo fmt --all

fmt-check:
	rustup run $(RUSTFMT_NIGHTLY) cargo fmt --all --check

# Clippy with warnings denied, then the ratchet on the warnings that are
# allowed but may only go down.
lint: clippy lint-ratchet

clippy:
	cargo clippy --workspace --all-targets -- -D warnings

# Counts the ratcheted lints and the pedantic total against this platform's
# baseline in ci/; see scripts/clippy-ratchet.sh. First, every crate must
# inherit the workspace lints (scripts/check-crate-lints.sh), or one could opt
# out unseen; and both scripts' own tests run, since a broken check would
# pass everything.
lint-ratchet:
	@./scripts/check-crate-lints-test.sh
	@./scripts/check-crate-lints.sh
	@./scripts/clippy-ratchet-test.sh
	@./scripts/clippy-ratchet.sh

test:
	cargo test --workspace

build:
	cargo build --workspace

run:
	cargo run -p knot

# Builds Knot.app and the DMG with cargo-packager, configured in
# crates/knot/Cargo.toml under [package.metadata.packager]. Needs
# `cargo install cargo-packager --locked`. cargo-packager resolves that config
# from the manifest in the current directory, hence the cd.
package:
	cd crates/knot && cargo packager --release --formats app,dmg
