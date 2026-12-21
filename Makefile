PREFIX ?= $(HOME)/.local/bin
BASH_COMPLETION_DIR ?= $(HOME)/.local/share/bash-completion/completions
EXEC = $(PREFIX)/pscafng
DEB_VERSION = $(shell dpkg-parsechangelog -S Version)
DEB_ARCH = $(shell dpkg --print-architecture)
DEB_PACKAGE = ../pscaf_$(DEB_VERSION)_$(DEB_ARCH).deb

.PHONY: version version-check bump bump-major bump-minor bump-patch bump-revision tag tags tag-name untag retag release-push release release-check release-dispatch release-watch release-status release-verify ci-run ci-watch fmt-check diagrams-check build install uninstall install-completions test clean deb-pkg deb-install deb-apt-install deb-clean deb-rebuild deb-reinstall deb-uninstall

build:
	cargo build --release

install: build
	install -Dm755 target/release/pscafng $(PREFIX)/pscafng
	install -d $(BASH_COMPLETION_DIR)
	printf '%s\n' 'source <(COMPLETE=bash $(PREFIX)/pscafng)' > $(BASH_COMPLETION_DIR)/pscafng
	@echo "installed to $(PREFIX); bash completion in $(BASH_COMPLETION_DIR)"

# Remove only the files `make install` put down; project data is never touched.
uninstall:
	rm -f $(PREFIX)/pscafng
	rm -f $(BASH_COMPLETION_DIR)/pscafng
	@echo "uninstalled from $(PREFIX); project data kept"

# Bash completion for pscafng (start a new shell to pick it up).
install-completions:
	install -d $(BASH_COMPLETION_DIR)
	printf '%s\n' 'source <(COMPLETE=bash $(PREFIX)/pscafng)' > $(BASH_COMPLETION_DIR)/pscafng
	@echo "bash completion: $(BASH_COMPLETION_DIR)/pscafng"

test:
	cargo test --locked

clean:
	cargo clean

# Build the Debian binary package in the parent directory.
deb-pkg:
	dpkg-buildpackage -us -uc -b -d

# Remove Debian build products for the current version (debian/rules clean
# also runs `cargo clean`, so the next build is a cold one).
deb-clean:
	fakeroot debian/rules clean
	rm -f ../pscaf_$(DEB_VERSION)_*.deb ../pscaf_$(DEB_VERSION)_*.buildinfo ../pscaf_$(DEB_VERSION)_*.changes ../pscaf_$(DEB_VERSION).dsc ../pscaf_$(DEB_VERSION).tar.xz

# Clean, then build the package from scratch.
deb-rebuild: deb-clean deb-pkg

# Install the already-built package for the current version (no build).
# REINSTALL=1 adds --reinstall.
deb-apt-install:
	@test -f "$(DEB_PACKAGE)" || { echo "package not found: $(DEB_PACKAGE) (run: make deb-pkg)" >&2; exit 1; }
	sudo apt install $(if $(REINSTALL),--reinstall) "$(DEB_PACKAGE)"

# Build (if needed), then install/upgrade from the matching local package.
deb-install: deb-pkg deb-apt-install

# Clean rebuild, then reinstall the same version.
deb-reinstall: deb-rebuild
	$(MAKE) deb-apt-install REINSTALL=1

deb-uninstall:
	sudo apt remove pscaf

# --- Version / tag / release lifecycle (scripts/release.sh) -----------------
# BUMP = major|minor|patch|revision|X.Y.Z   MSG = changelog / tag message
# Add DRY=1 to preview, YES=1 to skip confirmation prompts.
RELEASE = scripts/release.sh $(if $(DRY),--dry-run) $(if $(YES),--yes)
MSGARG = $(if $(MSG),-m "$(MSG)")

version:
	@$(RELEASE) show

version-check:
	@$(RELEASE) check $(TAG)

bump:
	@test -n "$(BUMP)" || { echo "usage: make bump BUMP=major|minor|patch|revision|X.Y.Z MSG='...'" >&2; exit 2; }
	$(RELEASE) bump $(BUMP) $(MSGARG)

bump-major bump-minor bump-patch bump-revision:
	$(RELEASE) bump $(patsubst bump-%,%,$@) $(MSGARG)

tag:
	$(RELEASE) tag $(MSGARG)

tags:
	@$(RELEASE) tags

tag-name:
	@test -n "$(NAME)" || { echo "usage: make tag-name NAME=... [REF=...] [MSG=...]" >&2; exit 2; }
	$(RELEASE) tag-name $(NAME) $(REF) $(MSGARG)

untag:
	@test -n "$(NAME)" || { echo "usage: make untag NAME=... [REMOTE=1]" >&2; exit 2; }
	$(RELEASE) untag $(NAME) $(if $(REMOTE),--remote)

retag:
	$(RELEASE) retag --force $(MSGARG)

release-push:
	$(RELEASE) push

# Bump, commit, tag and push in one step; the tag push triggers the Release workflow.
release: release-check
	@test -n "$(BUMP)" -a -n "$(MSG)" || { echo "usage: make release BUMP=patch|minor|major|X.Y.Z MSG='...' [NO_PUSH=1] [DRY=1] [YES=1]" >&2; exit 2; }
	$(RELEASE) release $(BUMP) $(MSGARG) $(if $(NO_PUSH),--no-push)

fmt-check:
	cargo fmt --all -- --check

diagrams-check:
	./scripts/check-diagrams

# The CI quality gate, locally.
release-check: fmt-check version-check
	cargo clippy --all-targets --locked -- -D warnings
	cargo test --locked

release-dispatch:
	$(RELEASE) dispatch $(TAG)

release-watch:
	$(RELEASE) watch

release-status:
	@$(RELEASE) status

# Post-release check: tag pushed and GitHub release with all expected assets.
release-verify:
	$(RELEASE) verify $(TAG)

ci-run:
	$(RELEASE) ci $(REF)

ci-watch:
	$(RELEASE) watch ci.yml