# pscaf CLI and metadata contract (frozen Phase 0)

**Status:** FROZEN on 2026-12-21 against the Python reference
`pscaf 0.1.0` (`~/dotfiles/tools/pscaf`), golden fixtures in
`fixtures/golden/` and the rules in `fixtures/parity-exceptions.md`.
**Applies to:** the Rust host (`pscaf 2.0.0`, development binary
`pscafng` per D-17) and all generated projects. Changing any frozen item
is a contract change requiring a version bump and regenerated fixtures.
**Normative fixtures:** where prose is ambiguous, the committed golden
fixtures are the authority for bytes, ordering, modes and exit codes.

## 1. Version and binary naming

- The reference reports `pscaf 0.1.0`; the Rust package starts at
  `2.0.0` (D-05) and prints `pscaf 2.0.0` (or `pscafng 2.0.0` while the
  development binary name is in use). Fixtures normalize the version to
  `<VERSION>`.
- The development executable is `pscafng`; every parity comparison
  normalizes `pscafng` to `pscaf` (D-17). At Phase 6 the binary is
  renamed back to `pscaf`.
- Embedded manual headers contain the version and date
  `<VERSION> <DATE>`; fixtures normalize those header fields. Manual
  bodies, synopsis text, spacing and wrapping are frozen.

## 2. CLI surface

The public Python CLI surface is preserved (D-09):

```text
pscaf [-h] [--version] <command> [<args>...]
pscaf init <stack> [<name>] [options]
pscaf doctor [<path>] [--stack <name>] [--fix] [-y]
pscaf stacks
pscaf help [<topic> ...]
```

### 2.1 Global and parser behavior

| Invocation | Standard output | Standard error | Exit |
|---|---|---|---|
| no arguments | top-level `SYNOPSIS` manual | — | 0 |
| `-h`, `--help` | top-level `PSCAF(1)` manual | — | 0 |
| `--version` | `pscaf <version>\n` | — | 0 |
| unknown command/flag/choice, malformed usage | — | parser usage error | 2 |
| runtime failure | — | `Error: <message>\n` | 1 |
| `KeyboardInterrupt` | — | `\nInterrupted\n` | 130 |

- Output uses plain UTF-8 text (`✅`, `ℹ️`, `⚠️`, `🔧` are part of
  generated messages). There is no color contract.
- Parser usage errors go to stderr and exit 2; their exact prose is
  normalized to `<usage-error>\n` in fixtures because Rust uses `clap`.
- The reference parser is `argparse` with subcommands `init`, `doctor`,
  `stacks`, `help`; every subcommand accepts `-h`/`--help` as an
  embedded manual action.

### 2.2 `init`

- `pscaf init` without a stack prints the init synopsis (heading, usage,
  stack table indented two spaces, current-directory warning, trailer)
  and exits 0.
- `pscaf init -h` / `--help` prints the init manual (stack table
  indented four spaces) and exits 0.
- Common stack options (accepted after the stack subcommand):

| Option | Meaning | Default |
|---|---|---|
| `<name>` (positional, optional) | Project directory name or path; `.` means current directory | `.` |
| `--no-venv` | Skip environment creation | env created |
| `--nogit`, `--no-git` | Skip git initialization/staging | git enabled |
| `--envrc` | Generate `.envrc` (direnv hook) | off |
| `--pkg PKG` | Packaging support: `deb`, `appimage`, `flatpak` | none |
| `-y`, `--yes` | Non-interactive (skip directory prompt) | off |

- Stack-specific options and defaults (metadata option key in
  parentheses):

