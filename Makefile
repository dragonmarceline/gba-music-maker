.PHONY: all release macos linux windows clean

RELEASE_DIR := target/release
DIST_DIR := dist

all: release
	@echo "Run 'make macos', 'make linux', or 'make windows' to package"

release:
	cargo build --release

macos: release
	@bash scripts/package-macos.sh

linux: release
	@bash scripts/package-linux.sh

windows: release
	@bash scripts/package-windows.sh

clean:
	rm -rf $(DIST_DIR)
