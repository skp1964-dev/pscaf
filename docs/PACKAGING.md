# Packaging and releases

Releases are built entirely by GitHub Actions from a tag. Nothing is uploaded
from a developer machine.

## Development binary name

D-17 keeps the Rust executable named `pscafng` while the Python reference
`pscaf` remains deployed at `~/.local/bin/pscaf`. This applies to every
packaged path as well as `make install`:

| Location | Development name | Phase 6 name |
|---|---|---|
| Cargo binary (`[[bin]]`) | `pscafng` | `pscaf` |
| `/usr/bin/` and `~/.local/bin/` | `pscafng` | `pscaf` |
| `/usr/share/man/man1/` | `pscafng.1.gz` | `pscaf.1.gz` |
| `/usr/share/bash-completion/completions/` | `pscafng` | `pscaf` |

The Cargo package, source package and `.deb` package are always `pscaf`.
The Phase 6 cutover renames the executable, man page and completion in
`Cargo.toml`, `debian/`, `Makefile`, `mise.toml`, `scripts/release.sh` and
the workflows in one change, then runs the package verification again.

## What a release contains

| Asset | Built by | Notes |
|---|---|---|
| `pscaf_<version>_amd64.deb` | `dpkg-buildpackage -b` | Debian binary package |
| `pscaf_<version>.dsc` + `.tar.xz` | `dpkg-buildpackage -S` | Debian source package (native `3.0`) |
| `pscaf_<version>_amd64.{buildinfo,changes}` | dpkg | binary provenance |
| `pscaf_<version>_source.{buildinfo,changes}` | dpkg | source provenance |
| `pscaf-<version>-linux-x86_64.tar.gz` | `cargo build --release` | portable binary + docs + license |
| `pscaf-<version>-source.tar.gz` | `git archive` | plain source archive |
| `SHA256SUMS.txt` | `sha256sum` | checksums for everything above |

## Debian package

The `debian/` directory is a native `3.0` package built with debhelper 13:

```
debian/control             build and runtime dependencies
debian/rules               cargo build/test, install binary and completion
debian/changelog           version 2.0.0, distribution unstable
debian/copyright           DEP-5, MIT
debian/source/format       3.0 (native)
debian/pscaf.manpages      man page list for package pscaf
debian/pscafng.1           man page (development name)
debian/lintian-overrides   overrides when static libraries need them
```

`debian/rules` builds `target/release/pscafng`, runs the test suite, installs
the binary, man page (through `dh_installman`) and the bash-completion
bootstrap:

```
/usr/bin/pscafng
/usr/share/man/man1/pscafng.1.gz
/usr/share/bash-completion/completions/pscafng
```

The completion file contains `source <(COMPLETE=bash /usr/bin/pscafng)` so
bash-completion calls the installed binary for live values once the clap
completion engine is implemented; bumping the CLI keeps the completion in
sync.

pscaf is a CLI only: there is no desktop entry, icon or autostart unit in its
own package (those generic generators are for projects scaffolded by pscaf).

### Build locally

```sh
# binary package (needs a Rust toolchain; -d skips the apt rustc/cargo check)
dpkg-buildpackage -us -uc -b -d

# source package
dpkg-buildpackage -us -uc -S -d
```

Outputs land in the parent directory (`~/Projects/` for this checkout).
If `cargo` and `rustc` are installed as distribution packages, drop `-d`.

### Build, verify, install with mise or make

| Goal | mise | make |
|---|---|---|
| Build the `.deb` | `mise run package` | `make deb-pkg` |
| Clean, then build from scratch | `mise run rebuild-deb` | `make deb-rebuild` |
| Inspect + smoke-test the `.deb` (no install, no sudo) | `mise run verify-deb` | — |
| Install (build, verify, `apt install`) | `mise run install-deb` | `make deb-install` |
| Clean rebuild, verify, `apt install --reinstall` | `mise run reinstall-deb` | `make deb-reinstall` |
| Install an already-built package only | — | `make deb-apt-install [REINSTALL=1]` |
| Remove the package | `mise run uninstall-deb` | `make deb-uninstall` |
| Remove Debian build products for this version | `mise run clean-deb` | `make deb-clean` |
| Source install into `~/.local` | `mise run install-local` | `make install` |
| Remove the source install | `mise run uninstall-local` | `make uninstall` |

`verify-deb` extracts the package in a temporary directory, prints its
metadata and file list, runs `lintian` when installed, checks the man page
and completion, and smoke-tests the packaged binary with isolated `PSCAF_HOME`
and `XDG_CONFIG_HOME`; it never touches `~/.local/bin/pscaf`.

The `apt` steps need `sudo`. `PREFIX` and `BASH_COMPLETION_DIR` redirect
`install-local`/`uninstall-local` for a test install into a temporary
directory. Do not override `HOME`, or the mise cargo shim cannot find its
trusted config.

## Versioning

One version, **three locations**, plus the `v*` tag:

| Location | Field | Checked by CI |
|---|---|---|
| `Cargo.toml` | package version (`[workspace.package]` if a workspace) | yes (tag) |
| `Cargo.lock` | `pscaf` package entry | yes (tag) |
| `debian/changelog` | top entry (native, no revision) | yes (tag) |

`scripts/release.sh` (wrapped by make targets and mise tasks) keeps all
three in sync:

```sh
scripts/release.sh show          # print versions, latest tag, remote state
scripts/release.sh check         # fail when files disagree
scripts/release.sh bump patch -m "Fix X" [--dry-run]
scripts/release.sh tag -m "pscaf 2.0.1"
scripts/release.sh release patch -m "..." [--no-push] [--dry-run] [--yes]
```

The SCM branch defaults to `master` (`RELEASE_BRANCH` overrides); the remote
defaults to `origin` (`RELEASE_REMOTE` overrides). Test lifecycle changes in
a throwaway clone with a local bare repository as `origin`. **Never push a
tag, dispatch a workflow or run `release`/`release-push`/`untag --remote`/
`retag` without explicit owner approval**: a tag push publishes a GitHub
release.

## CI (`.github/workflows/ci.yml`)

Runs on pushes to `master`, on pull requests, and manually:

1. `cargo fmt --all -- --check`;
2. `cargo clippy --all-targets --locked -- -D warnings`;
3. `cargo test --locked`;
4. `cargo build --release --locked`;
5. smoke-tests `pscafng --help` and `pscafng --version`;
6. builds the `.deb`, checks its contents, verifies the completion script
   syntax and uploads the package artifact (kept 14 days).

## Release (`.github/workflows/release.yml`)

Triggered by a tag matching `v*`, or by manual dispatch with an existing tag.

1. checks out the tag;
2. verifies `tag == Cargo.toml version == Cargo.lock version ==
   debian/changelog version`;
3. builds `pscafng` in release mode;
4. stages the portable tarball;
5. builds the binary and source Debian packages;
6. assembles source archives and `SHA256SUMS.txt`;
7. creates the GitHub release with generated notes and uploads every asset.

Post-release check: `scripts/release.sh verify` (or `make release-verify`)
confirms the tag is pushed and the GitHub release contains every expected
asset. It is read-only.

## Diagrams and embedded documentation

`mise run diagrams-check` (or `./scripts/check-diagrams`) validates every
embedded PlantUML block in `docs/DESIGN.md` with PlantUML `-checkonly`.
The jar is discovered through `PLANTUML_JAR` or the VS Code extension cache.