# PLAN — pscaf 2.0: a Rust project-lifecycle toolkit with a typed plugin ecosystem

**Status:** ACCEPTED — owner accepted all §11 defaults (option A, D-01..D-16)
on 2026-12-21; Phase 0 contract, fixtures and parity harness captured;
Phase 1 next.
**Date:** 2026-12-21
**Home:** `/home/sysadmin/Projects/02-pscaf` — standalone repository for the
next-generation Rust `pscaf` (working label `pscaf2`).
**Reference implementation:** `~/dotfiles/tools/pscaf` (Python `pscaf 0.1.0`,
left operational; updated in lockstep only for owner-approved changes
such as D-21).
**Reference project:** `~/Projects/oc-context-studio` (lifecycle capabilities
being back-ported).
**Supersedes:** the stack-expansion plan kept in
`~/dotfiles/tools/pscaf/PLAN.md` (its stack inventory and conventions are
retained in Appendix A). No application source is changed by this document.

---

## 1. Objective and principles

### 1.1 Objective

Back-port the project-lifecycle capabilities of `oc-context-studio`
("ocstudio") into `pscaf` so every project created by `pscaf` is born with
comparable scaffolding, maintenance, release and packaging capabilities,
while keeping the `pscaf` host small and pushing stack-specific behaviour
into independently versioned stack plugins.

Five linked outcomes:

1. **Shared lifecycle at the top level.** Project metadata, managed-file
   ownership, plan/apply updates, doctor/fix, version sync, release flows,
   CI/release workflow generation, Debian packaging/manpages/desktop/
   completions, install/uninstall/autostart helpers, Makefile/mise façade,
   contract checks and `AGENTS.md` invariants become host capabilities.
2. **Stack-specific behaviour in plugins.** Each stack (language,
   framework, variant, tooling combination) lives in its own plugin,
   described by a JSONC manifest that exports capabilities, options,
   dependencies, compatibility ranges and metadata, and ships templates,
   detection rules, doctor checks and migrations.
3. **Rust migration.** `pscaf` itself becomes a Rust CLI workspace, built
   and maintained through a `pscaf`-generated scaffold (self-hosting).
   Stack plugins are eventually standalone projects that `pscaf` can
   scaffold, build, publish and load.
4. **Enforced two-way host ↔ plugin contract.** The host validates every
   plugin and the plugin validates the host; independent evolution is
   governed by explicit API and schema versions with compatibility ranges
   and a shared conformance test kit.
5. **Optional agent assistance.** An optional MCP server exposes `pscaf`
   capabilities as tools to connected agents, and optional client
   connectors talk to agents/model APIs exposing OpenAI- or
   Anthropic-compatible interfaces (including OpenCode and GitHub
   Copilot). No baseline capability may depend on an agent or network.

### 1.2 Non-negotiable principles

- **Agent-optional by construction.** Scaffolding, update, doctor, release
  and packaging must work offline without any model, API key or network.
- **Host owns mutation.** Contributors (plugins and agents) propose a
  typed `Plan` (create/update/delete files, add metadata, task fragments).
  The host validates paths, ownership and policy and performs the writes
  atomically, with dry-run, diff, backups and undo journal.
- **Common over stack-specific.** Anything that is true for every project
  belongs in the host. Plugins supply declarations and stack facts, not
  duplicated lifecycle code.
- **Declarative first, code where necessary.** Templates, file lists,
  detection rules, dependency declarations and doctor checks are data in
  the manifest. Code hooks use one versioned, sandboxable protocol.
- **Explicit compatibility.** Every manifest declares schema, API and
  host versions. The host refuses incompatible plugins with actionable
  diagnostics instead of failing at runtime.
- **Reversible migration.** The Python CLI remains available until the
  Rust CLI passes parity and golden tests, and metadata upgrades keep
  legacy `[_.prj]` and `[_.pscaf]` compatibility in `doctor`.
- **Offline, deterministic, reviewable.** No hidden network calls, no
  random ordering in generated output, stable formatting, byte-exact
  golden fixtures.
- **Manuals and generated docs stay ≤80 columns.**

### 1.3 Compatibility constraints carried forward

- Preserve `PRJ_AI_API_*` behaviour unchanged (out of scope).
- `doctor` keeps accepting legacy `[_.prj]` (TOML and malformed-TOML
  regex fallback); `--fix` rewrites to `[_.pscaf]`.
- Existing 14 stacks, CLI surface (`init`, `doctor`, `stacks`, `help`),
  generated metadata format and stack options remain backward compatible
  unless listed in §11.
- Unrelated local changes in the dotfiles worktree must not be disturbed.

---

## 2. Current state digest

### 2.1 `pscaf` today (Python)

- **Layout:** `cli.py` (argparse command tree, embedded manuals),
  `common.py` (`Project`, `prepare`, `finish`, metadata writer, mise task
  rendering, git/env setup, Debian/AppImage/Flatpak helpers), `doctor.py`
  (metadata extraction, stack detection, expected options, diagnose and
  fix engine), `stacks/*.py` (per-stack `add_args`, `generate`, optional
  `detect`, `render`, `diagnose`), `manual.py` (~2.3k lines embedded
  manuals), `tests/test_pscaf.py` (225 tests).
- **Commands:** `init <stack> [name]`, `doctor [--fix]`, `stacks`,
  `help [topic]`, `--version`.
- **Stacks (14):** `uv`, `pixi`, `node`, `node-ts`, `react`,
  `react-native`, `go`, `linux-driver-c`, `linux-driver-rust`, `c`,
  `cpp`, `python-c-ext`, `rust-ffi`, `cargo`.
- **Mechanism:** `Stack` dataclass with argparse hook, generator, manual,
  optional doctor hooks; registration by import side effect in
  `stacks/__init__.py`. Finishing pipeline creates `mise.toml`,
  `.env`, git init/stage, and optional packaging assets.
- **Gaps vs ocstudio:** no managed-file ownership/update engine, no
  version/release automation, no generated CI/release workflows, no
  project contract scripts, no install/uninstall/completions/autostart
  lifecycle tasks, no agent/MCP surface, and stack knowledge is embedded
  in Python modules rather than discoverable manifests.

### 2.2 `oc-context-studio` reference capabilities

- Rust workspace (3 crates, ~19.4k Rust LOC) with release automation:
  `scripts/release.sh` (version sync across `Cargo.toml`, `Cargo.lock`,
  `debian/changelog`, plugin `package.json`/`plugin.toml`, tag, release
  check/prepare/push/verify).
- CI/release/publish workflows: `ci.yml` (test, Debian package,
  plugin-contract), `release.yml`, `publish-npm.yml` with trusted
  publishing/provenance.
- Debian packaging: `debian/control`, `rules`, `changelog`, `copyright`,
  `manpages`, `lintian-overrides`, SVG icon, `.desktop` entry, bash
  completion, man pages, staged plugin assets.
