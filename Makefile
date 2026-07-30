.PHONY: all release macos linux windows clean dist-clean

RELEASE_DIR := target/release
DIST_DIR := dist

all: release
	@echo "Run 'make macos', 'make linux', or 'make windows' to package"

release:
	cargo build --release

macos: release dist-clean
	@bash scripts/package-macos.sh

linux: release dist-clean
	@bash scripts/package-linux.sh

windows: release dist-clean
	@bash scripts/package-windows.sh

dist-clean:
	rm -rf $(DIST_DIR)

clean:
	cargo clean
	rm -rf $(DIST_DIR)
