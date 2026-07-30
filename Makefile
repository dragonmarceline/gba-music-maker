.PHONY: all release macos linux windows clean dist-clean

RELEASE_DIR := target/release
DIST_DIR := dist

UNAME_S := $(shell uname -s)

WIN_TARGET := x86_64-pc-windows-gnu
LINUX_TARGET := x86_64-unknown-linux-gnu

HAS_WIN := $(shell rustup target list --installed 2>/dev/null | grep -q $(WIN_TARGET) && echo 1 || echo 0)
HAS_LINUX := $(shell rustup target list --installed 2>/dev/null | grep -q $(LINUX_TARGET) && echo 1 || echo 0)

all: dist-clean
	cargo build --release
ifeq ($(UNAME_S),Darwin)
	@echo "=== Packaging macOS ==="
	@bash scripts/package-macos.sh
else ifeq ($(UNAME_S),Linux)
	@echo "=== Packaging Linux ==="
	@bash scripts/package-linux.sh
endif
ifeq ($(HAS_WIN),1)
	@echo "=== Cross-compiling Windows ==="
	-cargo build --release --target $(WIN_TARGET) 2>/dev/null
	-@bash scripts/package-windows.sh 2>/dev/null || echo "[SKIP] Windows packaging skipped (install mingw-w64)"
endif
ifeq ($(HAS_LINUX),1)
ifeq ($(UNAME_S),Darwin)
	@echo "=== Cross-compiling Linux ==="
	-cargo build --release --target $(LINUX_TARGET) 2>/dev/null
	-@bash scripts/package-linux.sh 2>/dev/null || echo "[SKIP] Linux packaging skipped"
endif
endif
	@echo ""
	@echo "=== All packages ==="
	@find $(DIST_DIR) -type f | sort
	@echo ""
	@echo "Missing cross targets? Install:"
	@echo "  rustup target add $(WIN_TARGET)"
	@echo "  rustup target add $(LINUX_TARGET)"

release:
	cargo build --release

macos: release dist-clean
	@bash scripts/package-macos.sh

linux: release dist-clean
	@bash scripts/package-linux.sh

windows: release dist-clean
	cargo build --release --target $(WIN_TARGET)
	@bash scripts/package-windows.sh

dist-clean:
	rm -rf $(DIST_DIR)

clean:
	cargo clean
	rm -rf $(DIST_DIR)