- `mise.toml` lifecycle task surface (build, package, deb
  build/rebuild/install/reinstall/uninstall/verify, version/bump/tag/
  release/verify, CI dispatch/watch, plugin pack/contract, notes/clean)
  and a `Makefile` delegating with user-friendly targets, including
  install-desktop, install-completions, install/uninstall-autostart.
- Shell contract scripts (scripts/hello style smoke contracts), embedded
  manuals, and `AGENTS.md` invariants/checklists (packaging traps, release
  checklist, generated-file rules).
- Legacy `[_.prj]` metadata and `Generated by prj init cargo` artefacts
  remain in ocstudio — direct evidence for why host-owned migration and
  metadata compatibility are needed.

### 2.3 Gap analysis (what "back-port" means)

| ocstudio capability | Today in pscaf | Target |
|---|---|---|
| Version sync + bump/tag/release/verify | absent | Host lifecycle engine + stack/tooling adapters |
| CI / release / publish workflows | absent | Host workflow generator with stack fragments |
| Debian packaging (bin, man, desktop, icon, completions) | partial helpers in `common.py` | Host packaging tasks + plugin contributions |
| Install/uninstall/autostart/completions | partial (desktop helpers) | Host lifecycle tasks + templates |
| Makefile / mise façade | mise tasks only | Host-generated façade + plugin task fragments |
| Contract scripts and AGENTS.md invariants | `AGENTS.md` documents pscaf itself | Host-generated project `AGENTS.md` + contracts |
| Update/migration of generated projects | absent (one-shot) | Host update engine using ownership manifest |
| Doctor detects/fixes drift | partial (metadata, tasks, files) | Manifest-driven checks contributed by plugins |
| Stack extensibility | Python module edits + registry import | JSONC-manifested plugins, bundled or external |
| Agent integration | absent | Optional MCP server + client adapters |
| Rust self-hosted project | Python scripts | Rust workspace generated/maintained by pscaf |
---

## 3. Prior art and adopted patterns

Research covered scaffolders, project-as-code tools, release automation,
plugin contracts and agent integration. The plan borrows selectively:

- **Cookiecutter** — one-shot templates with hooks. Adopt: simple template
  rendering; reject arbitrary-template code execution as the default
  (hooks must go through the declared plugin protocol).
- **Copier** — `.copier-answers.yml`, `copier update` with three-way merge
  and template evolution. Adopt: answers + template revision identity and
  update/migration flow, but replace Git three-way merge with host-owned
  ownership manifest + deterministic migrations (safer for generated
  projects and works offline).
- **Yeoman** — generator lifecycle, conflict resolution, composability.
  Adopt: ordered phases, conflict prompts, composition via plugin
  contributions to the same `Plan`.
- **Projen** — project-as-code synthesize/update, eject. Adopt: synthesized
  file ownership distinction (managed vs seeded), drift detection; reject
  requiring users to write JS to configure projects.
- **Nx generators + versioned migrations** — adopt versioned migrations
  keyed by generator/plugin version.
- **Backstage Software Templates / golden paths** — adopt discoverable
  capability metadata and parameter schemas; optional MCP exposes the same
  catalog to agents.
- **cargo-generate** — Git-sourced templates and hooks. Informs plugin
  distribution (Git/local/registry sources) and trust rules.
- **release-plz / cargo-dist / cargo-release** — adopt version sync,
  changelog/tag conventions, release verification, installer/manpage
  generation; host generates equivalent generic pipelines for each stack.
- **Clap external subcommands** — host may expose `pscaf <plugin-command>`
  style extension only if needed; primary dispatch stays capability-based.
- **rmcp (official Rust MCP SDK)** — use for the optional MCP server
  (stdio + streamable HTTP), keeping tools/resources as thin wrappers over
  the same capability registry used by the CLI.
- **Agent API compatibility** — OpenAI Responses/Chat Completions and
  Anthropic Messages compatible endpoints (OpenCode and GitHub Copilot
  adapters are thin profile presets over a generic HTTP client).
- **JSONC** — comments/trailing commas in user configuration; strict
  JSON Schema-validated parsing in Rust (`json5` or `jsonc-parser` +
  `serde` + explicit schema checks). Manifests are parsed once and
  normalized to immutable structs with source spans for diagnostics.

---

## 4. Target architecture

### 4.1 Layers

```
+------------------------------------------------------------------+
| CLI (`pscaf`)  |  optional MCP server  |  optional agent connectors |
+------------------------------------------------------------------+
| Capability registry (typed, schema-described, permission-scoped) |
+----------------+----------------+----------------+---------------+
| Lifecycle core | Plan/apply +   | Doctor +       | Packaging +   |
| (version,      | ownership +    | migrations +   | release + CI  |
|  update, tasks)| journal/undo   | policy         | generators    |
+----------------+----------------+----------------+---------------+
| Plugin host: discovery, JSONC manifest validation, contract       |
| negotiation, hook RPC, template engine, capability dispatch       |
+------------------------------------------------------------------+
| Bundled first-party plugins (14 stacks, split as needed)          |
| External plugins (standalone Rust projects, local/registry/Git)   |
+------------------------------------------------------------------+
```

- **Host (`pscaf-core` + crates):** owns project model, metadata,
  ownership manifest, plan/apply, diagnostics, lifecycle logic, template
  engine, plugin contract, embedded manuals and optional agent layer.
- **Plugins:** declare stack metadata, option schema, detection rules,
  contributed files/templates, task fragments, workflow fragments,
  packaging fragments, doctor checks, migrations and (optionally) hook
  handlers. They never mutate the project directly.
- **Capabilities:** stable identifiers (e.g. `init`, `detect`, `doctor`,
  `update`, `version-sync`, `release`, `package`, `agent-tool`) with
  JSON-schema-defined inputs/outputs. CLI commands, MCP tools and agent
  flows all call the same registry.

### 4.2 What lives where

**Host/common (all projects):**

- Project identity and metadata in `mise.toml` (`[_.pscaf]`,
  `[_.pscaf.options]`), legacy `[_.prj]` read compatibility.
- Ownership manifest `.pscaf/manifest.jsonc` (or TOML — decision D-03)
  recording templated files, template/plugin/version provenance, checksums
  and merge policy (managed / seeded / user-owned / generated).
- Template rendering, file permissions, language-agnostic scaffold skeleton
  (`.gitignore`, `.env`, `AGENTS.md`, `mise.toml` tasks, Makefile, scripts).
- Lifecycle engine: plan/apply/update, dry-run, diff, atomic writes,
  journal and undo; version sync abstraction; release/version bump/tag/
  verify; CI/release workflow generation; Debian packaging and Linux
  desktop integration; completions; install/uninstall/autostart tasks.
- Doctor: manifest-driven checks, legacy metadata migration, `--fix`.
- Plugin loader/validator/contract enforcement and conformance test kit.
- Optional agent layer (feature-gated, not required at build or runtime).

**Plugin (stack-specific):**

