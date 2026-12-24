# Contract: section 2 of CONTRACTS.md in Hale-Linux/core.
PREFIX ?= /usr
DESTDIR ?=
CARGO ?= cargo
PROGRAM := build/hale-center
# Days and times in the tests are those of this zone.
export TZ := Europe/Istanbul

.PHONY: build check test desktop install clean

build:
	$(CARGO) build --release --locked
	mkdir -p build
	cp target/release/hale-center $(PROGRAM)

check:
	$(CARGO) fmt --check
	$(CARGO) clippy --locked --all-targets -- -D warnings
	$(CARGO) test --locked

test:
	$(CARGO) test --locked

install:
	install -Dm755 $(PROGRAM) $(DESTDIR)$(PREFIX)/bin/hale-center
	install -Dm644 data/org.halelinux.center.desktop $(DESTDIR)$(PREFIX)/share/applications/org.halelinux.center.desktop

clean:
	rm -rf build target
