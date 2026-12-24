# Contract: section 2 of CONTRACTS.md in Hale-Linux/core.
PREFIX ?= /usr
DESTDIR ?=
CARGO ?= cargo
PROGRAM := build/hale-center
# What the program says with --version: the number in Cargo.toml never changes.
export HALE_VERSION ?= $(shell git describe --tags --always --dirty 2>/dev/null || echo 0.1)
# For the tests with the real services: a checkout of Hale-Linux/core.
CORE ?= ../core
# For the test in KWin: a checkout of Hale-Linux/ui, and the scale of the screen.
UI ?= ../ui
SCALE ?= 1
# Days and times in the tests are those of this zone.
export TZ := Europe/Istanbul

.PHONY: build check test real desktop install clean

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

# Against the services of a built core: make real [CORE=…]; needs proot and root, see run.sh
real:
	HALE_CORE=$(abspath $(CORE)) $(CARGO) test --locked --test real \
		--config 'target."cfg(all())".runner = "tests/real/run.sh"' -- --nocapture

# Runs it in the KWin of an unpacked image: make desktop TREE=… [UI=…] [SCALE=…]; needs proot, see kwin.sh
desktop: build
	$(CARGO) build --release --locked --example fake-hale
	$(CARGO) build --release --locked --manifest-path $(UI)/Cargo.toml --target-dir target/ui -p hale-ui \
		--features wayland --example fake-input
	mkdir -p tests/out
	for test in alone update window; do \
		$(UI)/tests/wayland/kwin.sh -r $(TREE) -x $(SCALE) -o tests/out/desktop-$(SCALE) -t tests/desktop/$$test.sh \
			$(PROGRAM) data/org.halelinux.center.desktop tests/desktop/lib.sh target/release/examples/fake-hale \
			target/ui/release/examples/fake-input | tee tests/out/$$test.log; \
		grep -qx passed tests/out/$$test.log || exit 1; \
	done

install:
	install -Dm755 $(PROGRAM) $(DESTDIR)$(PREFIX)/bin/hale-center
	install -Dm644 data/org.halelinux.center.desktop $(DESTDIR)$(PREFIX)/share/applications/org.halelinux.center.desktop

clean:
	rm -rf build target