- Stack identity and variants; option schema and defaults; manuals/help.
- Detection rules (files, extensions, manifests, priority, exclusions).
- Scaffold contribution: file templates, directories, modes, env/tasks.
- Toolchain/dependency facts: mise tools, package managers, language
  versions, build/test/lint commands, release metadata adapters (which
  files carry the version and their format).
- Packaged-artifact facts: binary name, desktop entry, icon, man pages,
  install paths, systemd/autostart units, packaging dependencies.
- Doctor checks and migrations specific to the stack.
- Optional hook handlers for logic that cannot be declared.

### 4.3 Repository / workspace layout (self-hosted)

Target layout for this repository (`/home/sysadmin/Projects/02-pscaf`),
initially scaffolded with Python `pscaf init cargo` and then expanded into
a workspace maintained through a `pscaf` "rust-workspace" scaffold. During
development the Rust executable was named `pscafng` to avoid colliding
with the deployed Python `pscaf`; at Phase 6 cutover the Cargo package
remains `pscaf` and the executable is renamed to `pscaf` (D-17).

```
02-pscaf/
  Cargo.toml                     # workspace
  rust-toolchain.toml
  mise.toml                      # tools + lifecycle tasks (generated)
  Makefile                       # façade delegating to mise (generated)
  AGENTS.md                      # invariants + generated-file rules
  .github/workflows/             # ci.yml, release.yml (generated)
  debian/                        # packaging templates (generated)
  scripts/                       # contract + release scripts (generated)
  crates/
    pscaf-core/                  # project model, plan/apply, ownership
    pscaf-manifest/              # JSONC manifest schema + validation
    pscaf-plugin/                # discovery, contract, hook RPC, conformance
    pscaf-templates/             # template engine + toolchain adapters
    pscaf-doctor/                # diagnose/fix engine and migrations
    pscaf-cli/                   # clap CLI, manuals, shell completions
    pscaf-agent/                 # optional MCP server + client connectors
  plugins/                       # bundled first-party plugins
    stack-uv/ stack-node/ ...
  fixtures/                      # golden inputs/outputs for parity tests
  docs/ manuals ...
```

Standalone plugin project layout (generated by a future `pscaf init`
plugin-stack, built in Rust):

```
pscaf-plugin-<name>/
  plugin.jsonc                   # manifest (schema, capabilities, deps)
  Cargo.toml
  src/lib.rs                     # optional hook handlers (WASM or sidecar)
  templates/                     # scaffold + managed file templates
  migrations/                    # versioned migration definitions
  tests/contract/                # conformance kit harness
  mise.toml, CI, release packaging via host capabilities
```

### 4.4 Key design decisions proposed

1. **Plugin execution model** — two tiers:
   - *Declarative plugins* (manifest + templates + rules): no executable
     code; covers data-driven stacks and is the default for bundled
     stacks where possible.
   - *Executable hooks*: a versioned JSON-RPC over stdio contract with a
     sandbox profile (cwd = project root, explicit env, timeout, output
     limits). WASM component support can be added later behind the same
     protocol; the protocol stays transport-agnostic. Plugins never write
     files: they return plan fragments; the host applies them.
2. **Manifest format:** JSONC validated by JSON Schema 2020-12, with
   `$schema` pointing at a versioned schema URL/embedded ID. JSONC chosen
   for authoring ergonomics (comments for compatibility notes), strict
   normalized model at load.
3. **Host-plugin compatibility:** `apiVersion` (breaking contract),
   `schemaVersion` (manifest structure), `hostVersion` semver range,
   `capabilities` map with per-capability versions, `requires` on other
   plugins with semver ranges, `provides` interfaces. Two-way handshake:
   host validates manifest + capability versions before activation; hook
   process starts with `hello` returning its protocol/capability versions;
   mismatch degrades gracefully (declarative capabilities still work) or
   refuses with a clear diagnostic.
4. **Plugin distribution:** bundled first-party plugins compiled into the
   binary for zero-install baseline, plus external plugins discovered from
   standard locations (`$PSCAF_PLUGIN_PATH`, `~/.config/pscaf/plugins`,
   project-local `.pscaf/plugins` with trust prompt), each with lockfile
   entry (id, version, source, digest). Registry/Git distribution later
   using the same manifest and lock rules.
5. **Self-hosting bootstrap:** this repository was initially scaffolded with
   the existing Python `pscaf init cargo` (0.1.0). Phase 1 turns that
   scaffold into the Rust workspace; once Rust `pscaf` reaches parity it
   regenerates and updates its own repository, proving self-hosting in CI.
   The original Python module in `~/dotfiles/tools/pscaf` stays untouched
   until the Phase 6 cutover.
---

## 5. Host ↔ plugin contract

### 5.1 Contract layers

| Layer | What is agreed | Enforced by |
|---|---|---|
| Manifest schema | JSONC shape, required fields, types | JSON Schema + Rust `deny_unknown_fields` where safe |
| API version | Hook protocol, capability semantics | `apiVersion` exact major match; host exposes supported set |
| Host version | Which host features a plugin needs | Semver range check at load |
| Capability versions | Inputs/outputs of each capability | Per-capability semver + schema hash |
| Plugin dependencies | Other plugins and external tools | Resolution, cycle detection, version ranges |
| Runtime handshake | Actual plugin process build | `hello`/`ready` exchange, timeout and kill |
| Behaviour | Semantics and safety | Shared conformance test kit + golden fixtures |
| Migration | Metadata/schema evolution | Ordered migrations with `from`/`to` versions |
| Distribution | Artifact integrity | Digest + signature (later), lockfile pinning |

### 5.2 Manifest v1 (illustrative JSONC)

```jsonc
{
  "$schema": "https://pscaf.dev/schema/plugin-1.json",
  "schemaVersion": 1,
  "apiVersion": "1.0",
  "id": "dev.pscaf.stack.cargo",
  "name": "Cargo / Rust",
  "version": "1.2.0",
  "description": "Rust binary and workspace scaffolding",
  "host": { "version": ">=2.0.0, <3.0.0" },
  "provides": [
    { "capability": "init", "version": "1.1" },
    { "capability": "detect", "version": "1.0" },
    { "capability": "doctor", "version": "1.0" },
    { "capability": "version-sync", "version": "1.0" },
    { "capability": "package.deb", "version": "1.0" }
  ],
  "requires": {
    "plugins": [
      { "id": "dev.pscaf.common.linux-desktop", "version": "^1.0" }
    ],
    "tools": [
      { "name": "cargo", "version": ">=1.75", "source": "mise" },
      { "name": "rustc", "version": ">=1.75", "source": "mise" }
    ]
  },
  "stacks": [
    {
      "name": "cargo",
      "summary": "mise + cargo (basic Rust project)",
      "marker": "Cargo.toml",
      "optionsSchema": "schemas/cargo-options.json",
      "detect": [
        { "file": "Cargo.toml", "priority": 100 },
        { "file": "*.rs", "priority": 10 }
      ],
      "templates": "templates/cargo",
      "manual": "manuals/cargo.md"
    }
  ],
  "contributions": {
    "files": ["templates/common/**"],
    "tasks": ["tasks/mise.toml"],
    "workflows": ["workflows/ci.yml.fragment"],
    "packaging": ["packaging/debian.fragment.jsonc"],
    "agentTools": ["tools.json"]
  },
  "hooks": {
    "transport": "stdio-jsonrpc",
    "command": "pscaf-plugin-cargo",
    "protocol": "1.0",
    "timeoutMs": 30000
  },
  "migrations": [
    { "from": "1.0", "to": "1.1", "file": "migrations/001-options.jsonc" }
  ],
  "metadata": {
    "license": "MIT",
    "homepage": "https://github.com/...",
    "maintainers": ["..."]
  }
}
```