| Stack | Options |
|---|---|
| `uv` | `--python`, `-p VER` (`python`, default `3.12`) |
| `pixi` | `--python`, `-p VER` (`python`, default `3.12`); `--channels`, `-c LIST` comma-separated conda channels (`channels`, default `["conda-forge"]`) |
| `node`, `node-ts` | `--node`, `-n`, `-p`, `--python`, `--node-version VER` (`node`, default `22`) |
| `react` | `--node`, `-n VER` (`node`, default `22`); `--pm {npm,pnpm,yarn}` (`pm`, default `npm`) |
| `react-native` | `--node`, `-n VER` (`node`, default `22`); `--expo` (`expo`, default `false`); `--sdk VER` (`sdk`, only stored with `--expo`) |
| `go` | `--go VER` (`go`, default `1.23`); `--module PATH` (`go_module`, default `example.com/<name>`); `--service` (`go_service`, default `false`) |
| `linux-driver-c`, `linux-driver-rust` | `--name MODULE` (`module_name`, default project name with every non-alphanumeric/non-underscore character replaced by `_`); `--kernel PATH` (`kernel`, optional) |
| `c`, `cpp`, `python-c-ext` | `--cmake VER` (`cmake`, default `3.28`) |
| `rust-ffi`, `cargo` | `--rust VER` (`rust`, default `latest`) |

- Target resolution:
  - `<name>` `.` targets the current directory; relative names resolve
    under cwd; absolute names are used as given.
  - If `<target>/<stack marker>` exists, print
    `<marker> already exists in <target> — aborting` to stderr and exit 1.
    Stack markers are `mise.toml` except `pixi.toml` for `pixi`.
  - If an explicit target directory already exists (and is not cwd),
    print `Directory <target> already exists — aborting` to stderr and
    exit 1, even with `-y`.
  - Otherwise create the target (prompting `Create and initialize
    <target>? [Y/n] ` unless `-y`; EOF counts as yes), generate files,
    then run finish steps.
- Finish order and messages:
  1. Append `[_.pscaf]` metadata to `mise.toml` when `mise.toml`
     exists, is valid TOML and has no existing stack metadata under
     `_.pscaf` or `_.prj`.
  2. If `mise` is on PATH: run `mise trust` (quiet, failures ignored for
     output), print `Installing tools...`, run `mise install`, record
     success/failure. If missing: print
     `ℹ️  mise not installed — skipping tool install`.
  3. If environment creation is enabled: print
     `Creating environment (<cmd>)...`, run the stack command:
     `uv sync`, `pixi install`, `npm install`, `go mod tidy`,
     `cmake -S . -B build`, or `cargo build`. Failures print
     `⚠️  failed: <cmd>\n` to stderr.
  4. If `direnv` is on PATH: run `direnv allow` quietly; success prints
     `✅ direnv: .envrc allowed`, failure prints
     `⚠️  direnv allow failed — run 'direnv allow' in <target>` to
     stderr. If missing: print
     `ℹ️  direnv not installed — the environment won't auto-load on cd`.
  5. Packaging files are written for `--pkg deb|appimage|flatpak` and
     `[tasks.package].run` in `mise.toml` is updated/added. Other
     `--pkg` values are ignored.
  6. If git is enabled: if `git` exists, `git init` when `.git` is
     absent and then `git add -A` quietly; success prints
     `✅ git: repository initialized`, failures print warning to stderr.
     If `git` is missing: print
     `ℹ️  git not installed — skipping git init`.
  7. Print the stack summary block and next steps (see §4).
- Init exit code is 0 on success (including missing optional tools);
  1 on abort or generated-command failure.

### 2.3 `stacks`

Prints one line per stack, sorted by name, as
`  <name padded to 10> <summary>\n`, and exits 0. Summaries are frozen
in `fixtures/golden/help/stacks/result.json`.

### 2.4 `help`

- `pscaf help` (no topic) prints the top-level manual and exits 0.
- Topics are formed by joining all topic arguments with a single space.
  Valid topic keys:
  - `init`, `doctor`, `stacks`, `help`
  - `<stack>` for each stack name
  - `init <stack>`, `stacks <stack>`, `help <stack>`
- `init` maps to the init manual with the stack table; `<stack>`,
  `init <stack>`, `stacks <stack>` and `help <stack>` map to the stack
  manual; `doctor`, `stacks`, `help` map to their manuals.
- Unknown topic: write `no manual for '<key>'. topics:` to stderr,
  followed by `  <topic>` lines for every valid topic in ascending
  lexicographic order, and exit 2 (stdout empty).
