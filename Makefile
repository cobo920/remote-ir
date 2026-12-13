# Optional Linux integration. Neither target transmits a signal.
BTO_REPO := https://github.com/cobo920/bto-ir.git
BTO_REV := a4f576bb8a315a2e0aae50950efc68c7e9182426
BTO_ROOT := ./target/bto-ir-cli
BTO_BIN := $(BTO_ROOT)/bin/bto-ir
REMOTE_BIN := ./target/release/remote-ir

.PHONY: dry-run build

dry-run: build
	$(REMOTE_BIN) send --bto-ir "$(BTO_BIN)" --dry-run \
		--profile profiles/panasonic-a75c3787 --state states/a75c3787-cool-26.toml
	$(REMOTE_BIN) send --bto-ir "$(BTO_BIN)" --dry-run \
		--profile profiles/fujitsu-ar-rfl2j --operation stop

build:
	cargo build --release --locked --target-dir ./target
	cargo install --locked --git $(BTO_REPO) --rev $(BTO_REV) --root "$(BTO_ROOT)" bto-ir