Rules:

- `id` is reverse-DNS, immutable, globally unique; renaming requires a new
  id and a migration alias.
- `version` is SemVer; `apiVersion` major changes only on breaking hook or
  capability semantics; `schemaVersion` changes on manifest shape changes
  (host keeps readers for N-1 where feasible).
- `host.version` and dependency ranges use Cargo-style semver ranges.
- Unknown top-level fields are rejected; unknown *capability* names are
  preserved but only activated if the host knows them (forward
  compatibility with warnings).
- Manifests are pure data: no includes that fetch remote content at load
  time; relative includes must stay inside the plugin root (path traversal
  protection, symlink checks, size limits).

### 5.3 Two-way enforcement

**Host side (before activation):**

1. Parse JSONC with spans; validate against the schema version.
2. Verify `id` uniqueness and `version` SemVer.
3. Check `host.version` against the running host; collect errors.
4. Resolve `requires.plugins` (topological order, cycle detection,
   version conflict reporting) and `requires.tools` (detect installed
   versions; missing tools become warnings for `init`, errors for
   `release`/`package` capabilities).
5. Check capability names and versions against the host's supported
   capability registry; unknown capabilities are disabled, not fatal.
6. Verify contribution paths exist, are inside the plugin root, are
   regular files and match declared digests when a lockfile is present.
7. Start hooks (if any) with a clean environment, send `hello`
   (`{protocol, hostVersion, capabilities}`), require `ready` with the
   plugin's `{protocol, apiVersion, capabilities, version}`; any mismatch
   aborts only the executable capabilities, with a diagnostic that names
   both sides and the expected range.

**Plugin side (at build and runtime):**

- The plugin links `pscaf-plugin-sdk`, which pins the protocol types and
  generates the `hello`/`ready` handshake and capability dispatch.
- The SDK's `host_requires` macro embeds the manifest's host range; the
  conformance test kit asserts the manifest, SDK and binary agree.
- The plugin declares the minimum host API it compiles against; the host
  refuses to call newer capability versions it does not implement.

**Independent evolution:**

- Additive changes bump minor versions; both sides accept a range.
- Breaking changes bump the capability major or `apiVersion`; the host
  supports the previous major for one release cycle where practical.
- A plugin may ship multiple capability versions (adapters), letting old
  hosts and new hosts use the same binary.
- `pscaf plugin check` runs the conformance kit against a plugin build
  and a matrix of host versions (current, previous minor, minimum
  supported).
- Lockfile (`.pscaf/plugins.lock.jsonc`) records resolved ids, versions,
  sources and digests; `pscaf plugin update` performs explicit upgrades
  with compatibility preflight.

### 5.4 Conformance test kit

A reusable crate (`pscaf-plugin-testkit`) plus fixture harness:

- Manifest schema validation and negative cases (bad ranges, duplicate
  ids, path escapes, unknown fields).
- Handshake tests: compatible, host-too-old, plugin-too-new, protocol
  mismatch, timeout, crash, malformed JSON, oversized output.
- Capability golden tests: each declared capability has input/output
  fixtures; outputs must match schema and snapshots.
- Plan safety tests: no absolute paths, no `..`, no writes outside root,
  no symlink following, deterministic ordering, idempotent apply.
- Migration tests: apply from every supported prior version and assert
  metadata/answers upgrade.
- Cross-version matrix: plugin built once, tested against host versions
  N, N-1 and minimum declared.

### 5.5 Plugin lifecycle commands (host)

```
pscaf plugin list                 # discovered, versions, compatibility
pscaf plugin info <id>            # manifest, capabilities, requirements
pscaf plugin check <path|id>      # schema + contract + conformance
pscaf plugin add <source>         # install local/Git/registry (later)
pscaf plugin update [<id>]        # resolve and lock compatible upgrades
pscaf plugin remove <id>
pscaf plugin scaffold <name>      # generate a standalone plugin project
pscaf stacks                      # unchanged UX, backed by plugins
```

---

## 6. Common lifecycle capabilities to back-port

These become host features, generated into every project where relevant
and driven by plugin declarations. Each is exposed as a CLI capability,
a mise task, a Makefile target and (optionally) an MCP tool.

### 6.1 Project model and update engine

- `pscaf init` creates files through a `Plan`; writes an ownership
  manifest with template id/version, checksums and merge policy.
- `pscaf update` re-renders managed files for the recorded template
  version, shows a diff, applies only clean changes; modified managed
  files require `--force`/interactive resolution; seeded files are never
  overwritten after creation.
- `pscaf doctor` verifies metadata, files, tasks, permissions, tool
  versions, plugin compatibility and project invariants; `--fix` repairs
  safe drift and migrates legacy `[_.prj]`.
- Journal + `pscaf undo` for the last apply; `--dry-run` everywhere.

### 6.2 Version and release pipeline

Generic model with plugin adapters that declare version-bearing files:

- `version` (print), `version-check` (all files agree), `bump
  major|minor|patch|revision`, `tag`, `untag`, `retag`, `release-check`,
  `release-prepare`, `release`, `release-push`, `release-verify`.
- Adapters: TOML (`Cargo.toml`, `pyproject.toml`, `pixi.toml`), JSON
  (`package.json`), Debian `changelog`, custom regex/JSONPath entries.
- Tag convention `v<semver>`; release notes from changelog/commits;
  dry-run and `--allow-dirty` policy.
- Optional integration with release-plz/cargo-dist when the stack
  declares them; never required.

### 6.3 CI / release / publish workflows

- Generated `.github/workflows/ci.yml` with stack-specific jobs (build,
  test, lint, package, contract) and a common `release.yml` triggered by
  tags, plus optional `publish-*.yml` fragments (npm, crates.io, PyPI).
- Workflow fragments are contributed by plugins as YAML fragments merged
  by stable keys; the host validates YAML and action pinning policy.
- Local equivalents: `ci-run`, `ci-watch` via `gh` when available.

### 6.4 Debian packaging and Linux desktop

- `debian/` skeleton: `control`, `rules`, `changelog`, `copyright`,
  `manpages`, `source/format`, `lintian-overrides`.
- Binary/manpage/completion/desktop/icon installation driven by plugin
  artifact declarations; multi-binary support.