- **Stack-help shortcut:** if any argv token equals a stack name, the
  first token is `init` or `help`, and the last token is `-h` or
  `--help`, print that stack's manual and exit 0. This takes precedence
  over other parsing (for example `pscaf init uv demo -h` and
  `pscaf help nope uv -h` print the `uv` manual).
- All stack subcommands also accept `-h`/`--help` after the stack name
  and print that stack's manual with exit 0.

### 2.5 `doctor`

- Usage: `pscaf doctor [<path>] [--stack <name>] [--fix] [-y]`.
  `<path>` defaults to `.`; relative paths resolve under cwd; the final
  root is canonicalized with `resolve()`.
- If the path is not an existing directory: write
  `pscaf doctor: not a directory: <root>\n` to stderr and exit 1.
- Stack resolution order:
  1. `--stack <name>` (must be one of the 14 stacks; parser validates
     choices, invalid choice is a usage error exit 2) → source
     `from --stack`.
  2. Metadata stack in `mise.toml` `[_.pscaf]` (or legacy `[_.prj]`
     when no valid `[_.pscaf]` stack exists), if it names a known stack
     → source `from [_.pscaf] metadata`.
  3. Stack detection hooks in sorted stack-name order; exactly one match
     → source `detected from files`.
  4. No match: stderr
     `pscaf doctor: could not detect a project stack in <root> (use --stack <name>)\n`,
     exit 1. More than one match: stderr
     `pscaf doctor: ambiguous stack in <root>: <comma-separated sorted candidates> (use --stack <name>)\n`,
     exit 1.
- Header line (stdout, before diagnostics):
  `pscaf doctor: <root> (stack: <name>, <source>)\n` where
  `<source>` is one of `from [_.pscaf] metadata`, `detected from files`,
  `from --stack`.
- Diagnostic line format:
  `  ERROR|WARN [<code>] <message> (<path>)[ [fixable]]\n`
  (severity `ERROR` for errors, `WARN` for warnings; ` (<path>)` is
  omitted when the issue has no path; ` [fixable]` is present only for
  fixable issues).
- Report mode (`--fix` absent):
  - No issues: print `✅ No issues found\n`, exit 0.
  - Otherwise print all diagnostics in check order; if any issue is
    fixable print `Run 'pscaf doctor --fix' to repair safe issues.\n`;
    exit 1 if any error diagnostic exists, else 0.
- Fix mode (`--fix`):
  - For each initially found issue in order: fixable and fixed prints
    `  🔧 fixed [<code>] <message>\n`; fixable but failed prints
    `  ⚠️  could not fix [<code>] <message>\n`; unfixable issues are
    skipped silently in this phase.
  - Print `Fixed <N> issue(s)\n`.
  - Rebuild context and re-run diagnostics on the modified tree.
  - If issues remain: print `Remaining issues:\n` then diagnostic lines.
    Otherwise print `✅ No issues found\n`.
  - Exit 1 if any remaining diagnostic is an error or any fix attempt
    failed; else 0.
- Generic check order and codes:
  - `render-failed` (warning) when stack templates cannot render.
  - `mise-missing` (error; fixable when the renderer supplies a
    `mise.toml`), `mise-invalid-toml` (error).
  - If mise.toml is valid TOML: `metadata-missing` (warning, fixable)
    when no stack metadata, `metadata-mismatch` (warning, fixable) when
    metadata stack differs from the diagnosed stack.
  - For each expected rendered file except `mise.toml` in sorted path
    order: `file-missing` (error, fixable if content is available),
    `file-not-executable` (warning, fixable when file exists and expected
    mode has an execute bit).
  - `tasks-missing` (warning, fixable) when valid `mise.toml` lacks any
    rendered task table; message lists missing task names sorted and
    comma-separated.
  - Stack-specific diagnose hooks add their own codes before/around
    these checks; exact codes, messages, severities and order are frozen
    in `fixtures/golden/doctor/`.
- Legacy metadata: `[_.prj]` (and `[_.prj.options]`) is read exactly
  as metadata when no `[_.pscaf]` stack exists, including the tolerant
  line-scan fallback for malformed TOML. A clean legacy project reports
  no issue and exits 0. When a metadata repair runs (mismatch fix), the
  fixer removes every `[_.pscaf*]`/`[_.prj*]` section and writes a
  canonical `[_.pscaf]` block.