- Tasks: `deb-pkg`, `deb-clean`, `deb-rebuild`, `deb-install`,
  `deb-reinstall`, `deb-uninstall`, `verify-deb` (lintian + smoke run).
- Man pages generated from the embedded manuals (≤80 columns) or plugin
  manual files; shell completions generated by clap.

### 6.5 Install / uninstall / autostart

- `install`, `uninstall`, `install-desktop`, `install-completions`,
  `install-autostart`, `uninstall-autostart` with XDG paths and
  idempotent behavior.
- systemd user unit or XDG autostart entry only when the plugin declares
  a long-running component; safe defaults otherwise.

### 6.6 Makefile / mise façade and contracts

- Generated `mise.toml` tasks are the source of truth; `Makefile`
  delegates (`make test` → `mise run test`) for discoverability.
- Generated `scripts/contract-*.sh` smoke tests for install/layout/
  metadata invariants; `make contract` / `mise run contract`.
- Generated `AGENTS.md` records invariants, generated-file rules and the
  verification checklist; doctor checks that managed sections are intact.
---

## 7. Optional agent-assisted layer

### 7.1 Boundary

- Baseline `pscaf` builds and runs with `--no-default-features` (no
  network stack, no agent crates) and is fully functional offline.
- Agent features are additive commands (`pscaf agent ...`,
  `pscaf mcp serve`) and MCP tools; they never sit on the critical path of
  `init`, `update`, `doctor`, `release` or `package`.
- Every agent action produces the same typed `Plan` as a human command;
  the host applies it only after policy checks and (by default) an
  explicit confirmation or `--yes`.

### 7.2 MCP server

- Built on `rmcp`, serving stdio by default and optionally streamable
  HTTP with localhost binding and token auth.
- Tools mirror host capabilities: `pscaf.stacks.list`, `pscaf.init.plan`,
  `pscaf.init.apply`, `pscaf.doctor.diagnose`, `pscaf.doctor.fix`,
  `pscaf.update.plan`, `pscaf.update.apply`, `pscaf.version.check`,
  `pscaf.release.plan`, `pscaf.package.plan`, `pscaf.plugin.list`.
- Resources expose read-only project state (metadata, manifest, doctor
  report, stack catalog); prompts provide guided flows.
- Safety: tools declare read-only vs mutating; mutating tools require a
  plan token or confirmation; path policy and dry-run defaults match the
  CLI; no shell execution from agent input.

### 7.3 Agent/client connectors

- A generic OpenAI-compatible connector (Responses and Chat Completions)
  and a generic Anthropic Messages-compatible connector, configured by
  profile: base URL, model, auth env var, headers, timeouts.
- Presets: OpenCode (OpenAI-compatible endpoint), GitHub Copilot
  (OpenAI-compatible endpoint where available), local Ollama/vLLM.
- Capabilities: explain a doctor report, propose a migration plan, draft
  release notes, suggest stack options. Output is always structured and
  validated before use; no free-form file writes.
- Keys come from environment/keyring; never logged; connectors are
  disabled unless explicitly configured.
- Failure policy: if no agent is reachable, commands fall back to
  deterministic output with a single warning line.

### 7.4 Interactive agentic console (owner direction, 2026-12-21)

When the embedded agent layer is built, pscaf also offers an interactive
agentic console launched explicitly with `pscaf agent console` (working
name; never auto-launched). Modeled on coding-agent TUIs such as OpenCode
or GitHub Copilot CLI, it is specialized for pscaf: it presents project
stack/metadata/doctor/plan context, exposes slash commands mapped to host
capabilities (`/stacks`, `/doctor`, `/update`, `/version`,
`/release-check`, `/package`, `/plugins`), and can ask the configured
connector for explanations or plan proposals. It is feature-gated with the
agent layer, never writes files directly, requires explicit host plan
approval for mutations, and degrades to a deterministic local console when
no model is configured.

### 7.5 Agent-related non-goals

- No autonomous multi-step execution without plan approval.
- No remote template or plugin fetching at init time.
- No dependence on a specific vendor SDK; HTTP + JSON only.

---

## 8. Phased delivery plan

Each phase ends with a demonstrable, tested increment and a rollback point.
The Python implementation remains the reference until Phase 6.

### Phase 0 — Decisions, fixtures and safety net (1–2 days)

- Resolve §11 decisions (D-01..D-16) and record them in this plan.
  (Done 2026-12-21 — all option A, see `docs/DECISIONS.md`.)
- Capture golden fixtures from the reference Python CLI in
  `~/dotfiles/tools/pscaf`: for every stack, a generated project tree
  (paths, modes, normalized content), metadata, manuals, doctor reports
  for clean/dirty/legacy projects.
- Add a parity harness that can run both CLIs against the same fixture
  and diff results.
- Freeze the public CLI surface and metadata schema in a contract doc.
- **Exit:** fixtures committed; current tests green (225 passed).

### Phase 1 — Rust host skeleton and init parity (2–3 weeks)

- Expand the current `pscaf init cargo` scaffold into the Rust workspace
  (crates in §4.3), mirroring the future `rust-workspace` stack.
  (Done 2026-12-21: `crates/pscaf-core`, `crates/pscaf-templates`,
  `crates/pscaf-cli`; the remaining crates land with their phases.)
- Implement: manifest parser/validator, plugin registry, template engine,
  `Project`, metadata writer, `init` for all 14 stacks (declarative
  manifests + templates), `stacks`, `help`, `--version`.
  (Done 2026-12-21 for `Project`, metadata writer, the 14 compiled-in
  stack generators with parser-agnostic `ArgSpec` declarations, and the
  CLI surface. The JSONC manifest parser/validator, external plugin
  registry and `Plan`-emitting template engine are deferred to Phase 3
  where they are exercised (accepted as D-19); `plugins/stack-*` will
  then wrap these generators.)
- Implement plan/apply with dry-run, atomic writes and journal.
  (Deferred to Phase 2 per accepted D-19: no user-visible mutation
  command needs `undo` before `update`/`doctor --fix`; `init` writes
  atomically per file.)
- **Exit:** byte-identical generated trees vs golden fixtures (except
  documented timestamps/order), `init`/`stacks`/`help` parity, unit +
  integration tests, manual width check.
  (Exit met 2026-12-21: 78 Phase 1 cases pass for reference and Rust in
  `./scripts/parity --phase 1`; `cargo test`, `clippy -D warnings` and
  the 80-column manual check are green.)

### Phase 2 — Doctor, update and lifecycle core (2–3 weeks)

- Port doctor: detection, metadata parse (TOML + legacy regex fallback),
  expected options, diagnose/fix, `[_.prj]` migration.
- Implement ownership manifest, `update`, `undo`, diff/conflict policy.
- Implement common lifecycle capabilities: version sync adapters, release
  tasks, CI/release workflow generation, Debian packaging, desktop/
  completions/autostart, Makefile/mise façade, contract scripts,
  `AGENTS.md` generation.
- **Exit:** doctor parity on all fixtures; update idempotent and
  reversible; lifecycle tasks work in generated sample projects; packaging
  verified with lintian where available.
  (Progress 2026-12-21: doctor parity is done for all 50 Phase 2 fixtures;
  the Plan/apply engine with journal and `undo` is implemented in
  `pscaf-core` with tests; `pscaf-manifest` and the `update`/`undo`
  commands exist with the lazy-manifest policy of D-20. The agent/CI
  lifecycle extras remain opt-in init flags (`--lifecycle`, `--ci`,
  `--desktop`, `--completions`, `--autostart`); since D-21 (2026-12-30)
  Debian packaging, the version scaffolding and the lifecycle mise tasks
  are part of the default init output, with the Python reference updated
  in lockstep and the golden fixtures re-captured. The update policy now covers conflict refusal,
  `--force`, `--dry-run`, `--prune`, `--interactive` per-file
  resolution and executable-bit repair.)

### Phase 3 — Plugin ecosystem and external plugins (2–3 weeks)

- Extract stack knowledge from Python modules into first-party JSONC
  manifests + templates, initially bundled.
  (Started 2026-12-21: the plugin manifest v1 model with strict
  validation, semver host/API compatibility checks and path containment
  lives in `pscaf-manifest`; `pscaf-plugin` discovers plugins from
  `$PSCAF_PLUGIN_PATH`, `~/.config/pscaf/plugins` and
  `.pscaf/plugins`, rejects duplicate ids and resolves dependencies;
  `pscaf plugin check/list/info/lock/scaffold` expose it,
  `.pscaf/plugins.lock.jsonc` pins manifest digests (changed plugins
  are rejected until re-locked), and `plugin scaffold` generates a
  plugin project that `plugin check` accepts. `pscaf-plugin-sdk`
  defines the JSON-RPC wire types and `pscaf-plugin::hooks` implements
  the stdio hook client (hello/ready handshake, invoke, timeouts).
  `pscaf-plugin-testkit` starts the conformance kit with manifest,
  Plan-safety/idempotence, hook-handshake, capability round-trip and
  host-version matrix helpers, and the scaffolded plugin is checked for
  conformance in the test suite; golden fixture data and the migration
  matrix remain.
  `pscaf-templates` has a deterministic template renderer and bundled
  discovery loads `plugins/stack-cargo/plugin.jsonc` and
  `plugins/stack-node/plugin.jsonc`; the cargo, node/node-ts, react and
  react-native, c, cpp, python-c-ext, go, both linux-driver stacks,
  rust-ffi and uv/pixi generate from plugin-owned template files, with
  byte-exact parity. All 14 stack names are declared by 12 bundled
  manifests; wiring generation through a generic manifest-driven runner
  (instead of the compiled-in stack functions) is the remaining step.)
- Add executable hook protocol (JSON-RPC stdio) + SDK + conformance kit.
- Implement external discovery, lockfile, compatibility preflight,
  `plugin list/info/check/scaffold`.
- Scaffold a standalone plugin project with pscaf; publish one plugin
  (e.g. `stack-cargo`) as a separate crate/repo to prove independence.
- **Exit:** all 14 stacks load as plugins; host works with bundled-only
  and external-only configurations; contract matrix tests pass; plugin
  scaffold builds and passes conformance.

### Phase 4 — Self-hosting and release engineering (1–2 weeks)

- Make the Rust pscaf repository itself a pscaf-managed project: generate
  mise tasks, Makefile, CI/release workflows, Debian packaging, manuals,
  completions, AGENTS.md.
- Implement release/version/tag/verify for pscaf and run a dry-run
  release; produce a `.deb` and install/uninstall smoke test.
- Wire chezmoi deployment (`~/.local/bin/pscaf`) and keep the Python
  binary as fallback.
- **Exit:** `pscaf doctor` clean on its own repo; self-update produces no
  diff; release dry-run and Debian package verification pass; CI runs
  parity + conformance + packaging.

### Phase 5 — Optional agent/MCP layer (1–2 weeks, feature-gated)

- Implement `pscaf mcp serve` with rmcp; expose read-only and plan/apply
  tools; add policy/confirmation.
- Implement OpenAI/Anthropic-compatible connectors and presets; add
  `pscaf agent doctor|explain|plan-release-notes`.
- Implement the feature-gated interactive agentic console
  (`pscaf agent console`, D-18) specialized for pscaf capabilities with
  host-approved plans and deterministic fallback.
- Test with mock servers; test offline fallback; document configuration.
- **Exit:** all baseline tests pass with the feature disabled; MCP tool
  schema tests and connector tests pass; no network in baseline CI.

### Phase 6 — Cutover and cleanup (1 week)

- Dual-run Python and Rust in CI against fixtures; fix remaining diffs.
- Switch `~/.local/bin/pscaf` from the dotfiles Python module to the Rust
  binary; keep a `pscaf-legacy` shim for one release or remove after
  sign-off. Any change to `~/dotfiles/tools/pscaf` happens only at this
  point, as a separate dotfiles change.
- Retire the old Python code path, update `AGENTS.md`, manuals, memory
  notes and graphify index.
- **Exit:** full test matrix green, parity report archived, deployment
  verified, rollback documented.

### Effort estimate

~8–12 weeks of focused work for one developer; Phases 1–2 dominate.
Parallelizable: agent layer (Phase 5) can start once the capability
registry is stable; plugin extraction (Phase 3) can overlap Phase 2 for
independent stacks.

---

## 9. Verification plan

### 9.1 Test layers

| Layer | What | Tooling |
|---|---|---|
| Unit | manifest parsing, ranges, paths, templates, version adapters | `cargo test`, proptest |
| Golden/parity | Python vs Rust output for all stacks/options | fixture harness, `insta` |
| Integration | init → doctor → update → release in temp dirs | `assert_cmd`, `tempfile` |
| Contract | manifest schema, handshake, capability fixtures | `pscaf-plugin-testkit` |
| Compatibility | plugin × host version matrix | CI matrix |
| Migration | legacy metadata, prior template versions | fixture projects |
| Packaging | `.deb` contents, lintian, man/completion/desktop | `dpkg-deb`, lintian |
| Safety | path traversal, symlinks, permissions, atomicity | proptest + fault injection |
| Agent | MCP schemas, mock OpenAI/Anthropic servers, offline | `wiremock`, rmcp tests |
| Docs | manuals ≤80 cols, links, command help snapshots | script + `cargo test` |

### 9.2 Parity harness

- Inputs: stack, options matrix (defaults + each flag + combinations),
  target dir, env (git on/off, packaging on/off).
- Normalize: timestamps, absolute paths, git hashes, ordering where the
  contract allows; everything else byte-exact.
- Outputs: tree manifest (path, mode, sha256), file contents, metadata,
  doctor JSON report, exit codes/stdout/stderr.
- Run Python (reference module in `~/dotfiles/tools/pscaf`) and Rust in
  isolated temp dirs; diff; store report artifact.