### 2.6 Rust-only opt-in extensions

The Rust CLI adds commands and flags the reference does not have. They are
off by default, so every frozen behaviour above is unchanged and all
parity cases still pass without them.

- `init ... --lifecycle`: writes `AGENTS.md`, `Makefile`, `VERSION`,
  `scripts/sync-version`, `scripts/release-check`, a GitHub Actions CI
  workflow and `[tasks.version]`/`[tasks.release-check]` in
  `mise.toml`.
- `init ... --ci`: writes only the CI workflow.
- `init ... --desktop`: writes `packaging/desktop/<name>.desktop` and an
  SVG icon.
- `init ... --completions`: writes `completions/<name>.bash`.
- `init ... --autostart`: writes a desktop autostart entry and a systemd
  user unit under `packaging/`.
- `update [<path>] [--stack <name>] [--dry-run] [--force] [--prune]
  [--interactive]`: refreshes managed files using the ownership manifest
  (D-20), repairs lost executable bits and refuses user-modified files
  without `--force`. `--prune` also removes managed files the template
  no longer produces (only when unchanged since the manifest, or with
  `--force`). `--interactive` asks per conflicting file
  (`[o]verwrite / [k]eep / [a]bort`; end of input keeps; `--yes` keeps
  without asking). The first run only bootstraps
  `.pscaf/manifest.jsonc`.
- `undo [<path>]`: restores the last `update`/`apply` from the journal in
  `.pscaf/journal/`.
- `plugin check <path>`: loads a plugin manifest (`plugin.jsonc` or a
  directory containing it), validates it against the host API/version,
  checks declared paths stay inside the plugin root, and prints
  `✅ <id> <version> is valid` (exit 0) or `❌ ...` (exit 1). Unknown
  capability names are reported as warnings.
- `plugin list [--path <project>]`: discovers plugins in
  `$PSCAF_PLUGIN_PATH`, `~/.config/pscaf/plugins` then
  `<project>/.pscaf/plugins` (project defaults to the current
  directory) after the compiled-in bundled plugins, rejects duplicate
  ids, resolves dependencies and prints the activation order as
  `  <id> <version> <source>`. Diagnostics go to stderr; exit 1 when any
  is an error.
- `plugin info <id> [--path <project>]`: prints the manifest summary of
  one discovered plugin; exit 1 when it is not found.
- `plugin lock [--path <project>]`: writes `.pscaf/plugins.lock.jsonc`
  (schema v1: id, version, source, sourcePath, `sha256:` manifest
  digest) for the resolved external plugins (bundled plugins are not
  locked). Discovery verifies the
  lockfile: a changed manifest is rejected as `lockfile-mismatch` until
  re-locked, and a missing locked plugin is a warning.
- `plugin scaffold <name> [--path <parent>] [--stack <stack>]`: creates
  a new plugin directory (`plugin.jsonc`, `templates/<stack>/`,
  `manuals/<stack>.md`, README) that `plugin check` accepts; aborts if
  the directory exists.

These extensions have no reference golden fixtures; their behaviour is
covered by Rust unit and integration tests instead.

## 3. Project metadata

- Location: `mise.toml`, under the TOML root table `[_.pscaf]`.
- Canonical block appended by init (and repair) with a blank line before
  it:

```toml
[_.pscaf]
stack = "<stack name>"
schema = 1
created = "YYYY-MM-DD"

[_.pscaf.options]
<key> = <value>
```

- `schema` is the integer `1`; `created` is the local ISO date
  (`today`) at generation/repair time; option keys are emitted in the
  order recorded by the stack generator, omitting values that are
  `None`; the `[_.pscaf.options]` table is omitted when no options
  exist.
- TOML value formatting: booleans `true`/`false`, numbers literal,
  lists `[a, b]`, strings double-quoted with backslash and quote
  escaping.
- Known option keys: `python`, `channels` (list), `node`, `pm`,
  `expo` (bool), `sdk`, `go`, `go_module`, `go_service` (bool),
  `module_name`, `kernel`, `cmake`, `rust`.