- CI gate: no unexplained diffs; each exception documented in
  `fixtures/parity-exceptions.md`.

### 9.3 Contract and compatibility tests

- Schema tests: valid/invalid manifests, unknown fields, path escapes,
  duplicate ids, bad semver.
- Handshake tests: compatible, host too old, plugin too new, protocol
  mismatch, timeout, crash, malformed/oversized messages.
- Capability golden tests per plugin; outputs schema-validated.
- Matrix: host versions {current, previous minor, minimum supported} ×
  plugin versions {current, previous minor}; declarative capabilities
  must work even when hooks are incompatible.

### 9.4 Lifecycle end-to-end scenarios

For representative stacks (`cargo`, `uv`, `node-ts`, `react-native`,
`linux-driver-c`):

1. `init` → `doctor` clean → `update` no-op → `doctor` clean.
2. Modify a managed file → `update` reports conflict; `--force` applies;
   `undo` restores.
3. `version-check` → `bump patch` → `version-check` → `tag` (local) →
   `release-check` → `release --dry-run`.
4. `deb-pkg` → inspect contents → `verify-deb` → install/uninstall in a
   container or temp root.
5. Legacy `[_.prj]` project → `doctor` detects → `--fix` migrates →
   `doctor` clean.
6. Plugin missing/incompatible → clear diagnostic, no partial writes.

### 9.5 Non-functional checks

- Offline: run baseline suite with network disabled.
- Determinism: repeated runs produce identical trees; parallel runs do
  not race.
- Performance: `init` < 2s, `doctor` < 1s for typical projects (targets,
  not gates).
- Security: no shell interpolation of user input; path policy; secrets
  never logged; plugin process sandbox limits.
- Accessibility of output: plain text, no color-only meaning, `--json`
  for machine consumption.
---

## 10. Risks and mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Parity drift between Python and Rust | regressions during migration | golden fixtures frozen in Phase 0; dual-run CI until Phase 6 |
| Plugin contract churn | ecosystem breakage | versioned API, one-major support window, conformance matrix, avoid promising stability before Phase 3 exit |
| Template/update conflicts on user-modified files | data loss | ownership manifest, checksums, explicit conflict resolution, backups, undo |
| Scope creep from ocstudio specifics | host bloats | capability vetting: only generic lifecycle moves to host; project-specific stays in plugin/templates |
| Package/CI maintenance burden | generated projects rot | generate minimal workflow fragments, pin actions, document upgrades via `pscaf update` |
| JSONC/schema validation gaps | bad manifests accepted | JSON Schema + strict Rust deserialization + negative fixtures + fuzzing |
| Malicious external plugins | host compromise | declarative default, explicit trust prompt, sandboxed hooks, no network by default, digest lockfile |
| Agent feature leaking into baseline | offline failure | feature-gated crates, CI job with `--no-default-features`, mock-only tests |
| Manual/docs duplication | drift and >80-col regressions | single source in code/plugin, generated manuals, width test |
| Self-hosting bootstrap confusion | unreproducible builds | documented bootstrap commit + regeneration check in CI |

---

## 11. Decisions — resolved 2026-12-21

**All decisions accepted:** on 2026-12-21 the owner chose option A (the
recommended default) for D-01 through D-16, recorded with rationale in
`docs/DECISIONS.md`. A subsequent decision the same day added D-17 (Rust
executable named `pscafng` during development, renamed back to `pscaf` at
cutover), superseding the binary-name part of D-16. The question text below
is retained as the decision record.

**D-01 Target Rust project scope for pscaf**
- A. Single Cargo workspace with the crates in §4.3, one binary `pscaf`
  (recommended).
- B. Separate repositories per crate from day one.
- C. Monolithic single crate, split later.

**D-02 Plugin execution model**
- A. Declarative plugins by default; optional stdio JSON-RPC hooks;
  WASM later behind same protocol (recommended).
- B. WASM component model from day one.
- C. Native dynamic libraries (`cdylib`/ABI).
- D. Declarative only for now (no executable hooks).

**D-03 Ownership manifest format and location**
- A. `.pscaf/manifest.jsonc` (JSONC, human-readable, recommended).
- B. `.pscaf/manifest.toml` (fits existing TOML metadata).
- C. `[_.pscaf.files]` inside `mise.toml`.
- D. No ownership manifest; three-way merge like Copier.

**D-04 Update semantics for user-modified managed files**
- A. Refuse and show diff; require `--force` or interactive choice
  (recommended).
- B. Three-way merge automatically, conflict markers on failure.
- C. Always overwrite managed files (seeded files untouched).

**D-05 Version policy at migration**
- A. Rust pscaf starts at `2.0.0`, accepts projects generated by Python
  `0.1.0` and migrates them (recommended).
- B. Keep `0.x` until parity complete, then `1.0.0`.
- C. Start at `1.0.0` with compatibility shims.

**D-06 Plugin distribution scope in first release**
- A. Bundled first-party plugins + local directory discovery + lockfile;
  Git/registry later (recommended).
- B. Include Git source install in first release.
- C. Include a crates.io/registry index in first release.

**D-07 Plugin packaging language / build**
- A. Rust SDK crate; plugin binaries compiled with Cargo; standalone
  plugin projects generated by pscaf (recommended).
- B. Language-agnostic executables implementing JSON-RPC; SDKs per
  language later.
- C. Both: Rust first-class, document generic protocol.

**D-08 Lifecycle capabilities enabled by default in generated projects**
- A. Core set (metadata, update, doctor, version, release check, mise
  tasks, Makefile, AGENTS.md, CI) always; Debian/desktop/completions/
  autostart opt-in via flags "where relevant" (recommended).
- B. Everything generated by default for every stack.
- C. Core set only; ocstudio extras opt-in via `--with-lifecycle` flag.

**D-09 Existing Python stack options / CLI compatibility**
- A. Preserve all 14 stacks, flags, manuals and metadata; only add
  new commands/flags (recommended).
- B. Allow renames/cleanups of stack names or flags in 2.0 with aliases.
- C. Remove rarely used stacks.

**D-10 Doctor/update metadata migration policy**
- A. Read `[_.prj]` and `[_.pscaf]`; `doctor --fix` rewrites to
  `[_.pscaf]` and adds ownership manifest (recommended).
- B. Auto-migrate on first `update` without requiring `doctor --fix`.
- C. Only doctor handles legacy; update refuses until fixed.

**D-11 Agent layer scope for first release**
- A. Optional MCP server exposing read-only + plan/apply tools; generic
  OpenAI/Anthropic-compatible client connectors with OpenCode/Copilot
  presets; feature-gated (recommended).
- B. MCP server only; no outbound model clients.
- C. Defer agent layer entirely until after Rust cutover.
- D. Include autonomous multi-step agent loop (not recommended).

**D-12 Repository/ownership of standalone plugins**
- A. Keep first-party plugins in `pscaf` workspace as crates initially,
  move to separate repos once contract stabilizes (recommended).
- B. Separate repositories from day one.
- C. Always ship plugins only bundled; no standalone repos.

**D-13 Repository relationship with the dotfiles module** *(Settled: A)*
- A. Standalone repo `~/Projects/02-pscaf` is canonical for v2; the
  dotfiles Python module stays frozen and operational until the Phase 6
  cutover, then receives a separate replacement change (accepted with the
  fork setup).
- B. Periodically sync generated metadata/tests with the dotfiles module.
- C. Move the new code back into dotfiles once stable.

*(Settled: this plan lives at the repository root `PLAN.md`.)*

**D-14 Rust CLI framework and manual strategy**
- A. `clap` derive for commands/flags, embedded markdown manuals kept
  hand-edited ≤80 cols, clap for completions (recommended).
- B. `clap` for commands plus man-page generation from clap metadata.
- C. Keep embedded manuals as the primary help (current Python style).

**D-15 Legacy Python implementation after cutover**
- A. Keep as `pscaf-legacy` for one release, then delete (recommended).
- B. Delete immediately after parity sign-off.
- C. Keep indefinitely as fallback.

**D-16 Binary and crate naming during development**
- A. Crate/package and binary are named `pscaf`; `pscaf2` is only a
  working label for this repository (recommended; current scaffold uses
  `pscaf`).
- B. Name them `pscaf2` until cutover, then rename to `pscaf`.
- C. Keep a permanent separate name (`pscaf2`).

*(Superseded for the binary name by D-17: the Cargo package stays `pscaf`,
but the development executable was named `pscafng` and is now renamed back to `pscaf` at Phase 6.)*

**D-17 Development executable name** *(ACCEPTED 2026-12-21)*
- The Rust executable was built as `pscafng` for the duration of development
  so it could not collide with the operational Python `pscaf` deployed at
  `~/.local/bin/pscaf`.
- The Cargo package remains `pscaf`.
- At Phase 6 cutover, the executable was renamed back to `pscaf`; no
  permanent second binary name is introduced.

**D-18 Interactive agentic console** *(ACCEPTED 2026-12-21)*
- The embedded agent layer includes an explicit interactive console launch
  (`pscaf agent console`) in Phase 5, modeled on coding-agent TUIs but
  specialized for pscaf functions (context summary, slash commands mapped
  to host capabilities, connector-assisted explanations/plans).
- The console is feature-gated, never writes files directly, requires host
  plan approval for mutations, and falls back to a deterministic local
  console when no model is configured.

**D-21 Default packaging and lifecycle scaffolding** *(ACCEPTED 2026-12-30)*
- `pscaf init <stack>` writes Debian packaging, `VERSION`,
  `scripts/sync-version`, `scripts/release-check` and the `git-init`,
  `github-release`, `version` and `release-check` mise tasks by default
  for every stack.
- `--pkg none` opts out of packaging; `appimage`/`flatpak` add on top of
  the Debian packaging; the `package` task is updated accordingly.
- `pscaf doctor` reports missing lifecycle tasks (`tasks-missing`) and a
  missing `[tool.uv]` (`uv-config-missing`) as fixable issues; the
  tasks-missing repair also restores the scripts and a VERSION file
  seeded from the project manifest when they are absent.
- `--lifecycle` keeps gating the agent/CI extras (AGENTS.md, Makefile,
  CI workflows).
- Supersedes the Debian part of D-08; desktop/completions/autostart stay
  opt-in. The Python reference was updated in lockstep (owner-approved
  exception to D-13/S-02) and all 128 golden fixtures were re-captured
  from it; parity verified byte-exact (128 cases, 256 runs).

---

## Appendix A — current stack inventory and conventions

| Stack | Tools | Marker |
|---|---|---|
| `uv` | python, uv, ruff | `mise.toml` + `pyproject.toml` |
| `pixi` | pixi, ruff | `pixi.toml` |
| `node` | node | `package.json` |
| `node-ts` | node, typescript | `package.json` + `tsconfig.json` |
| `react` | node, vite | `package.json` + `vite.config.ts` |
| `react-native` | node, expo | `package.json` + `app.json` |
| `go` | go | `go.mod` |
| `linux-driver-c` | gcc, make, kernel headers | `Makefile` |
| `linux-driver-rust` | rust, cargo | `Cargo.toml` |
| `c` | gcc/clang, make | `Makefile` / `CMakeLists.txt` |
| `cpp` | cmake, compiler | `CMakeLists.txt` |
| `python-c-ext` | python, uv | `pyproject.toml` |
| `rust-ffi` | rust, cargo | `Cargo.toml` |
| `cargo` | rust, cargo | `Cargo.toml` |

Conventions to preserve:

- Stack module contract today: `add_args(parser)`, `generate(args)`,
  `manual`, optional `detect`, `render`, `diagnose`.
- `pscaf init <stack> [<name>] [options]`; default target is current dir.
- Generated metadata: `[_.pscaf]` and `[_.pscaf.options]` in `mise.toml`.
- Doctor accepts legacy `[_.prj]` and malformed-TOML regex fallback.
- Manuals ≤80 columns; `pscaf help <topic>` and `pscaf init <stack> -h`.
- Reference tests use `/usr/bin/pytest -q ~/dotfiles/tools/pscaf/tests`
  until Rust cutover; this repo uses `mise run test` (`cargo test`).

## Appendix B — ocstudio capability checklist (to mark off in Phases 2–4)

- [ ] Version sync across Cargo.toml/Cargo.lock/package.json/
      plugin.toml/debian/changelog + custom adapters
- [ ] bump/tag/untag/retag/release-check/release-prepare/release/
      release-push/release-verify
- [ ] CI workflow with test, package, contract jobs
- [ ] Release workflow triggered by tags, with provenance where relevant
- [ ] Optional publish workflow fragments (npm/crates/PyPI)
- [ ] Debian packaging skeleton, manpages, icon, desktop, completions,
      lintian overrides, verify-deb
- [ ] install/uninstall/install-desktop/install-completions/
      install-autostart/uninstall-autostart
- [ ] mise tasks + Makefile façade (all targets from ocstudio)
- [ ] Contract scripts + AGENTS.md invariants
- [ ] Update/migration engine + doctor parity
- [ ] Embedded manuals ≤80 cols + generated completions
- [ ] Self-hosted Rust pscaf repository generated and checked by pscaf

---

## Appendix C — sources consulted

- Cookiecutter hooks and templates; Copier update/answers; Yeoman
  generator lifecycle; Projen synthesize/eject; Nx generators and
  migrations; Backstage Software Templates; cargo-generate.
- release-plz, cargo-dist, cargo-release; GitHub Actions trusted
  publishing/provenance.
- Model Context Protocol spec and official Rust SDK (rmcp).
- OpenAI Responses/Chat Completions and Anthropic Messages API docs;
  OpenCode MCP documentation; GitHub Copilot MCP/agent docs.
- Clap documentation (derive, external subcommands, completions);
  JSONC/JSON5 and JSON Schema 2020-12; Rust serde/json5/jsonc-parser.