- Tolerant doctor parsing:
  - Valid TOML: read root table `_` → `pscaf` (if it has a truthy
    `stack`) else `prj`; `options` is a table and all other keys are
    metadata.
  - Malformed TOML: line-scan `[_.pscaf]`, `[_.pscaf.options]`,
    `[_.prj]`, `[_.prj.options]`; scalar parsing accepts booleans,
    quoted strings, lists, ints, floats, otherwise raw strings (options
    ignored in fallback).
- Doctor derives missing options from project files: tool versions from
  `[tools]` in mise.toml (`python`/`.python-version`, `node`, `go`,
  `cmake`, `rust`), pixi channels from `pixi.toml`, go module/version
  and service layout from `go.mod` and `cmd/<name>/main.go`, kernel
  module name from `Kbuild`, Expo flag from `app.json`. Precedence:
  stack defaults < file-derived options < metadata options; go defaults
  `go_module = "example.com/<name>"` and `go_service = false`; linux
  drivers default `module_name` sanitized from project name.
- Expected doctor files are rendered in-memory from the stack's own
  renderer with those options, with `[_.pscaf]` metadata appended to
  rendered `mise.toml` if absent (using metadata `created` or today).

## 4. Generated project summaries

- `init` ends with a blank line then
  `✅ Project '<name>' initialized at <dir> (<flavour>)\n`, optional
  stack-specific indented detail lines, optional `Next steps:` block,
  and a trailing newline. Exact per-stack text, flavour labels, details
  and next-step commands are frozen in
  `fixtures/golden/init/*/result.json`.
- Flavour labels include `mise + uv`, `mise + pixi`, `mise + node
  (JavaScript)`, `mise + node (TypeScript)`, `mise + react`,
  `mise + react-native (CLI|Expo)`, `mise + go`,
  `linux kernel module, C`, `linux kernel module, Rust`,
  `C + CMake`, `C++ + CMake`, `Python C extension + CMake`,
  `Rust FFI`, and `mise + cargo`.
- Generated file paths, executable modes (`0755` scripts) and contents
  are frozen in the golden tree snapshots.

## 5. Packaging content generated by `--pkg`

- `deb`: `debian/control`, `debian/rules`, `debian/changelog`
  (version `0.1.0-1`, UTC date `%a, %d %b %Y %H:%M:%S %z`),
  `debian/compat` (`13`), `debian/copyright`,
  `debian/source/format` (`3.0 (quilt)`); mise package task run is
  `dpkg-buildpackage -us -uc -b`.
- `appimage`: `packaging/appimage/AppRun` (0755), `<name>.desktop`,
  `app` (0755), `build.sh` (0755); mise package task run is
  `bash packaging/appimage/build.sh`.
- `flatpak`: `packaging/flatpak/<name>.sh` (0755),
  `<name>.json`, `<name>.desktop`; mise package task run is
  `flatpak-builder --force-clean build-dir packaging/flatpak/<name>.json`.
- If `[tasks.package]` exists its `run` line is replaced; else a legacy
  top-level `package = "..."` line is replaced; else a task block with
  description `Create a distribution package` is appended.

## 6. Parity harness normalization

`scripts/parity` runs each case in a fresh isolated temp sandbox with
stubbed tools on PATH and compares exit code, normalized stdout/stderr,
recorded command log, directory list, file modes and normalized content.
Normalization is limited to the items in
`fixtures/parity-exceptions.md`; everything else is byte-exact. No
semantic or ordering normalization is allowed.

## 7. Deferred contracts

The Python reference has no plugin manifests, ownership manifest or hook
JSON-RPC. Those shapes remain as specified in `docs/DESIGN.md`
(Appendix A and §§5, 7) and become frozen with conformance fixtures in
Phase 3 (plugin contract) and Phase 5 (agent/MCP tool schemas), per their
phase exit criteria.

Implemented so far in Rust (not yet frozen: no conformance fixture set):
the plugin manifest v1 validator, discovery and lockfile, and the
JSON-RPC 2.0 stdio hook client (`hello`/`ready`, `invoke`,
`shutdown`, per-request timeout from the manifest's `timeoutMs`).
