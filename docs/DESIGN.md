# DESIGN — pscaf 2.0 detailed design

**Status:** Phase 2 complete for the verifiable scope (2026-12-21):
all 128 parity cases pass, the Plan/apply engine, ownership manifest,
`update`/`undo` and the lifecycle generators are implemented (D-21: packaging/version scaffolding default, agent/CI extras opt-in).
Phase 3 started with the plugin manifest v1 contract. This design
document stays the target architecture.
**Source of requirements:** [PLAN.md](../PLAN.md) (architecture, phases, verification).
**Decision record:** [docs/DECISIONS.md](DECISIONS.md) — D-01..D-16 accepted as
option A on 2026-12-21; D-17 (development executable `pscafng`) accepted the
same day.
**Implementation state:** the Rust workspace now has `crates/pscaf-core`
(project model, metadata writer, lifecycle/finish, packaging writers),
`crates/pscaf-templates` (embedded manuals plus the 14 first-party stack
generators) and `crates/pscaf-cli` (clap command tree, manuals, exit
codes), wired through the `pscafng` binary shim in `src/main.rs`
(package `pscaf` 2.0.0). Stacks are compiled-in [`Stack`] plugins with
parser-agnostic `ArgSpec` declarations; the manifest/plugin discovery,
Plan/apply and doctor layers remain design-only until Phases 2–3. The
repository workflow (Makefile, mise tasks, CI/release workflows, Debian
packaging, release script) is implemented as described in §9.3. Every crate,
type, sequence and other diagram below describes the target design unless
explicitly marked as current.

This document is the detailed UML 2.x view of the design. It refines `PLAN.md`
without changing its scope or decisions; if the two disagree, fix the document
that is out of date before merging code.

## Conventions

- Diagrams are PlantUML sources embedded as `plantuml` code fences so they
  stay reviewable and render in any PlantUML-aware Markdown viewer. The
  baseline was validated with PlantUML 1.2024.3 (Java + Graphviz).
- Figure identifiers are `FIG-01`, `FIG-02`, ...; decision identifiers are
  `D-01`..`D-16` from `docs/DECISIONS.md`. Do not reuse one namespace for
  the other.
- Type and field names use Rust notation. `Result<T>` abbreviates
  `Result<T, PscafError>` where the error type is obvious.
- JSONC/TOML snippets are illustrative until the Phase 0 contract document
  freezes exact field names and byte formatting for golden fixtures.
- Package names (`pscaf-core`, `pscaf-plugin-sdk`, ...) are Cargo packages.
- Every architecture, contract, metadata or lifecycle-behaviour change MUST
  update this document in the same change as the code or `PLAN.md`.
  Validate embedded diagrams with `scripts/check-diagrams`.

## Table of contents

1. [Scope, constraints and principles](#1-scope-constraints-and-principles)
2. [System context, actors and use cases](#2-system-context-actors-and-use-cases)
3. [Architecture: packages and components](#3-architecture-packages-and-components)
4. [Core domain model](#4-core-domain-model)
5. [Plugin contract and plugin host](#5-plugin-contract-and-plugin-host)
6. [Lifecycle behaviour and services](#6-lifecycle-behaviour-and-services)
7. [Optional agent-assisted layer](#7-optional-agent-assisted-layer)
8. [CLI surface, manuals and error model](#8-cli-surface-manuals-and-error-model)
9. [Deployment and packaging](#9-deployment-and-packaging)
10. [Cross-cutting concerns](#10-cross-cutting-concerns)
11. [Traceability, phasing and verification](#11-traceability-phasing-and-verification)
12. [Document maintenance](#12-document-maintenance)
- [Appendix A — illustrative metadata and manifest data](#appendix-a--illustrative-metadata-and-manifest-data)

---

## 1. Scope, constraints and principles

`pscaf 2.0` is a single Rust CLI binary that scaffolds and maintains
projects through generic lifecycle capabilities plus per-stack plugins.
During development the executable is named `pscafng` to avoid colliding with
the operational Python `pscaf`; the Cargo package stays `pscaf`, and the
executable is renamed back to `pscaf` at the Phase 6 cutover (D-17). Command
examples below use `pscafng`; they apply to the final `pscaf` name too. It
back-ports the lifecycle features of `oc-context-studio` and preserves
compatibility with the Python `pscaf 0.1.0` reference, which stays untouched
until cutover.

### 1.1 Design constraints derived from accepted decisions

| Decision | Constraint on this design |
|----------|---------------------------|
| D-01 | One Cargo workspace, one host binary (`pscafng` during development, `pscaf` at cutover); crates split per §4.3 of `PLAN.md` plus SDK and testkit. |
| D-02 | Declarative plugin data is the default; executable hooks use versioned stdio JSON-RPC; WASM can be added later behind the same transport-agnostic protocol. |
| D-03 | Ownership state is stored in `.pscaf/manifest.jsonc`; no ownership data in `mise.toml`. |
| D-04 | A modified managed file is never overwritten implicitly: report a conflict and diff; require `--force` or explicit interactive choice. Seeded files are never overwritten after creation. |
| D-05 | Rust `pscaf` version is `2.0.0` at first release; it accepts and migrates projects generated by Python `0.1.0`. |
| D-06 | First release supports bundled first-party plugins, local discovery and a lockfile; Git/registry distribution comes later. |
| D-07 | Plugins are Rust SDK`+`Cargo projects; `pscaf` can scaffold standalone plugin projects. |
| D-08 | Core lifecycle capabilities are always available; Debian/desktop/completions/autostart are opt-in per stack or flag. Amended by D-21 (2026-12-30): Debian packaging and the version/lifecycle scaffolding (VERSION, sync-version/release-check scripts, git-init/github-release/version/release-check mise tasks) are part of the default init output; desktop/completions/autostart remain opt-in. |
| D-09 | Preserve the 14 existing stacks, CLI commands, flags, manuals and metadata formats; only add new surface. |
| D-10 | Read both `[_.prj]` and `[_.pscaf]`; `doctor --fix` rewrites metadata to `[_.pscaf]` and adds the ownership manifest. |
| D-11 | Agent features are optional, feature-gated and additive: MCP server plus generic OpenAI/Anthropic-compatible connectors; baseline never requires them. |
| D-12 | First-party plugins start as workspace crates and can move to standalone repositories later. |
| D-14 | `clap` derive for commands/flags/completions; embedded manuals stay ≤80 columns. |
| D-15 | Legacy Python can remain deployable as `pscaf-legacy` for one release after cutover. |
| D-16 | Package name is `pscaf`; `pscaf2` is only the repository working label. Binary naming is superseded by D-17. |
| D-17 | Development executable is `pscafng`; it is renamed back to `pscaf` when the Rust version is complete (Phase 6 cutover). |

### 1.2 Non-negotiable invariants encoded in the design

1. **Agent-optional baseline.** `cargo build --no-default-features` builds a
   complete offline host; no lifecycle command performs a network call.
2. **Host owns mutation.** Plugins, generators and agents only return typed
   `Plan` fragments or outputs. Path validation, ownership checks, diffing,
   atomic writes, backups, journal and undo are exclusively in the host.
3. **Explicit two-way contract.** Manifest schema, API version, host semver
   range, capability versions, dependency ranges and the `hello`/`ready`
   handshake are checked before any executable capability runs.
4. **Deterministic, reviewable output.** Stable ordering, injected clock for
   timestamps, no hidden network, byte-exact golden fixtures.
5. **Manuals and generated docs ≤80 columns.** Enforced by a width test.
6. **No secrets in code or logs.** Agent API keys come from environment or
   keyring, are redacted, and baseline tests need none.

---

## 2. System context, actors and use cases

`pscaf` runs locally against a project directory. External systems are
optional or development-time only: the Python reference is used by the parity
harness during migration (never at runtime), CI executes generated workflow
files, and MCP clients / model endpoints are reached only in the optional
agent feature.

| Actor | Interaction |
|-------|-------------|
| Developer | Runs `pscafng init/update/doctor/undo/release/package` (final name `pscaf`); edits project files; resolves conflicts. |
| CI / release automation | Runs generated lifecycle tasks (`mise run`, `make`, workflows); calls `pscafng doctor`, `version-check`, `release-*`, `deb-*` (final name `pscaf`). |
| Agent (via MCP) | Lists capabilities/tools and requests plans or diagnosis; mutating calls require policy approval/plan token. |
| Plugin author | Authors JSONC manifests, templates, migrations and optional SDK-based hooks; runs `pscafng plugin check`. |
| External systems (optional) | MCP client, OpenAI/Anthropic-compatible endpoint, local Ollama/vLLM; never required by baseline. |

```plantuml
@startuml fig01-use-cases
!theme plain
skinparam shadowing false
left to right direction

actor "Developer" as Dev
actor "CI / Release" as CI
actor "Agent (optional,\nvia MCP)" as Agent
actor "Plugin author" as Author

rectangle "pscaf 2.0 host (baseline offline)" {
  usecase "Initialize project\ninit" as UC_Init
  usecase "Check project\ndoctor" as UC_Doctor
  usecase "Fix drift / migrate\ndoctor --fix" as UC_Fix
  usecase "Update managed files\nupdate" as UC_Update
  usecase "Undo last apply\nundo" as UC_Undo
  usecase "Inspect catalog\nstacks / help / plugin" as UC_Catalog
  usecase "Manage plugins\nplugin list/info/check/add" as UC_Plugins
  usecase "Scaffold plugin project\nplugin scaffold" as UC_Scaffold
  usecase "Version, tag and release\nversion-* / release-*" as UC_Release
  usecase "Package and install\ndeb-* / install*" as UC_Package
  usecase "Diagnose project\n(doctor report)" as UC_Diagnose
}

rectangle "Optional agent feature" {
  usecase "Expose capabilities as MCP tools" as UC_Mcp
  usecase "Assist with explanation/plans\nvia model connectors" as UC_Assist
}

Dev --> UC_Init
Dev --> UC_Doctor
Dev --> UC_Fix
Dev --> UC_Update
Dev --> UC_Undo
Dev --> UC_Catalog
Dev --> UC_Release
Dev --> UC_Package
CI --> UC_Doctor
CI --> UC_Release
CI --> UC_Package
Author --> UC_Plugins
Author --> UC_Scaffold
Agent --> UC_Mcp
UC_Mcp ..> UC_Init : requests plan
UC_Mcp ..> UC_Doctor : read-only
UC_Mcp ..> UC_Update : requests plan
UC_Assist ..> UC_Diagnose : needs
UC_Doctor ..> UC_Diagnose : produces
@enduml
```

---

## 3. Architecture: packages and components

### 3.1 Cargo workspace packages (package diagram)

This refines `PLAN.md` §4.3. The seven host crates from the plan are
supplemented by `pscaf-plugin-sdk` (plugin side of the contract, §5.3 of the
plan) and `pscaf-plugin-testkit` (shared conformance kit, §5.4 of the plan).
Dependencies are acyclic; `pscaf-cli` is the only composition root and
`pscaf-agent` is behind the optional `agent` Cargo feature.

| Crate | Responsibility | Depends on (host crates) |
|-------|----------------|--------------------------|
| `pscaf-plugin-sdk` | Protocol wire types, `hello`/`ready` helpers, capability dispatch, `host_requires!` macro. No I/O. | — |
| `pscaf-manifest` | JSONC loader with source spans; schemas and strict validators for plugin manifest v1, ownership manifest v1, plugin lockfile v1; path-containment checks. | `pscaf-plugin-sdk` |
| `pscaf-core` | Project model, metadata store, ownership model, `Plan`/`PlanOp`, validator, applier, journal/undo, capability registry, policy engine, error model, `Clock`/`FileSystem` abstractions. | `pscaf-manifest`, `pscaf-plugin-sdk` |
| `pscaf-templates` | Deterministic template renderer, toolchain/version-file adapters, workflow/CI, packaging, install/desktop, contract and `AGENTS.md` generators. Emits `Plan` fragments only. | `pscaf-core` |
| `pscaf-plugin` | Discovery (bundled, local, lockfile), dependency/capability resolution, compatibility checks, hook process launcher and JSON-RPC client, built-in plugin registration. | `pscaf-manifest`, `pscaf-core`, `pscaf-templates`, `pscaf-plugin-sdk` |
| `pscaf-doctor` | Check engine, built-in checks, stack detection, diagnostics, fix planner, migration engine (including legacy `[_.prj]` migration). | `pscaf-core`, `pscaf-manifest`, `pscaf-templates` |
| `pscaf-cli` | `clap` derive command tree, manuals, completions, exit codes, wiring of all host services; feature-gates `pscaf-agent`. | all host crates, optional `pscaf-agent` |
| `pscaf-agent` (`feature = "agent"`) | `rmcp` MCP server (stdio + optional localhost HTTP), tool catalog/policy/plan tokens, OpenAI/Anthropic-compatible connectors and presets, secret redaction. | `pscaf-core`, `pscaf-manifest` |
| `pscaf-plugin-testkit` | Conformance fixture harness, manifest negative tests, handshake/RPC simulation, schema and plan-safety assertions; dev-dependency only. | `pscaf-plugin-sdk`, `pscaf-manifest`, `pscaf-core`, `pscaf-plugin` |
| `plugins/stack-*` (14) | First-party stack plugins: `plugin.jsonc`, templates, manuals, migrations, optional hook crate using the SDK. Bundled into the binary. | `pscaf-plugin-sdk` |
| `fixtures/` | Golden inputs/outputs and parity exceptions (`fixtures/parity-exceptions.md`). Data only. | — |

```plantuml
@startuml fig02-workspace-packages
!theme plain
skinparam shadowing false
skinparam packageStyle rectangle

package "pscaf workspace (one host binary: pscafng dev / pscaf cutover)" {
  package "pscaf-cli" as CLI
  package "pscaf-core" as CORE
  package "pscaf-manifest" as MANIFEST
  package "pscaf-templates" as TEMPLATES
  package "pscaf-plugin" as PLUGIN
  package "pscaf-doctor" as DOCTOR
  package "pscaf-plugin-sdk" as SDK
  package "pscaf-plugin-testkit" as TESTKIT
  package "Optional: pscaf-agent\n(feature = agent)" as AGENT
  package "plugins/stack-*\n(14 first-party plugins)" as STACKS
}

package "External plugins\n(standalone Cargo projects)" as EXTERNAL
package "Data and tests" as DATA {
  package "fixtures/" as FIXTURES
}

CLI ..> CORE : commands, services
CLI ..> TEMPLATES
CLI ..> PLUGIN
CLI ..> DOCTOR
CLI ..> AGENT : <<feature = agent>>
CORE ..> MANIFEST
CORE ..> SDK : protocol/version types
TEMPLATES ..> CORE : Plan/PlanOp, PathPolicy
PLUGIN ..> MANIFEST
PLUGIN ..> CORE
PLUGIN ..> TEMPLATES
PLUGIN ..> SDK : wire protocol
DOCTOR ..> CORE
DOCTOR ..> MANIFEST
DOCTOR ..> TEMPLATES
MANIFEST ..> SDK
AGENT ..> CORE
AGENT ..> MANIFEST
TESTKIT ..> SDK
TESTKIT ..> MANIFEST
TESTKIT ..> CORE
TESTKIT ..> PLUGIN
STACKS ..> SDK
EXTERNAL ..> SDK
CLI ..> FIXTURES : golden parity tests
@enduml
```

### 3.2 Runtime components and ports (component diagram)

The runtime is composed from replaceable components behind narrow ports so
that CLI, MCP tools and tests all drive the same capability registry.

| Component | Port / interface | Implementations |
|-----------|------------------|-----------------|
| CLI frontend | `CapabilityInvoker` | `clap` command handlers, future MCP tools |
| Capability registry | `CapabilityHandler` | Core host handlers, plugin hook handlers, declarative plugin handlers |
| Plan engine | `PlanSource`, `PlanSink` | Templates, generators, doctor fixes, plugin fragments |
| Ownership store | `OwnershipRepository` | JSONC manifest via `pscaf-manifest` |
| Template engine | `TemplateRenderer` | Built-in deterministic renderer |
| Toolchain adapters | `VersionFileAdapter`, `ToolDetector` | TOML/JSON/Debian-changelog/custom; mise tool probing |
| Plugin host | `HookTransport` | Bundled declarative plugins, stdio JSON-RPC hooks |
| Doctor | `DoctorCheck` | Core checks + plugin-contributed checks/migrations |
| Agent gateway | `McpTool`, `AgentConnector` | `rmcp` tools; OpenAI/Anthropic-compatible connectors |

```plantuml
@startuml fig03-runtime-components
!theme plain
skinparam shadowing false

component "CLI frontend\n(clap + manuals)" as CLI
component "MCP server /\nagent tools (optional)" as MCP
component "Capability\nregistry" as CAP
component "Lifecycle core\n(init/update/undo)" as LIFE
component "Plan engine\n(validate/apply/journal)" as PLAN
component "Doctor engine\n(checks/fixes/migrations)" as DOC
component "Plugin host\n(discovery/contract/RPC)" as PH
component "Template engine\n+ generators" as TPL
component "Ownership &\nmetadata store" as OWN
component "Filesystem /\nproject tree" as FS

interface "CapabilityInvoker" as IInv
interface "PlanSink" as IPS
interface "HookTransport" as IHT
interface "DoctorCheck" as IDC
interface "AgentConnector" as IAC

CLI --> IInv
MCP --> IInv : feature = agent
IInv --> CAP
CAP --> LIFE
CAP --> DOC
CAP --> PH
LIFE --> PLAN
DOC --> PLAN : fixes
PH --> IPS : plan fragments
TPL --> IPS : generated files
PLAN --> IPS
PLAN --> OWN : manifest, metadata
PLAN --> FS : atomic writes, backups
PH --> IHT
IHT ..> PH : JSON-RPC
DOC --> IDC
MCP --> IAC : optional
CAP ..> OWN : capability state
@enduml
```

Key port rules:

- `CapabilityHandler` implementations never receive a raw filesystem handle.
  They receive a read-only project snapshot and return a `CapabilityResult`
  containing a `PlanFragment` (mutating) or typed output (read-only).
- `PlanEngine` is the only component that writes project files; it applies a
  single validated `Plan` atomically with backup/journal.
- `HookTransport` is transport-agnostic; the v1 implementation is a child
  process speaking JSON-RPC 2.0 over stdio. A later WASM transport implements
  the same interface without changing capabilities.

---

## 4. Core domain model

### 4.1 Project aggregate and Plan/apply engine (class diagram)

`Project` is the aggregate root loaded from a project directory. It combines
the parsed metadata, the ownership manifest (if present), and the active
plugin set. All mutation passes through a typed `Plan`: an ordered list of
`PlanOp` values produced by templates, lifecycle generators, doctor fixes or
plugin fragments. `PlanValidator` and `PathPolicy` run before `Applier`
touches the filesystem; `Applier` writes atomically, keeps backups and
records a journal entry so `undo` can restore the previous state.

```plantuml
@startuml fig04-core-domain
!theme plain
skinparam shadowing false
hide empty members

package "pscaf-core" {
  class Project {
    +root: Utf8PathBuf
    +metadata: ProjectMetadata
    +ownership: OwnershipManifest
    +plugins: PluginSet
    +load(root): Result<Project>
  }
  class ProjectLoader
  class ProjectMetadata {
    +schema: u32
    +stack: StackId
    +created: Date
    +options: BTreeMap<String, OptionValue>
    +is_legacy: bool
  }
  class MetadataStore {
    +read(root): Result<ProjectMetadata>
    +read_legacy(root): Option<ProjectMetadata>
    +plan_write(patch): PlanOp
  }
  class OwnershipRepository
  class OwnershipManifest {
    +schema_version: u32
    +template: TemplateRef
    +files: BTreeMap<RelPath, ManagedFile>
  }
  class ManagedFile {
    +path: RelPath
    +kind: FileKind
    +sha256: ContentHash
    +mode: FileMode
    +source: Option<TemplateRef>
  }
  enum FileKind {
    Managed
    Seeded
    UserOwned
    Generated
  }
  class TemplateRef {
    +plugin_id: PluginId
    +version: SemVer
    +template_path: String
  }
  class RelPath
  class ContentHash
  class FileMode
  class PluginSet {
    +active: Vec<PluginId>
  }
  class Plan {
    +id: PlanId
    +origin: PlanOrigin
    +ops: Vec<PlanOp>
  }
  abstract class PlanOp
  class WriteFileOp
  class RemoveFileOp
  class UpdateMetadataOp
  class AddTaskFragmentOp
  class PlanValidator
  class PathPolicy
  class Applier
  class ApplyOptions {
    +dry_run: bool
    +force: bool
    +interactive: bool
  }
  class ApplyReport {
    +status: ApplyStatus
    +diff: Diff
    +conflicts: Vec<Conflict>
    +journal_id: Option<JournalId>
  }
  enum ApplyStatus {
    DryRun
    Applied
    Refused
    RolledBack
  }
  class Diff
  class Conflict {
    +path: RelPath
    +reason: ConflictReason
  }
  class Journal
  class JournalEntry
  class BackupStore
  interface FileSystem
  interface Clock
}

Project "1" *-- "1" ProjectMetadata
Project "1" *-- "1" OwnershipManifest
Project "1" *-- "0..*" PluginSet
ProjectLoader ..> Project : loads
OwnershipManifest "1" *-- "0..*" ManagedFile : files
ManagedFile --> RelPath
ManagedFile --> FileKind
ManagedFile --> ContentHash
ManagedFile --> FileMode
ManagedFile --> TemplateRef : source
OwnershipManifest --> TemplateRef : template

Plan "1" *-- "1..*" PlanOp : ordered ops
PlanOp <|-- WriteFileOp
PlanOp <|-- RemoveFileOp
PlanOp <|-- UpdateMetadataOp
PlanOp <|-- AddTaskFragmentOp
WriteFileOp --> RelPath
WriteFileOp --> FileKind : claim
WriteFileOp --> FileMode
ApplyOptions --> Applier : configures
Applier --> Plan : consumes
Applier --> PlanValidator : preflight
Applier --> PathPolicy : path checks
Applier --> FileSystem
Applier --> BackupStore
Applier --> Journal : records
Journal "1" *-- "0..*" JournalEntry
JournalEntry --> BackupStore : pre-images
Applier --> ApplyReport : produces
ApplyReport --> Diff
ApplyReport --> Conflict
ApplyReport --> ApplyStatus
PlanValidator --> PathPolicy

note bottom of OwnershipRepository
  Reads .pscaf/manifest.jsonc via pscaf-manifest.
  Legacy projects have no manifest until doctor --fix.
end note
note right of PlanValidator
  Rejects absolute paths, '..',
  symlink traversal, duplicate
  destinations and ownership
  violations before any write.
end note
@enduml
```

Ownership kinds and their update/apply semantics:

| `FileKind` | Written at init | During `update` | User edit handling |
|-------------|-----------------|------------------|--------------------|
| `Managed` | Yes | Re-rendered from recorded template/plugin version | Checksum mismatch → conflict/diff; overwrite only with `--force`/interactive |
| `Seeded` | Yes | Never re-rendered after creation | Treated as user-owned; host never overwrites |
| `Generated` | Yes | Regenerated deterministically by host or generator | Checksum tracked; user edits follow managed conflict rule unless explicitly relaxed by generator policy |
| `UserOwned` | No | Never written; only recorded for awareness/policy | Untouched |

Additional core rules:

- Every `PlanOp` destination is a normalized relative path. `PathPolicy`
  rejects absolute paths, `..`, symlink traversal (lstat on every component),
  non-regular targets, reserved paths outside the allowed roots, duplicate
  destinations in one plan, and paths exceeding platform length limits.
- `Applier` performs a preflight (validate + conflict classification) before
  any write. A refused plan performs zero writes. A failed commit rolls back
  already-written files from pre-images and reports `RolledBack`.
- `Journal` stores pre-images, created paths and post-digests in
  `.pscaf/journal/`; `undo` restores the last completed apply and refuses if
  the project changed since that apply. A project-level advisory lock
  serializes concurrent applies.
- `Clock` and `FileSystem` are injected ports; production uses system time
  and OS filesystem, tests use a fixed clock and in-memory/temp filesystems.
  All maps that affect output ordering are `BTreeMap` or explicitly sorted.

### 4.2 Capability registry and policy layer (class diagram)

CLI commands, MCP tools and agent flows share one capability registry. A
capability is described by a versioned descriptor with input/output JSON
Schemas and a `mutating` flag. Mutating capabilities never write: they
return a `PlanFragment` that the host assembles into a `Plan`, validates
and applies only after `PolicyEngine` approval. Agent-originated mutations
require a single-use `PlanToken` bound to the previewed plan hash and
explicit confirmation.

```plantuml
@startuml fig05-capability-policy
!theme plain
skinparam shadowing false
hide empty members

class CapabilityId
class CapabilityKey {
  +id: CapabilityId
  +version: SemVer
}
class CapabilityDescriptor {
  +key: CapabilityKey
  +summary: String
  +input_schema: SchemaRef
  +output_schema: SchemaRef
  +mutating: bool
}
interface CapabilityHandler {
  +invoke(input: Value, ctx: InvocationContext): Result<CapabilityResult>
}
class CapabilityRegistry {
  +register(provider): Result<()>
  +resolve(id, range): Option<CapabilityKey>
  +invoke(req: Invocation): Result<CapabilityResult>
}
class Invocation {
  +capability: CapabilityKey
  +input: Value
  +context: InvocationContext
}
class InvocationContext {
  +origin: Origin
  +policy: PolicyContext
  +dry_run: bool
  +view: ReadOnlyProjectView
}
class ReadOnlyProjectView
enum Origin {
  Cli
  Plugin
  Agent
}
enum CapabilityResult {
  ReadOnly
  ProposedPlan
}
class PlanFragment {
  +origin: Origin
  +ops: Vec<PlanOp>
}
class PlanAssembler {
  +assemble(fragments): Result<Plan>
}
class PolicyEngine {
  +evaluate(req: PolicyRequest): PolicyDecision
}
class PolicyContext {
  +origin: Origin
  +plan_token: Option<PlanToken>
  +confirmed: bool
}
class PlanToken {
  +plan_hash: Digest
  +single_use: bool
}
enum PolicyDecision {
  Allow
  Deny
  RequireConfirmation
}

CapabilityRegistry "1" o-- "0..*" CapabilityHandler : providers
CapabilityHandler --> CapabilityDescriptor : declares
CapabilityDescriptor --> CapabilityKey
CapabilityKey --> CapabilityId
Invocation --> CapabilityKey
Invocation --> InvocationContext
InvocationContext --> Origin
InvocationContext --> PolicyContext
InvocationContext --> ReadOnlyProjectView
CapabilityRegistry ..> PolicyEngine : checks
PolicyEngine ..> PolicyContext
PolicyEngine --> PolicyDecision
PolicyContext --> PlanToken
CapabilityResult --> PlanFragment : ProposedPlan returns
PlanAssembler --> PlanFragment : consumes
PlanAssembler --> Plan : produces
note bottom of CapabilityHandler
  Handlers never write files.
  Mutating capabilities return PlanFragment;
  only the host applies it after policy checks.
end note
@enduml
```

### 4.3 Example project state after `init` (object diagram)

The object diagram shows a generated `cargo` project immediately after
`pscafng init cargo demo`: metadata lives in `mise.toml`, ownership lives
in `.pscaf/manifest.jsonc`, the plugin lockfile records the bundled
first-party plugin, and the active plugin exposes declarative capabilities.

```plantuml
@startuml fig06-project-objects
!theme plain
skinparam shadowing false

object "project : Project" as project {
  root = "/home/dev/demo"
  stack = "cargo"
}
object "meta : ProjectMetadata" as meta {
  schema = 1
  stack = "cargo"
  created = "2026-12-21"
  options.rust = "latest"
  is_legacy = false
}
object "mise : File" as mise {
  path = "mise.toml"
  contains = "[_.pscaf] + tasks"
}
object "own : OwnershipManifest" as own {
  schema_version = 1
  template = "dev.pscaf.stack.cargo@1.2.0"
}
object "mf1 : ManagedFile" as mf1 {
  path = "mise.toml"
  kind = Managed
  sha256 = "a1b2..."
}
object "mf2 : ManagedFile" as mf2 {
  path = "AGENTS.md"
  kind = Managed
  sha256 = "c3d4..."
}
object "lock : PluginLockfile" as lock {
  schemaVersion = 1
  entries = 1
}
object "entry : LockEntry" as entry {
  id = "dev.pscaf.stack.cargo"
  version = "1.2.0"
  source = Bundled
  digest = "sha256:..."
}
object "active : ActivePlugin" as active {
  declarative = true
  hooks = false
  capabilities = init, detect, doctor, version-sync, package.deb
}

project --> meta : metadata
project --> own : .pscaf/manifest.jsonc
project --> lock : .pscaf/plugins.lock.jsonc
project --> mise : project file
meta ..> mise : read/write [_.pscaf]
own --> mf1 : files
own --> mf2 : files
mf1 ..> mise : tracks digest
lock --> entry : entries
entry --> active : activates
@enduml
```

### 4.4 Persistent model summary

| Store | Location | Owner | Purpose |
|-------|----------|-------|---------|
| Project metadata | `mise.toml` `[_.pscaf]` + `[_.pscaf.options]` | `MetadataStore` / `pscaf-manifest` | Stack identity, schema, creation date, stack options; legacy `[_.prj]` read-compatible. |
| Ownership manifest | `.pscaf/manifest.jsonc` | `OwnershipRepository` / `pscaf-manifest` | Template/plugin provenance, managed/seeded/generated/user-owned files, checksums, modes. |
| Plugin lockfile | `.pscaf/plugins.lock.jsonc` | `pscaf-plugin` | Resolved external plugin ids, versions, sources and digests. |
| Journal | `.pscaf/journal/` | `Journal` | Pre-images and metadata for `undo` of the last apply. |
| Transient staging | `.pscaf/tmp/` | `Applier` | Staged writes and lock file during apply. |

Exact field names and schema versions are frozen by the Phase 0 contract
document; illustrative JSONC payloads are in [Appendix A](#appendix-a--illustrative-metadata-and-manifest-data).

---

## 5. Plugin contract and plugin host

### 5.1 Manifest, capabilities and lockfile model (class diagram)

A plugin is a JSONC manifest plus optional data files (templates, manuals,
migration data, workflow fragments) and optional executable hooks. The
manifest is validated strictly and normalized into immutable structs before
activation. `PluginManifest` is the v1 schema; unknown top-level fields are
rejected, unknown capability names are retained but only activated if the
host recognizes them (with a warning).

```plantuml
@startuml fig07-manifest-model
!theme plain
skinparam shadowing false
hide empty members

package "pscaf-manifest" {
  class PluginManifest {
    +schema_version: u32
    +api_version: ApiVersion
    +id: ReverseDnsId
    +name: String
    +version: SemVer
    +description: String
    +host: HostReq
    +provides: Vec<CapabilityDecl>
    +requires: Requirements
    +stacks: Vec<StackDecl>
    +contributions: Contributions
    +hooks: Option<HookSpec>
    +migrations: Vec<MigrationDecl>
    +metadata: PluginMetadata
  }
  class HostReq {
    +version: VersionReq
  }
  class CapabilityDecl {
    +capability: CapabilityId
    +version: SemVer
  }
  class Requirements {
    +plugins: Vec<PluginDep>
    +tools: Vec<ToolReq>
  }
  class PluginDep {
    +id: ReverseDnsId
    +version: VersionReq
  }
  class ToolReq {
    +name: String
    +version: VersionReq
    +source: ToolSource
  }
  enum ToolSource {
    Mise
    Path
  }
  class StackDecl {
    +name: StackName
    +summary: String
    +marker: String
    +options_schema: SchemaRef
    +detect: Vec<DetectRule>
    +templates: PathBuf
    +manual: Option<PathBuf>
  }
  class DetectRule {
    +file_glob: String
    +priority: u16
  }
  class Contributions {
    +files: Vec<PathBuf>
    +tasks: Vec<PathBuf>
    +workflows: Vec<PathBuf>
    +packaging: Vec<PathBuf>
    +agent_tools: Vec<PathBuf>
  }
  class HookSpec {
    +transport: HookTransportKind
    +command: String
    +protocol: Version
    +timeout_ms: u64
  }
  enum HookTransportKind {
    StdioJsonRpc
  }
  class MigrationDecl {
    +from: Version
    +to: Version
    +file: PathBuf
  }
  class PluginMetadata {
    +license: Option<String>
    +homepage: Option<String>
    +maintainers: Vec<String>
  }
  class PluginLockfile {
    +schema_version: u32
    +entries: Vec<LockEntry>
  }
  class LockEntry {
    +id: ReverseDnsId
    +version: SemVer
    +source: PluginSource
    +source_path: Option<Utf8PathBuf>
    +digest: ContentDigest
  }
  enum PluginSource {
    Bundled
    LocalDir
    ProjectLocal
  }
}

PluginManifest "1" *-- "1" HostReq
PluginManifest "1" *-- "0..*" CapabilityDecl : provides
PluginManifest "1" *-- "1" Requirements
PluginManifest "1" *-- "0..*" StackDecl
PluginManifest "1" *-- "1" Contributions
PluginManifest "0..1" *-- "0..1" HookSpec : hooks
PluginManifest "1" *-- "0..*" MigrationDecl : migrations
PluginManifest "1" *-- "1" PluginMetadata
Requirements "1" *-- "0..*" PluginDep : plugins
Requirements "1" *-- "0..*" ToolReq : tools
ToolReq --> ToolSource
StackDecl "1" *-- "0..*" DetectRule : detect
PluginLockfile "1" *-- "0..*" LockEntry : entries
LockEntry --> PluginSource

note right of PluginManifest
  id: reverse-DNS, immutable, unique
  version: SemVer
  apiVersion: major must match host
  host.version: semver range
  Pure data: no remote includes;
  relative paths stay in plugin root.
end note
note bottom of PluginLockfile
  .pscaf/plugins.lock.jsonc
  Pins id/version/source/digest of
  resolved external plugins.
end note
@enduml
```

Contract rules checked during manifest validation:

1. `id` is reverse-DNS, globally unique and immutable; renaming requires a
   new id plus a migration alias.
2. `version`, capability versions and dependency ranges are SemVer;
   `apiVersion` matches the host's supported major; `host.version` is
   evaluated against the running host version.
3. `schemaVersion` selects the manifest schema (v1 initially); manifests
   with unsupported schema versions are rejected with the expected schema.
4. Contribution paths must exist, be regular files inside the plugin root,
   contain no symlink traversal, and stay within size limits. When a lockfile
   entry exists, contents must match its digest.
5. No includes or fetches at load time; all manifest data is local and pure.
6. Unknown top-level fields are rejected; unknown capability names are
   preserved but only activated if the host knows the capability, emitting a
   warning otherwise.

### 5.2 Plugin host runtime (class diagram)

`PluginRegistry` orchestrates discovery → load → validation → dependency
resolution → capability matching → activation. Discovery order is:
compiled-in bundled plugins first, then `$PSCAF_PLUGIN_PATH`, then
`~/.config/pscaf/plugins`, then project-local `.pscaf/plugins` (subject to a
trust prompt). Duplicate ids are rejected; a project-local plugin cannot
shadow a bundled plugin silently.

```plantuml
@startuml fig08-plugin-host
!theme plain
skinparam shadowing false
hide empty members

package "pscaf-plugin" {
  class PluginRegistry {
    +discover(ctx: HostContext): Result<PluginSet>
    +active(): Vec<ActivePlugin>
    +diagnostics(): Vec<PluginDiagnostic>
  }
  class PluginDiscoverer {
    +sources: Vec<DiscoverySource>
    +scan(ctx): Vec<PluginCandidate>
  }
  enum DiscoverySource {
    Bundled
    EnvPath
    UserDir
    ProjectLocal
  }
  class ManifestLoader {
    +load(root, source): Result<PluginCandidate>
  }
  class PluginCandidate {
    +root: PluginRoot
    +source: DiscoverySource
    +manifest: PluginManifest
    +trusted: bool
  }
  class TrustPolicy {
    +check(candidate, grant): TrustDecision
  }
  class PluginValidator {
    +validate(candidate, ctx): Result<ValidatedPlugin, Vec<PluginDiagnostic>>
  }
  class DependencyResolver {
    +resolve(valid: Vec<ValidatedPlugin>, ctx): Result<ActivationOrder>
  }
  class CapabilityMatcher {
    +match(provides, catalog): CapabilityMatch
  }
  class HostCapabilityCatalog {
    +supported: BTreeMap<CapabilityId, Vec<SemVer>>
  }
  interface ToolDetector {
    +detect(name: String): Option<DetectedTool>
  }
  class PluginActivator {
    +activate(order, ctx): Vec<ActivePlugin>
  }
  class ActivePlugin {
    +id: ReverseDnsId
    +version: SemVer
    +state: ActivationState
    +capabilities: Vec<CapabilityKey>
    +hook: Option<HookClient>
  }
  enum ActivationState {
    Discovered
    DeclarativeActive
    Spawning
    Ready
    HookDisabled
    Rejected
  }
  class PluginDiagnostic {
    +plugin_id: Option<ReverseDnsId>
    +severity: Severity
    +code: String
    +message: String
  }
  class PluginLockfileStore {
    +read(root): Result<Option<PluginLockfile>>
    +write(entries): PlanOp
  }
  class HookLauncher {
    +spawn(spec: HookSpec, root: PluginRoot): Result<HookProcess>
  }
  class HookClient {
    +hello(host: HelloParams): Result<HandshakeOutcome>
    +invoke(cap: CapabilityKey, input: Value): Result<Value>
    +shutdown()
  }
  class HookProcess
  interface HookTransport {
    +send(msg: JsonRpcMessage): Result<()>
    +recv(timeout): Result<JsonRpcMessage>
    +kill()
  }
  class StdioJsonRpcTransport
  class ValidatedPlugin
  class ActivationOrder
  class HostContext {
    +host_version: SemVer
    +catalog: HostCapabilityCatalog
    +project_root: Option<Utf8PathBuf>
    +global_plugin_dirs: Vec<Utf8PathBuf>
    +tool_detector: &ToolDetector
  }
}

PluginRegistry --> PluginDiscoverer
PluginRegistry --> PluginValidator
PluginRegistry --> DependencyResolver
PluginRegistry --> CapabilityMatcher
PluginRegistry --> PluginActivator
PluginRegistry --> PluginLockfileStore
PluginDiscoverer --> ManifestLoader
PluginDiscoverer --> TrustPolicy
PluginDiscoverer --> PluginCandidate
PluginCandidate --> PluginManifest
PluginValidator --> HostContext
PluginValidator --> PluginDiagnostic
PluginValidator --> ValidatedPlugin
DependencyResolver --> ToolDetector : requires.tools
DependencyResolver --> ActivationOrder
CapabilityMatcher --> HostCapabilityCatalog
PluginActivator --> HookLauncher
PluginActivator --> ActivePlugin
PluginActivator --> ActivationState
HookLauncher --> HookProcess
HookProcess --> HookTransport
HookTransport <|.. StdioJsonRpcTransport
HookClient --> HookTransport
PluginActivator --> HookClient : creates for hooks
@enduml
```

Validation and activation rules:

- **Dependency resolution** is topological; cycles, missing dependencies,
  incompatible version ranges and duplicate ids are fatal for the affected
  plugin and reported with the full chain.
- **Tool checks** use `ToolDetector` (mise/PATH). Missing or too-old tools
  produce warnings for `init` and errors for `release`/`package`
  capabilities.
- **Capability matching** checks provided capability names/versions against
  `HostCapabilityCatalog`. Unknown capabilities are disabled with a warning;
  incompatible versions disable only the affected capability.
- **Two-way activation**: the host validates the manifest before starting
  hooks, and the plugin-side SDK verifies the host's `hello` and returns
  `ready`; a hook failure disables only executable capabilities while
  declarative capabilities of the same plugin remain active.
- **Sandbox for hooks**: child process runs with `cwd = project root`, a
  clean allowlisted environment, no inherited secrets by default, a wall-clock
  timeout from `HookSpec.timeout_ms`, bounded stdout/stderr and message size,
  and forced termination on timeout or protocol violation.

### 5.3 Plugin activation and hook lifecycle (state machine)

```plantuml
@startuml fig09-plugin-activation-states
!theme plain
skinparam shadowing false

[*] --> Discovered
Discovered --> Loaded : manifest parsed (JSONC)
Loaded --> Rejected : schema / id / path / size error
Loaded --> TrustRequired : project-local or external source
TrustRequired --> Rejected : trust denied
TrustRequired --> Validated : trust granted
Loaded --> Validated : bundled or already trusted
Validated --> Rejected : host/api/dependency/digest error
Validated --> Resolved : dependencies and tools checked
Resolved --> DeclarativeActive : no hooks
Resolved --> Spawning : hooks declared
Spawning --> Ready : hello / ready compatible
Spawning --> DeclarativeActive : timeout, crash, malformed or mismatch\n(hooks disabled + diagnostic)
DeclarativeActive --> [*]
Ready --> [*]
Rejected --> [*]

note right of DeclarativeActive
  Declarative capabilities (templates,
  detect rules, doctor checks, migrations)
  work without any executable hook.
end note
note bottom of Rejected
  No partial activation; diagnostic
  names the plugin, host version and
  expected compatibility range.
end note
@enduml
```

### 5.4 Handshake interaction (sequence diagram)

The hook protocol is JSON-RPC 2.0 over stdio, framed with
`Content-Length` headers (LSP style), UTF-8 JSON, with `hello` sent by the
host and `ready` returned by the plugin SDK. The SDK's `host_requires!`
macro embeds the manifest's host range and the conformance kit asserts that
manifest, SDK and plugin binary agree.

```plantuml
@startuml fig10-plugin-handshake
!theme plain
skinparam shadowing false
autonumber

participant "PluginRegistry\n(host)" as Host
participant "HookLauncher" as Launch
participant "HookProcess" as Proc
participant "pscaf-plugin-sdk\n(plugin side)" as Sdk

Host -> Host : validate manifest, host range,\ncapabilities, contributions
Host -> Launch : spawn(HookSpec, clean env, cwd=project root)
Launch -> Proc : start executable (limits applied)
activate Proc
Host -> Launch : send hello
Launch -> Proc : JSON-RPC "hello"\n{protocol, hostVersion, capabilities}

alt compatible
  Proc -> Sdk : dispatch hello
  Sdk -> Sdk : verify protocol, apiVersion and\ncompiled host requirements
  Sdk --> Proc : result ready\n{protocol, apiVersion, pluginVersion, capabilities}
  Proc --> Launch : ready response
  Launch --> Host : HandshakeOutcome::Ready
  Host -> Host : verify capabilities; ActivePlugin(state=Ready)
else protocol / API / capability mismatch
  Proc -> Sdk : dispatch hello
  Sdk --> Proc : error {code: incompatible, expected, got}
  Proc --> Launch : error response / exit
  Launch --> Host : HandshakeOutcome::Incompatible
  Host -> Host : disable executable capabilities;\nkeep declarative active; emit diagnostic
else timeout / crash / malformed output
  Launch -> Proc : kill process
  Launch --> Host : HandshakeOutcome::Unavailable
  Host -> Host : disable hooks; keep declarative active;\nemit diagnostic
end
deactivate Proc
@enduml
```

### 5.5 Capability invocation and host-owned mutation (sequence diagram)

This flow is shared by CLI commands, MCP tools and tests. A handler receives
a read-only project view; a mutating capability returns a `PlanFragment`.
The host assembles, validates and (if requested and authorized) applies the
plan. No plugin code ever writes project files directly.

```plantuml
@startuml fig11-capability-invocation
!theme plain
skinparam shadowing false
autonumber

actor Caller
participant "CapabilityRegistry" as Reg
participant "PolicyEngine" as Pol
participant "CapabilityHandler\n(host or plugin)" as Handler
participant "HookClient" as Hook
participant "Plugin SDK" as Sdk
participant "PlanAssembler\n+ PlanValidator" as Pass
participant "Applier" as App
participant "ProjectFS" as FS

Caller -> Reg : invoke(capability, input, origin, options)
Reg -> Pol : evaluate(request, context)
alt denied
  Pol --> Reg : Deny(reason)
  Reg --> Caller : error (no side effects)
else allowed
  Pol --> Reg : Allow / RequireConfirmation satisfied
  Reg -> Handler : invoke(input, ReadOnlyProjectView)
  alt executable plugin capability
    Handler -> Hook : capability/invoke
    Hook -> Sdk : JSON-RPC request
    Sdk --> Hook : typed output or PlanFragment
    Hook --> Handler : validated wire response
  else host or declarative plugin
    Handler -> Handler : compute output or PlanFragment
  end
  alt read-only capability
    Handler --> Reg : CapabilityResult::ReadOnly(output)
    Reg --> Caller : output
  else mutating capability
    Handler --> Reg : CapabilityResult::ProposedPlan(fragment)
    Reg -> Pass : assemble + validate(fragment, PathPolicy)
    Pass --> Reg : Plan or policy error
    alt dry-run or preview only
      Reg -> App : compute_diff(plan)
      App --> Reg : Diff (no writes)
      Reg --> Caller : plan summary + diff
    else apply
      Reg -> App : apply(plan, ApplyOptions)
      App -> FS : preflight conflicts; backup; temp+rename; journal
      FS --> App : result
      App --> Reg : ApplyReport
      Reg --> Caller : ApplyReport
    end
  end
end
@enduml
```

---

## 6. Lifecycle behaviour and services

Every lifecycle operation follows the same pattern: read project state,
compute a typed `Plan` (or a read-only report), validate it, then either
show a diff/dry-run or apply it atomically with backup and journal. This
section details the doctor/migration services and the main behavioural flows.

### 6.1 Doctor and migration services (class diagram)

`DoctorEngine` runs core checks and plugin-contributed checks against the
project, aggregates diagnostics, and (with `--fix`) asks `FixPlanner` for a
`Plan` containing only safe repairs. Fixes are applied through the same
`PlanValidator`/`Applier` pipeline as `init` and `update`. Legacy metadata
`[_.prj]` is read transparently; `doctor --fix` migrates it to `[_.pscaf]`
and adds the ownership manifest baseline.

```plantuml
@startuml fig12-doctor-services
!theme plain
skinparam shadowing false
hide empty members

package "pscaf-doctor" {
  class DoctorEngine {
    +diagnose(project, plugin_set, ctx): DoctorReport
    +fix(report, project, options): FixOutcome
  }
  class DoctorOptions {
    +fix: bool
    +force: bool
    +interactive: bool
    +json: bool
  }
  class DoctorReport {
    +diagnostics: Vec<Diagnostic>
    +summary: Summary
  }
  class Summary {
    +errors: usize
    +warnings: usize
    +infos: usize
  }
  class Diagnostic {
    +code: DiagnosticCode
    +severity: Severity
    +category: CheckCategory
    +message: String
    +path: Option<RelPath>
    +remedy: Option<Remedy>
    +fixable: bool
  }
  enum Severity {
    Error
    Warning
    Info
  }
  enum CheckCategory {
    Metadata
    Ownership
    Files
    Tasks
    Tools
    Plugins
    Stack
    AgentsContract
  }
  class Remedy {
    +kind: RemedyKind
    +description: String
  }
  enum RemedyKind {
    MigrateLegacyMetadata
    CreateOwnershipManifest
    RepairGeneratedFile
    UpdateMiseTask
    ReportOnly
  }
  interface DoctorCheck {
    +id(): CheckId
    +run(ctx: CheckContext): Vec<Diagnostic>
  }
  class MetadataCheck
  class OwnershipCheck
  class FileDigestCheck
  class TaskCheck
  class ToolVersionCheck
  class PluginCompatibilityCheck
  class StackDetectionCheck
  class AgentsContractCheck
  class CheckContext {
    +project: &Project
    +plugins: &PluginSet
    +tools: &ToolDetector
  }
  class StackDetector {
    +detect(root, plugin_set): DetectionResult
  }
  class DetectionResult {
    +stack: StackName
    +priority: u16
    +candidates: Vec<StackName>
  }
  class FixPlanner {
    +plan(report, project, options): Result<Option<Plan>>
  }
  class MigrationEngine {
    +plan_migrations(from, to): Vec<PlanOp>
    +plan_legacy_metadata(project): Result<PlanFragment>
  }
  class LegacyMetadataMigration
  class DoctorCheckRegistry {
    +register(check: Box<dyn DoctorCheck>)
    +checks(): Vec<&dyn DoctorCheck>
  }
  class FixOutcome {
    +report_before: DoctorReport
    +apply_report: Option<ApplyReport>
    +report_after: Option<DoctorReport>
  }
}

DoctorEngine --> DoctorCheckRegistry
DoctorEngine --> StackDetector
DoctorEngine --> FixPlanner
DoctorEngine --> DoctorReport
DoctorEngine --> FixOutcome
DoctorOptions --> DoctorEngine : configures
DoctorReport "1" *-- "0..*" Diagnostic
DoctorReport "1" *-- "1" Summary
Diagnostic --> Severity
Diagnostic --> CheckCategory
Diagnostic --> Remedy
Remedy --> RemedyKind
DoctorCheckRegistry "1" o-- "0..*" DoctorCheck
DoctorCheck <|.. MetadataCheck
DoctorCheck <|.. OwnershipCheck
DoctorCheck <|.. FileDigestCheck
DoctorCheck <|.. TaskCheck
DoctorCheck <|.. ToolVersionCheck
DoctorCheck <|.. PluginCompatibilityCheck
DoctorCheck <|.. StackDetectionCheck
DoctorCheck <|.. AgentsContractCheck
DoctorCheck --> CheckContext
CheckContext --> ToolDetector
StackDetector --> DetectionResult
FixPlanner --> MigrationEngine
MigrationEngine --> LegacyMetadataMigration
FixOutcome --> DoctorReport
FixOutcome --> ApplyReport
@enduml
```

Doctor checks are deterministic and side-effect free. Fix planning respects
the same ownership/conflict policy as `update`: only safe, fixable drift is
planned; user-modified files are reported with a diff and require
`--force`/interactive confirmation. Migration order is by version range and
recorded in the manifest/lock state so reruns are idempotent.

### 6.2 Init workflow (activity diagram)

```plantuml
@startuml fig13-init-activity
!theme plain
skinparam shadowing false
start

:Parse CLI arguments
(stack, name, options, flags);
:Resolve stack plugin via PluginRegistry;
if (plugin compatible?) then (yes)
else (no)
  :Emit diagnostic naming plugin, host
and expected compatibility range;
  stop
endif
if (required tools present?) then (yes)
else (warnings allowed for init)
  :Record tool warning (non-fatal for init);
endif

:Build TemplateContext
(name, stack options, plugin versions, clock);
:Collect plugin contributions
(files, tasks, workflows, packaging);
:Render templates deterministically;
:Assemble typed Plan
(files, metadata [_.pscaf], tasks,
ownership entries, plugin lock entries);
:Validate Plan with PathPolicy and ownership rules;
if (plan valid?) then (yes)
else (no)
  :Report policy errors (zero writes);
  stop
endif

if (--dry-run?) then (yes)
  :Show diff and plan summary (zero writes);
  stop
endif

:Apply plan atomically
(stage, backup, commit, journal);
if (git setup enabled?) then (yes)
  :Initialize git and stage generated files;
endif
:Report created files and suggested next tasks;
stop
@enduml
```

### 6.3 Init interaction (sequence diagram)

```plantuml
@startuml fig14-init-sequence
!theme plain
skinparam shadowing false
autonumber

actor User
participant "pscafng CLI" as CLI
participant "PluginRegistry" as PR
participant "TemplateEngine" as TE
participant "Planner" as PL
participant "PlanValidator" as PV
participant "Applier" as AP
participant "ProjectFS" as FS

User -> CLI : init cargo demo [options] [--dry-run]
CLI -> PR : discover + resolve stack "cargo"
PR --> CLI : stack contributions + plugin diagnostics
CLI -> TE : render(context, contributions)
TE --> CLI : rendered files + task/metadata fragments
CLI -> PL : assemble_plan(rendered fragments, metadata, manifest)
PL --> CLI : Plan
CLI -> PV : validate(plan, PathPolicy)
PV --> CLI : Ok or policy errors (stop on error)
alt --dry-run
  CLI -> AP : compute_diff(plan)
  AP --> CLI : Diff (zero writes)
  CLI --> User : plan summary + diff
else apply
  CLI -> AP : apply(plan, ApplyOptions)
  AP -> FS : preflight, backup, stage, atomic rename, journal
  FS --> AP : write result
  AP --> CLI : ApplyReport
  CLI --> User : created files + next steps
end
@enduml
```

### 6.4 Update and conflict policy (activity diagram)

```plantuml
@startuml fig15-update-activity
!theme plain
skinparam shadowing false
start

:Load Project
(metadata + ownership manifest + plugin set);
if (ownership manifest exists?) then (yes)
else (no)
  :Bootstrap manifest from the
current tree (D-20): matching files
become managed, differing files seeded;
  :Write .pscaf/manifest.jsonc;
  stop
endif

:Re-render managed/generated files for
recorded template and plugin versions;
:Compare each file's current digest
with manifest checksum;
:Classify paths: unchanged, missing,
user-modified, seeded;

if (--force?) then (yes)
  :Plan overwrite for user-modified files
(backup old content);
else (no)
  if (interactive?) then (yes)
    :Ask per modified file:
overwrite / keep / abort;
  else (no)
    :Record conflict(path, diff) for user-modified files;
  endif
endif

if (seeded files present?) then (yes)
  :Never overwrite seeded files;
endif

:Assemble Plan of creates/updates
(excluding unresolved conflicts);
if (no operations?) then (yes)
  :Report project up to date;
  stop
endif

if (unresolved conflicts exist?) then (yes)
  :Print conflicts + diff; zero writes;
  stop
endif

if (--dry-run?) then (yes)
  :Print diff; zero writes;
  stop
endif

:Apply plan atomically (backup + journal);
:Report changed files; undo restores pre-images;
stop
@enduml
```

Conflict rules in short: an unchanged managed file is updated silently; a
user-modified managed file is never overwritten without `--force` or an
interactive choice; a missing managed file is recreated; seeded files are
never rewritten after creation; unresolved conflicts abort the whole plan
with zero writes.

### 6.5 Doctor --fix and legacy metadata migration (sequence diagram)

```plantuml
@startuml fig16-doctor-fix-sequence
!theme plain
skinparam shadowing false
autonumber

actor User
participant "pscafng CLI" as CLI
participant "DoctorEngine" as Doc
participant "DoctorCheck\n(core + plugin)" as Check
participant "FixPlanner" as Fix
participant "MigrationEngine" as Mig
participant "PlanValidator" as PV
participant "Applier" as AP
participant "ProjectFS" as FS

User -> CLI : doctor --fix [--dry-run]
CLI -> Doc : diagnose(project)
Doc -> Check : run all checks
Check --> Doc : diagnostics (metadata, legacy, files,\ntasks, tools, plugins, stack, contracts)
Doc -> Fix : plan(diagnostics, project, options)

alt legacy [_.prj] and other fixable drift
  Fix -> Mig : plan_legacy_metadata(project)\n(TOML read or regex fallback)
  Mig --> Fix : PlanFragment\n(rewrite [_.pscaf] + add manifest baseline)
  Fix --> Doc : Plan (safe repairs only)
  Doc -> PV : validate(plan, PathPolicy)
  PV --> Doc : Ok
  alt --dry-run
    Doc -> AP : compute_diff(plan)
    AP --> Doc : Diff (zero writes)
    Doc --> CLI : diagnostics + planned diff
  else apply fixes
    Doc -> AP : apply(plan, ApplyOptions)
    AP -> FS : preflight, backup, stage, rename, journal
    FS --> AP : write result
    AP --> Doc : ApplyReport
    Doc -> Doc : re-run checks on updated project
    Doc --> CLI : report_after + ApplyReport
  end
else no fixable diagnostics
  Fix --> Doc : None
  Doc --> CLI : DoctorReport (exit 0 if clean, 1 if errors)
else fixable but conflicting/unsafe
  Fix --> Doc : refusal/conflict diagnostics
  Doc --> CLI : report with diff; zero writes
end
@enduml
```

Legacy migration reads both TOML `[_.prj]` and the malformed-TOML regex
fallback used by the Python reference, rewrites metadata to `[_.pscaf]`
without discarding unrelated `mise.toml` content, and adds an ownership
manifest recording the current tree as the baseline. It runs through the
normal backup/journal path so `undo` can restore the pre-migration state.

### 6.6 Project metadata and drift lifecycle (state machine)

```plantuml
@startuml fig17-project-lifecycle-states
!theme plain
skinparam shadowing false

[*] --> Uninitialized
Uninitialized --> Legacy : [_.prj] detected
Uninitialized --> Clean : init applied ([_.pscaf] + manifest)
Legacy --> Clean : doctor --fix applied\n(metadata migrated + manifest added)
Clean --> Drifted : managed file modified, deleted\nor recorded checksum mismatch
Drifted --> Clean : update or doctor --fix applied
Drifted --> Conflicted : update without --force\n(user-modified managed file)
Conflicted --> Clean : --force or interactive overwrite applied
Conflicted --> Drifted : user keeps file; conflict acknowledged
Clean --> Clean : update produces zero diff (idempotent)

note right of Conflicted
  Update refuses the whole plan,
  shows a diff, performs zero writes.
end note
note bottom of Legacy
  doctor reads legacy metadata
  transparently; only --fix rewrites it.
end note
@enduml
```

### 6.7 Version, release, packaging and workflow generators (class diagram)

Generators are deterministic functions from project context + plugin
contributions to `PlanFragment`s. Plugins declare version-bearing files via
adapters and contribute packaging/workflow fragments as data; the host owns
merging, validation and writing.

```plantuml
@startuml fig18-release-packaging-services
!theme plain
skinparam shadowing false
hide empty members

package "pscaf-templates" {
  class VersionEngine {
    +read_state(project): Result<VersionState>
    +check(project): Result<VersionCheck>
    +plan_bump(project, kind: BumpKind): Result<Plan>
  }
  enum BumpKind {
    Major
    Minor
    Patch
    Revision
  }
  interface VersionFileAdapter {
    +id(): AdapterId
    +detect(root): Vec<VersionLocation>
    +read(loc): Result<SemVer>
    +plan_write(loc, version): PlanOp
  }
  class TomlVersionAdapter
  class JsonVersionAdapter
  class DebianChangelogAdapter
  class CustomVersionAdapter
  class VersionState {
    +locations: Vec<VersionLocation>
  }
  class VersionLocation {
    +path: RelPath
    +pointer: String
    +version: SemVer
  }
  class VersionCheck {
    +consistent: bool
    +mismatches: Vec<VersionLocation>
  }
  class ReleaseEngine {
    +release_check(project): Vec<Diagnostic>
    +plan_tag(project, tag): Result<Plan>
    +verify_release(project): ReleaseReport
  }
  interface GitAdapter {
    +is_clean(root): Result<bool>
    +current_tag(): Option<String>
    +plan_create_tag(tag): PlanOp
    +plan_push(tag): PlanOp
  }
  class WorkflowGenerator {
    +plan_ci(ctx): Result<PlanFragment>
    +plan_release(ctx): Result<PlanFragment>
    +plan_publish(ctx): Result<Option<PlanFragment>>
  }
  class WorkflowFragmentMerger {
    +merge(fragments): Result<String>
  }
  class WorkflowFragment
  class TaskFragment
  class PackagingGenerator {
    +plan_debian(ctx): Result<PlanFragment>
    +plan_manpages(ctx): Result<PlanFragment>
    +plan_desktop(ctx): Result<PlanFragment>
    +plan_completions(ctx): Result<PlanFragment>
  }
  class ArtifactDecl {
    +name: String
    +binary: String
    +icon: Option<PathBuf>
    +desktop: Option<PathBuf>
    +manpages: Vec<PathBuf>
    +completions: Vec<Shell>
    +autostart: Option<AutostartUnit>
  }
  class FacadeGenerator {
    +plan_mise_tasks(ctx, tasks): PlanFragment
    +plan_makefile(ctx): PlanFragment
  }
  class AgentsContractGenerator {
    +plan_agents_md(ctx): PlanFragment
    +plan_contract_scripts(ctx): PlanFragment
  }
  class PlanFragment
  class Plan
  class UpdateFileOp
}

VersionEngine --> VersionFileAdapter
VersionFileAdapter <|.. TomlVersionAdapter
VersionFileAdapter <|.. JsonVersionAdapter
VersionFileAdapter <|.. DebianChangelogAdapter
VersionFileAdapter <|.. CustomVersionAdapter
VersionEngine --> VersionState
VersionState "1" *-- "0..*" VersionLocation
VersionEngine --> VersionCheck
VersionEngine --> Plan : plan_bump returns
VersionFileAdapter --> Plan : emits UpdateFileOp
ReleaseEngine --> VersionEngine
ReleaseEngine --> GitAdapter
ReleaseEngine --> Diagnostic
WorkflowGenerator --> WorkflowFragment
WorkflowGenerator --> WorkflowFragmentMerger
WorkflowFragmentMerger --> WorkflowFragment
WorkflowGenerator --> PlanFragment : emits
PackagingGenerator --> ArtifactDecl
PackagingGenerator --> PlanFragment : emits
FacadeGenerator --> TaskFragment
FacadeGenerator --> PlanFragment : emits
AgentsContractGenerator --> PlanFragment : emits
PlanFragment --> Plan : assembled
Plan "1" *-- "1..*" PlanOp
UpdateFileOp --|> PlanOp
@enduml
```

Generator responsibilities and produced artefacts:

| Capability / task | Generator | Outputs (via `Plan`) |
|-------------------|-----------|------------------------|
| `version`, `version-check`, `bump`, `tag`, `untag`, `retag`, `release-check`, `release-prepare`, `release`, `release-push`, `release-verify` | `VersionEngine`, `ReleaseEngine`, `GitAdapter` | Updated version-bearing files (TOML/JSON/Debian changelog/custom pointers), tag/release plans, verification report. |
| `ci.yml`, `release.yml`, optional publish workflows | `WorkflowGenerator`, `WorkflowFragmentMerger` | `.github/workflows/ci.yml`, `release.yml`, optional `publish-*.yml`; fragments merged by stable keys with pinned actions. |
| `deb-pkg`, `deb-clean`, `deb-rebuild`, `deb-install`, `deb-reinstall`, `deb-uninstall`, `verify-deb` | `PackagingGenerator` | `debian/` skeleton, man pages (≤80 cols or plugin manuals), shell completions, SVG icon, `.desktop`, lintian overrides, multi-binary adapters. |
| `install`, `uninstall`, `install-desktop`, `install-completions`, `install-autostart`, `uninstall-autostart` | `PackagingGenerator` / install layout | Idempotent XDG install/uninstall tasks; optional systemd user unit or XDG autostart only when declared. |
| mise tasks + Makefile façade + contracts + `AGENTS.md` | `FacadeGenerator`, `AgentsContractGenerator` | Generated `mise.toml` tasks, Makefile delegating to mise, `scripts/contract-*.sh`, managed sections of `AGENTS.md`. |

### 6.8 Version bump and release verification (sequence diagram)

```plantuml
@startuml fig19-release-sequence
!theme plain
skinparam shadowing false
autonumber

actor User
participant "pscafng CLI" as CLI
participant "VersionEngine" as VE
participant "Version adapters\n(TOML/JSON/changelog)" as VA
participant "ReleaseEngine" as RE
participant "PlanValidator" as PV
participant "Applier" as AP
participant "ProjectFS" as FS
participant "GitAdapter" as Git

== bump ==
User -> CLI : version bump patch [--dry-run]
CLI -> VE : read_state(project)
VE -> VA : detect + read version locations
VA --> VE : VersionState
VE -> VE : compute new version + per-file PlanOps\n(changelog entry, package metadata)
VE --> CLI : Plan
CLI -> PV : validate(plan, PathPolicy)
PV --> CLI : Ok
alt --dry-run
  CLI -> AP : compute_diff(plan)
  AP --> CLI : Diff (zero writes)
  CLI --> User : planned version bump
else apply
  CLI -> AP : apply(plan, ApplyOptions)
  AP -> FS : atomic writes + journal
  AP --> CLI : ApplyReport
  CLI --> User : version updated
end

== release-check / release ==
User -> CLI : release-check (or release --dry-run)
CLI -> RE : release_check(project)
RE -> VE : check(project)
VE --> RE : VersionCheck
RE -> Git : is_clean(), current_tag()
Git --> RE : repository state
RE --> CLI : diagnostics (version agreement,\nclean tree, tools, plugin compatibility)
alt checks fail
  CLI --> User : diagnostics + exit 1 (no tag)
else checks pass and --dry-run
  CLI --> User : tag/release plan + notes (no side effects)
else checks pass and release requested
  CLI -> RE : plan_tag(project, "v<version>")
  RE --> CLI : Plan
  CLI -> AP : apply(plan)
  AP -> FS : journal tag step
  CLI --> User : tagged / release steps complete
end
@enduml
```

Release checks are read-only and fail closed: dirty git tree, inconsistent
version-bearing files, missing required tools, incompatible plugins or failed
generated contracts stop tagging with a non-zero exit code. `--dry-run`
always stops before side effects.

---

## 7. Optional agent-assisted layer

The agent layer is compiled only with the Cargo feature `agent` and lives in
`pscaf-agent`. Baseline `init`, `update`, `doctor`, `release` and
`package` never depend on it; with the feature disabled the binary contains
no MCP server or HTTP client. MCP tools are thin wrappers over the same
capability registry and policy layer described in §4.2. The optional
interactive console (`pscaf agent console`, D-18) reuses the same registry,
policy gate and connectors.

### 7.1 Agent components (class diagram)

```plantuml
@startuml fig20-agent-layer
!theme plain
skinparam shadowing false
hide empty members

package "pscaf-agent (feature = agent)" {
  class McpServer {
    +serve_stdio(): Result<()>
    +serve_http(bind: SocketAddr, auth: HttpAuth): Result<()>
  }
  class HttpAuth {
    +token: SecretString
    +localhost_only: bool
  }
  class ToolCatalog {
    +tools: Vec<ToolDescriptor>
    +from_registry(reg: &CapabilityRegistry): ToolCatalog
  }
  class ToolDescriptor {
    +name: String
    +capability: CapabilityKey
    +mutating: bool
    +description: String
    +input_schema: SchemaRef
    +output_schema: SchemaRef
  }
  class ToolGate {
    +authorize(tool, ctx: ToolCallContext): PolicyDecision
  }
  class ToolCallContext {
    +transport: TransportKind
    +plan_token: Option<PlanToken>
    +confirmed: bool
  }
  enum TransportKind {
    Stdio
    Http
  }
  class PlanTokenStore {
    +issue(plan_hash): PlanToken
    +consume(token, plan_hash): Result<()>
    +expire_old()
  }
  class AgentService {
    +explain_doctor(report): Result<Explanation>
    +propose_migration(report): Result<MigrationSuggestion>
    +draft_release_notes(commits): Result<ReleaseNotes>
    +suggest_options(stack): Result<Vec<OptionSuggestion>>
  }
  interface AgentConnector {
    +complete(req: ModelRequest): Result<ModelResponse>
  }
  class OpenAiConnector {
    +responses(req): Result<ModelResponse>
    +chat_completions(req): Result<ModelResponse>
  }
  class AnthropicConnector {
    +messages(req): Result<ModelResponse>
  }
  class AgentProfile {
    +base_url: Url
    +model: String
    +auth_env: String
    +headers: BTreeMap<String, String>
    +timeout: Duration
  }
  class PresetRegistry {
    +presets: BTreeMap<String, AgentProfile>
  }
  class SecretSource {
    +resolve(env_name): Option<SecretString>
  }
  class Redactor {
    +redact(text): String
  }
  interface SchemaValidator {
    +validate(value, schema): Result<()>
  }
  class FallbackHandler {
    +deterministic_result(): StructuredValue
    +warning(): String
  }
  class StructuredValue <<value object>>
}

McpServer --> ToolCatalog
McpServer --> ToolGate
McpServer --> HttpAuth : HTTP transport only
ToolCatalog "1" *-- "0..*" ToolDescriptor
ToolGate --> ToolCallContext
ToolGate --> PlanTokenStore
ToolDescriptor --> CapabilityKey
AgentService --> AgentConnector
AgentConnector <|.. OpenAiConnector
AgentConnector <|.. AnthropicConnector
OpenAiConnector --> AgentProfile
AnthropicConnector --> AgentProfile
PresetRegistry "1" *-- "0..*" AgentProfile
AgentConnector --> SecretSource
AgentConnector --> Redactor
AgentService --> SchemaValidator
AgentService --> FallbackHandler : when unavailable
FallbackHandler --> StructuredValue
AgentService --> StructuredValue : returns validated
@enduml
```

Design rules:

- **Tools and resources.** `ToolCatalog` projects the capability registry and
  plugin-declared `agent_tools` contributions into MCP tools/resources.
  Initial tool names: `pscaf.stacks.list`, `pscaf.init.plan`,
  `pscaf.init.apply`, `pscaf.doctor.diagnose`, `pscaf.doctor.fix`,
  `pscaf.update.plan`, `pscaf.update.apply`, `pscaf.version.check`,
  `pscaf.release.plan`, `pscaf.package.plan`, `pscaf.plugin.list`.
  Resources expose read-only project state (metadata, ownership manifest,
  doctor report, stack catalog).
- **Policy and confirmation.** Read-only tools run directly. Mutating tools
  first return a plan preview with a single-use `PlanToken` bound to the
  plan hash; applying requires the matching token plus an explicit
  confirmation (CLI prompt or MCP elicitation). No shell execution from agent
  input; path policy and dry-run defaults are identical to the CLI.
- **Transports.** stdio is the default MCP transport. Optional streamable
  HTTP binds to localhost only and requires a bearer token; it is never
  enabled implicitly.
- **Connectors.** `OpenAiConnector` supports OpenAI-compatible Responses and
  Chat Completions endpoints; `AnthropicConnector` supports the Messages
  API. Both use HTTP + JSON, not vendor SDKs. Presets cover OpenCode,
  GitHub Copilot (where an OpenAI-compatible endpoint is available), and
  local Ollama/vLLM.
- **Secrets and validation.** API keys resolve from environment or keyring
  through `SecretSource`, are redacted from logs/diagnostics, and are never
  written to project files. Every structured model response is validated
  before use; agent output can propose a plan but never writes files.
- **Offline fallback.** If no connector is configured or the endpoint is
  unreachable, `AgentService` returns deterministic output with a single
  warning line and a normal exit code.

### 7.2 MCP plan/apply and connector fallback (sequence diagram)

```plantuml
@startuml fig21-agent-flow
!theme plain
skinparam shadowing false
autonumber

participant "MCP client / agent" as Agent
participant "McpServer\n(feature = agent)" as MCP
participant "ToolGate +\nPlanTokenStore" as Gate
participant "CapabilityRegistry\n+ Planner" as Reg
participant "User\n(confirmation)" as User
participant "Applier" as AP
participant "ProjectFS" as FS

== MCP tool call with host-owned mutation ==
Agent -> MCP : tools/list
MCP --> Agent : tools + input schemas (from catalog)
Agent -> MCP : tools/call pscaf.init.plan {stack, name}
MCP -> Gate : authorize (read-only/planning)
Gate --> MCP : Allow
MCP -> Reg : invoke init plan capability
Reg --> MCP : Plan + diff + plan_token(plan_hash)
MCP --> Agent : plan preview + single-use plan_token

Agent -> MCP : tools/call pscaf.init.apply {plan_token}
MCP -> Gate : authorize (mutating, token, confirmed?)
alt token valid and user confirms
  Gate -> Gate : consume token, hash matches current plan
  Gate --> MCP : Allow
  User --> Gate : explicit confirmation
  MCP -> Reg : apply assembled plan
  Reg -> AP : apply(plan, ApplyOptions)
  AP -> FS : preflight, backup, atomic writes, journal
  FS --> AP : completed
  AP --> Reg : ApplyReport
  Reg --> MCP : ApplyReport
  MCP --> Agent : structured result
else denied, expired or unconfirmed
  Gate --> MCP : Deny / RequireConfirmation
  MCP --> Agent : policy error; zero writes
end

== Optional model connector with offline fallback ==
Actor User2 as U2
participant "pscafng CLI\nagent ..." as CLI
participant "AgentService" as Svc
participant "AgentConnector\n(OpenAI / Anthropic)" as Conn
participant "SchemaValidator" as Val

U2 -> CLI : agent explain-doctor / draft-release-notes
CLI -> Svc : request(context)
Svc -> Conn : structured request (key from env/keyring)
alt endpoint reachable and configured
  Conn --> Svc : JSON response
  Svc -> Val : validate against output schema
  Val --> Svc : Ok
  Svc --> CLI : validated structured result (redacted logs)
  CLI --> U2 : human-readable result
else not configured or unreachable
  Svc --> CLI : deterministic fallback + one warning line
  CLI --> U2 : baseline result, exit 0
end
@enduml
```

### 7.3 Interactive agentic console (Phase 5, D-18)

The console is an explicit launch path (`pscaf agent console`), never an
implicit mode. It renders a terminal UI modeled on coding-agent consoles
(context header, conversation/command transcript, diff previews and an
input bar) specialized for pscaf. `ConsoleSession` reads a
`ProjectContext` snapshot (detected stack, metadata, doctor diagnostics,
pending updates, version state) and routes both slash commands and natural
language requests through the same `CapabilityRegistry` used by the CLI
and MCP. Mutating requests produce a typed `Plan` preview requiring host
approval; the console itself has no filesystem write port. When no
`AgentConnector` is configured or reachable, it remains a deterministic
local console offering slash commands and project inspection with one
warning line.

```plantuml
@startuml fig25-agent-console
!theme plain
skinparam shadowing false
autonumber

actor User
participant "pscafng agent console\n(feature = agent)" as CLI
participant "ConsoleSession / TUI" as TUI
participant "ProjectContext\n(read-only snapshot)" as CTX
participant "CapabilityRegistry\n+ PlanTokenStore" as REG
participant "AgentConnector\n(optional)" as CONN
participant "Applier" as AP

User -> CLI : explicit launch (pscaf agent console)
CLI -> TUI : start session with project root
TUI -> CTX : collect stack, metadata, doctor, version state
CTX --> TUI : context summary header

User -> TUI : slash command (/doctor) or natural request
TUI -> REG : invoke read-only capability or request a plan
alt mutating request
  REG --> TUI : Plan preview + single-use plan_token
  TUI -> User : show diff, request confirmation
  User -> TUI : confirm
  TUI -> REG : apply with plan_token
  REG -> AP : apply(plan)
  AP --> REG : ApplyReport
  REG --> TUI : result
else read-only request
  REG --> TUI : structured result
end

opt model-assisted explanation or suggestion
  TUI -> CONN : structured request with project context
  alt connector configured and reachable
    CONN --> TUI : validated suggestion
    TUI -> User : explanation or proposed plan (no direct writes)
  else unavailable
    CONN --> TUI : fallback signal
    TUI -> User : deterministic output + one warning line
  end
end
@enduml
```

---

## 8. CLI surface, manuals and error model

### 8.1 Command surface and capability mapping

The existing Python CLI surface is preserved (D-09):
`init <stack> [name]`, `doctor [--fix]`, `stacks`, `help [topic]`,
`--version`. New commands are additive and follow the same capability
registry.

| Command / task | Capability | Mutating | Introduced by phase |
|----------------|------------|----------|---------------------|
| `init <stack> [name]` | `init` | Plan/apply | Phase 1 |
| `stacks` | `stacks.list` | No | Phase 1 |
| `help [topic]` | `help.show` | No | Phase 1 |
| `--version` | `version.show` | No | Phase 1 |
| `doctor [--fix]` | `doctor.diagnose` / `doctor.fix` | Fix only | Phase 2 |
| `update`, `undo` | `update.plan` / `apply`, `undo` | Plan/apply | Phase 2 |
| `version`, `version-check`, `bump`, `tag`, `release-*` | `version.*`, `release.*` | Bump/tag/release only | Phase 2/4 |
| `deb-*`, `install*`, `uninstall*` | `package.deb`, `install.*` | Yes | Phase 2/4 |
| `plugin list/info/check/add/update/remove/scaffold` | `plugin.*` | Add/remove/update/scaffold | Phase 3 |
| `mcp serve`, `agent ...`, `agent console` | `agent.*` (feature-gated) | Plans only after policy | Phase 5 |

Global options: `--dry-run` (all mutating commands), `--json` (structured
reports for machine consumption), `--force` (conflict override where
allowed), `--yes` (non-interactive confirmation), `--no-color`,
`--verbose`. Plain-text output carries meaning without color.

### 8.2 Executable name and manuals

- Cargo package name remains `pscaf`; `Cargo.toml` defines
  `[[bin]] name = "pscafng"` during development (D-17).
- A single build constant `PSCAF_BIN_NAME` (currently `pscafng`) feeds
  `clap` usage/help text, manual headers, generated completions and install
  artefacts. At Phase 6 the constant and `[[bin]]` name change back to
  `pscaf`; parity fixtures normalize the development binary name to the
  Python reference command name and record this in
  `fixtures/parity-exceptions.md`.
- Manuals are embedded Markdown/plain text generated or hand-maintained in
  `pscaf-cli` and plugin manuals in plugin directories. Every manual line
  must be ≤80 columns; a test checks embedded and generated manuals as well
  as `--help` snapshots.
- Shell completions are generated by `clap` for bash/zsh/fish; man pages
  are generated from the embedded manuals or plugin manual files at packaging
  time.

### 8.3 Error model and exit codes

All fallible host operations return `Result<T, PscafError>` internally; the
CLI boundary converts errors to human messages or JSON objects
`{ "ok": false, "error": { "code", "message", "details" } }`. Rust panics
are reserved for programming bugs; user input errors are never panics.

| Error class | Examples | Typical exit code |
|-------------|----------|-------------------|
| `Usage` | unparseable CLI args, unknown stack/command | 2 (clap default; frozen in Phase 0 contract) |
| `Metadata` / `Manifest` | invalid `[_.pscaf]`, malformed manifest, schema violation | 1 |
| `PluginCompatibility` / `Dependency` | host range mismatch, missing plugin, cycle | 1 |
| `PathPolicy` / `Ownership` | path escape, symlink, ownership violation | 1 |
| `Conflict` | user-modified managed file without `--force` | 1 |
| `Doctor` | doctor completed with error diagnostics | 1 |
| `ReleaseCheck` | version mismatch, dirty tree, missing tool | 1 |
| `Agent` | missing/invalid key, policy denial, endpoint failure | 1 (connector unreachable falls back to 0 when deterministic result exists) |
| `Io` | filesystem failure, permission denied | 1 |
| `HookProtocol` | timeout, crash, malformed JSON-RPC | 1 (or warning if declarative fallback remains usable) |
| `Internal` | invariant violation | 1 (with diagnostic; no secret leakage) |

Exact numeric codes and JSON envelopes for preserved commands are frozen by
the Phase 0 CLI/metadata contract against the Python reference tests and
golden fixtures. `doctor` exits 0 when there are no error diagnostics and 1
when errors remain (warnings alone do not fail).

---

## 9. Deployment and packaging

### 9.1 Runtime deployment and discovery paths (deployment diagram)

`pscafng` is a stand-alone binary with first-party plugins compiled in.
External plugins are optional and discovered from explicit directories in
this order: `$PSCAF_PLUGIN_PATH`, `~/.config/pscaf/plugins`, then
project-local `.pscaf/plugins/` (trust prompt required). The Python
reference remains at `~/.local/bin/pscaf` until the Phase 6 cutover; the
development binary is installed under a different name (`pscafng`) and
never overwrites it.

```plantuml
@startuml fig22-deployment
!theme plain
skinparam shadowing false

node "Developer workstation / CI runner (Linux)" as Host {
  node "~/.local/bin" as BinDir {
    artifact "pscafng\n(development binary)" as BinDev
    artifact "pscaf\n(Phase 6 cutover)" as BinFinal
    artifact "pscaf-legacy\n(one release after cutover)" as BinLegacy
  }
  node "XDG user directories" as Xdg {
    artifact "~/.config/pscaf/plugins/" as UserPlugins
    folder "~/.local/share/applications/\n~/.local/share/bash-completion/\n~/.config/systemd/user/" as XdgArtifacts
  }
  node "Project directory (generated and maintained)" as Proj {
    artifact "mise.toml\n[_.pscaf] + tasks" as Mise
    artifact ".pscaf/manifest.jsonc" as Manifest
    artifact ".pscaf/plugins.lock.jsonc" as Lockfile
    folder ".pscaf/journal/" as Journal
    folder ".pscaf/plugins/\n(project-local; trust prompt)" as ProjPlugins
    folder "generated files:\n.github/workflows, debian/, scripts/,\nAGENTS.md, Makefile" as GenFiles
  }
  artifact "Bundled first-party plugins\n(compiled into binary)" as Bundled
  artifact "External plugin binaries\n(local discovery)" as ExtPlugins
}

node "Optional MCP client / agent" as Agent
cloud "Optional model endpoint\n(OpenAI/Anthropic-compatible)" as Model
artifact "Plugin directories:\n$PSCAF_PLUGIN_PATH,\n~/.config/pscaf/plugins" as PluginDirs

BinDev ..> Proj : reads/writes via Plan/apply
BinDev ..> Bundled : includes (declarative + hooks)
BinDev ..> ExtPlugins : discovers + verifies digest
ExtPlugins ..> PluginDirs : discovered from
ProjPlugins ..> ExtPlugins : trusted local plugins
BinDev ..> XdgArtifacts : install* tasks
UserPlugins ..> PluginDirs
Agent --> BinDev : MCP stdio / localhost HTTP\n(feature = agent)
BinDev ..> Model : optional HTTPS connector\n(feature = agent)
BinFinal ..> BinDev : same binary renamed at cutover
BinLegacy ..> BinFinal : fallback for one release

note bottom of Proj
  .pscaf/ is the only host-owned state directory:
  manifest, plugin lockfile, journal and transient tmp.
end note
note bottom of Agent
  Baseline binary builds and runs with
  --no-default-features; no MCP, no HTTP.
end note
@enduml
```

### 9.2 Debian package and install layout (packaging diagram)

Debian packaging, desktop integration and user install tasks are generated
by host generators + plugin `ArtifactDecl` facts (D-08: opt-in per stack or
flag). At Phase 4 the self-hosted `pscaf` repository uses these generators
for its own `.deb`; the final released package and executable are named
`pscaf`. Development builds keep the executable name `pscafng` so they do
not replace the reference `pscaf`.

```plantuml
@startuml fig23-packaging-layout
!theme plain
skinparam shadowing false

package "pscaf Debian binary package (.deb)" as Deb {
  folder "/usr/bin" as UsrBin {
    artifact "pscaf" as PkgBin
  }
  folder "/usr/share/man/man1" as ManDir {
    artifact "pscaf.1.gz\n(+ plugin manuals)" as ManPage
  }
  folder "/usr/share/bash-completion/completions" as BashDir {
    artifact "pscaf" as BashComp
  }
  folder "/usr/share/zsh/vendor-completions" as ZshDir {
    artifact "_pscaf" as ZshComp
  }
  folder "/usr/share/fish/vendor_completions.d" as FishDir {
    artifact "pscaf.fish" as FishComp
  }
  folder "/usr/share/applications" as AppDir {
    artifact "pscaf.desktop" as DesktopFile
  }
  folder "/usr/share/icons/hicolor/scalable/apps" as IconDir {
    artifact "pscaf.svg" as Icon
  }
  folder "/usr/share/doc/pscaf" as DocDir {
    artifact "copyright, changelog" as Docs
  }
}

package "Debian source metadata (generated)" as SrcMeta {
  artifact "debian/control" as Control
  artifact "debian/rules" as Rules
  artifact "debian/changelog" as Changelog
  artifact "debian/copyright" as Copyright
  artifact "debian/manpages" as ManPagesList
  artifact "debian/source/format" as SourceFormat
  artifact "debian/lintian-overrides" as LintianOverrides
}

package "User-level install (XDG, idempotent)" as UserInstall {
  artifact "~/.local/bin/pscafng (dev) / pscaf (final)" as UserBin
  artifact "~/.local/share/applications/pscaf.desktop" as UserDesktop
  artifact "~/.local/share/bash-completion/completions/..." as UserComp
  artifact "~/.config/systemd/user/...\nor ~/.config/autostart/..." as UserAutostart
}

Control --> Deb : dpkg-deb build
SrcMeta --> Deb : dpkg-buildpackage / deb-pkg
Deb --> UserInstall : deb-install / deb-reinstall\n(or install* tasks)
Icon --> DesktopFile : referenced
DesktopFile --> UserDesktop : install-desktop copy
BashComp --> UserComp : install-completions copy
PkgBin --> UserBin : install task (dev name: pscafng)
@enduml
```

Packaging rules:

- Generated Debian skeleton is deterministic and includes `control`,
  `rules`, `changelog`, `copyright`, `manpages`, `source/format` and
  `lintian-overrides`; multi-binary projects derive package/binary sections
  from plugin `ArtifactDecl` entries.
- Man pages are generated from embedded manuals (≤80 columns) or plugin
  manual files; shell completions come from `clap`; the desktop entry and
  SVG icon are installed only when the stack declares a desktop artifact.
- `deb-*` tasks run package build, clean, rebuild, install, reinstall,
  uninstall and verification; `verify-deb` runs `lintian` where available
  and smoke-tests the binary, man page and completions. Install/uninstall
  tasks are idempotent and operate on XDG paths at user level; autostart
  units are generated only when a long-running component is declared.
- During development, package/install tasks use the `PSCAF_BIN_NAME`
  (`pscafng`) executable name so the reference `pscaf` deployment is never
  overwritten; Phase 6 flips the name to `pscaf` and validates the final
  package.

### 9.3 Repository workflow and release engineering (Phase 0 baseline)

The repository workflow follows the `oc-context-studio` pattern, adapted to
the `pscafng` development executable name (D-17). The modules are current
repository files; the crate/plugin internals they will package arrive in
Phases 1–4.

| Module | Path | Role |
|---|---|---|
| Task source | `mise.toml` | tool pin (`rust`), `.env`, lifecycle tasks, `[_.pscaf]` metadata |
| Façade | `Makefile` | `make <target>` delegating to cargo, scripts and packaging |
| Release lifecycle | `scripts/release.sh` | version sync/check, bump, tags, release, dispatch, verify |
| Diagram gate | `scripts/check-diagrams` | PlantUML `-checkonly` on every `plantuml` block here |
| Contract | `docs/CONTRACT.md` | frozen CLI surface, metadata schema, exit codes and normalization rules |
| Golden fixtures | `fixtures/cases.json`, `fixtures/seeds/`, `fixtures/golden/` | reference-generated trees, stdout/stderr, commands and modes |
| Parity harness | `scripts/parity` | isolated sandbox runner comparing Python reference and Rust CLI against fixtures |
| Debian metadata | `debian/` | `control`, `rules`, `changelog`, `copyright`, `pscaf.manpages`, `pscafng.1`, `source/format`, `lintian-overrides` |
| CI | `.github/workflows/ci.yml` | fmt/clippy/test gate and `.deb` artifact |
| Release | `.github/workflows/release.yml` | tag/dispatch build, packages, checksums, GitHub release |
| Operator guide | `docs/PACKAGING.md` | tasks, package layout, versioning and release procedure |

**Key interfaces.**

- **Version contract.** `Cargo.toml` package version, the `pscaf` entry in
  `Cargo.lock`, the top `debian/changelog` entry and release tag `vX.Y.Z`
  must agree. `scripts/release.sh check` verifies locally; CI and the
  Release workflow verify the tag.
- **Lifecycle script.** `scripts/release.sh <command>` exposes `show`,
  `check`, `next`, `bump`, `tag`, `tags`, `tag-name`, `untag`, `retag`,
  `push`, `release`, `dispatch`, `watch`, `status`, `verify` and `ci`, with
  `--dry-run`, `-m/--message`, `--yes`, `--force`, `--no-push`;
  `RELEASE_REMOTE` (default `origin`) and `RELEASE_BRANCH` (default
  `master`) override the git defaults. Mutating subcommands confirm and
  support dry-run; pushing a tag or dispatching a workflow requires
  explicit owner approval.
- **Task façade.** Each capability has a `mise run <task>` and a matching
  `make <target>` where useful: `build`/`build-release`, `test`, `lint`,
  `fmt`/`fmt-check`, `diagrams-check`, `package`/`deb-pkg`,
  `verify-deb`/`--`, `install-deb`/`deb-install`, `rebuild-deb`/
  `deb-rebuild`, `reinstall-deb`/`deb-reinstall`, `uninstall-deb`/
  `deb-uninstall`, `clean-deb`/`deb-clean`, `install-local`/`install`,
  `uninstall-local`/`uninstall`, `version`, `version-check`,
  `release-check`, `release`, `release-push`, `release-verify`, `ci-run`,
  `ci-watch`.
- **Packaged paths (development name).** `/usr/bin/pscafng`,
  `/usr/share/man/man1/pscafng.1.gz` and
  `/usr/share/bash-completion/completions/pscafng`, whose content is
  `source <(COMPLETE=bash /usr/bin/pscafng)` (dynamic completion wired by
  clap in Phase 1/2). Phase 6 renames all three to `pscaf`.
- **Release assets.** `verify` expects the GitHub release to carry the
  binary `.deb`, `.dsc` and native `.tar.xz`, `amd64`/`source`
  provenance files, the portable `linux-x86_64` tarball, the
  `-source.tar.gz` archive and `SHA256SUMS.txt`.
- **Phase 0 contract and fixtures.** `docs/CONTRACT.md` freezes the
  public CLI, manual topics, doctor output/exit codes and `[_.pscaf]`
  metadata. `fixtures/cases.json` catalogs 16 reference seeds and 128
  cases (Phase 1 CLI/init/help/errors, Phase 2 doctor); each golden case
  stores `result.json` plus normalized tree contents. `scripts/parity`
  runs either implementation in isolated sandboxes with stubbed tools,
  compares exit/stdout/stderr/commands/dirs/modes/content, writes
  `dist/parity-report.json`, and supports `--reference-only`,
  `--phase`, `--case`, `--update-golden` and `--generate-seeds`.
  Permitted normalization lives only in `fixtures/parity-exceptions.md`;
  mise exposes `parity`, `parity-rust`, `parity-update` and
  `fixtures-seeds`.

```plantuml
@startuml fig24-release-engineering
!theme plain
skinparam shadowing false

actor "Maintainer" as Dev

package "Repository working tree" as Repo {
  component "mise.toml\ntasks + tool pin" as Mise
  component "Makefile\nfaçade targets" as Make
  component "scripts/release.sh\nversion / tag / release lifecycle" as ReleaseScript
  component "scripts/check-diagrams\nPlantUML -checkonly" as Diagrams
  component "Cargo.toml + Cargo.lock\nversion 2.0.0" as CargoFiles
  component "debian/changelog\nversion 2.0.0" as DebChangelog
  component "debian/\ncontrol, rules, manpage,\ncompletion bootstrap" as DebianMeta
  component "docs/DESIGN.md\nembedded PlantUML" as DesignDoc
}

component "cargo\nfmt / clippy / test / build" as Cargo
component "dpkg-buildpackage\nbinary .deb + native source" as Dpkg

cloud "GitHub remote" as Remote {
  component "Actions: ci.yml\nquality gate + .deb artifact" as CI
  component "Actions: release.yml\ntag check, builds, assets" as ReleaseWF
  component "GitHub Release vX.Y.Z\nbinary .deb, .dsc, .tar.xz,\ntarball, source, SHA256SUMS" as Assets
}

Dev --> Make : make release-check / deb-pkg / install
Dev --> Mise : mise run lint / test / verify-deb
Make --> ReleaseScript : version / tag / release / push
Make --> Mise : delegates lifecycle targets
Make --> Dpkg : deb-pkg
Mise --> Cargo : build, test, lint, fmt
Mise --> ReleaseScript : version-check, release-check, release
Mise --> Diagrams : diagrams-check
Mise --> Dpkg : package / rebuild-deb
DebianMeta --> Dpkg : packaging input
Diagrams --> DesignDoc : validates blocks
ReleaseScript --> CargoFiles : bump / check version
ReleaseScript --> DebChangelog : bump / check entry
ReleaseScript --> Remote : git push branch + tag vX.Y.Z\n(triggers release.yml)
ReleaseScript --> CI : dispatch ci.yml (gh)
ReleaseScript --> ReleaseWF : dispatch existing tag (gh)
ReleaseScript --> Assets : verify release assets (gh)
CI --> Dpkg : fmt / clippy / test + .deb
ReleaseWF --> Dpkg : release build + source package
Remote ..> ReleaseWF : tag v* push trigger

note right of ReleaseScript
  Only mutating entry point for version/tag/push:
  --dry-run, -m MSG, --yes, --force, --no-push.
  Pushing a v* tag or dispatching a workflow
  publishes a GitHub release; requires owner approval.
end note
note bottom of DebChangelog
  Version contract: Cargo.toml = Cargo.lock (pscaf) =
  debian/changelog = tag vX.Y.Z (checked by release.sh,
  CI and the Release workflow).
end note
@enduml
```
---

## 10. Cross-cutting concerns

### 10.1 Security and safety controls

| Threat / failure | Control | Components |
|------------------|---------|------------|
| Path traversal, absolute paths, symlink escape | `RelPath` normalization; `PathPolicy` lstat checks each component; refuse non-regular targets and paths outside project/allowed roots | `PlanValidator`, `Applier`, `pscaf-manifest` |
| Malicious external plugin | Declarative default; trust prompt for project-local plugins; digest lockfile verification; hooks receive clean env, bounded timeout/output, cwd = project root; hooks only return plan fragments | `PluginDiscoverer`, `TrustPolicy`, `HookLauncher`, `Applier` |
| Accidental overwrite / data loss | Ownership kinds; conflict refusal unless `--force`/interactive; seeded never overwritten; backup + atomic write + journal/undo; preflight before writes | `OwnershipManifest`, `PlanValidator`, `Applier`, `Journal` |
| Secret leakage | Keys from env/keyring only; `Redactor` on logs/diagnostics; hook env excludes secrets; generated files never contain keys; baseline tests need no keys | `SecretSource`, `Redactor`, `HookLauncher` |
| Agent tool abuse | Read-only vs mutating classification; mutating requires single-use `PlanToken` bound to plan hash + explicit confirmation; no shell execution from agent input; HTTP transport localhost + bearer token; feature-gated | `ToolGate`, `PlanTokenStore`, `PolicyEngine`, `McpServer` |
| Hook DoS / protocol abuse | Message-size and output caps; wall-clock timeout; kill on violation; malformed JSON-RPC is a protocol diagnostic; declarative capabilities remain available | `HookLauncher`, `HookClient`, `StdioJsonRpcTransport` |
| Supply-chain drift | Lockfile digests; pinned JSONC schemas/API versions; pinned GitHub Actions; `lintian` + `verify-deb`; conformance matrix | `PluginLockfile`, `WorkflowFragmentMerger`, `PackagingGenerator` |

### 10.2 Determinism and offline operation

- All output-affecting collections use `BTreeMap`/sorted vectors; plan
  operations are emitted in a fixed order; templates receive an injected
  `Clock` and explicit context, never ambient locale/time/randomness.
- Generated files use LF newlines and UTF-8; path ordering is byte-stable;
  golden fixtures compare path/mode/sha256 trees and normalized contents.
- Baseline features perform no network calls. `pscaf-cli` builds and tests
  with `--no-default-features`; the `agent` feature is additive and never
  sits on the `init`/`update`/`doctor`/`release`/`package` path.
- Phase 0 parity harness normalizes only documented exceptions (timestamps,
  absolute temp paths, git hashes, development binary name) listed in
  `fixtures/parity-exceptions.md`; everything else is byte-exact.

### 10.3 Transactions, concurrency and recovery

`Applier` takes a project-level advisory lock (`.pscaf/.apply.lock`) for
the duration of preflight + commit so concurrent invocations serialize or
fail cleanly. New contents are staged under `.pscaf/tmp/` (or a temp file
in the target directory), fsynced, then renamed into place. Before each
overwrite/delete the pre-image is saved through `BackupStore`. A journal
entry records `Prepared → Committing → Applied`; on `Applied` the journal
and backup support `undo`. On failure during commit, already-applied
operations are restored from pre-images and the report is `RolledBack`.
If a process crashes mid-commit, the next `doctor` detects the unfinished
journal entry and reports recovery instructions (or restores on
`--fix`) without silently discarding data.

### 10.4 Compatibility and portability

- The 14 existing stacks, generated metadata format, CLI surface and manuals
  are preserved (D-09); legacy `[_.prj]` metadata is read and migrated only
  by `doctor --fix` (D-10).
- The Python reference stays frozen at `~/dotfiles/tools/pscaf` until the
  Phase 6 cutover; the parity harness runs both implementations in isolated
  temporary directories.
- The host core is portable Rust; Debian packaging, desktop entries,
  systemd user units and XDG layout target Linux (primary platform). File
  modes and symlink checks are applied where the OS supports them.
- The development executable is `pscafng` (D-17); the final release/cutover
  uses `pscaf`. Package/crate names never change.

### 10.5 Diagnostics and observability

- Human output is plain text with no color-only meaning; `--json` returns
  machine-readable structures and stable diagnostic codes; exit codes follow
  §8.3.
- Every plugin diagnostic names the plugin id/version, host version and
  expected compatibility range where applicable.
- Verbose logging goes to stderr; generated files never embed volatile
  timestamps beyond metadata `created` and changelog entries explicitly
  requested by the user.

---

## 11. Traceability, phasing and verification

### 11.1 Decisions to design elements

| Decision | Design realisation | Main figures / sections |
|----------|--------------------|-------------------------|
| D-01 | Single Cargo workspace, one host binary; crate dependency DAG | §3.1, FIG-02 |
| D-02 | Declarative plugins default; stdio JSON-RPC hooks behind `HookTransport`; WASM later | §5.2–5.5, FIG-08–FIG-11 |
| D-03 | Ownership manifest in `.pscaf/manifest.jsonc` | §4.1, §4.4, FIG-04 |
| D-04 | Conflict classification; refuse unless `--force`/interactive; seeded untouched | §6.4, FIG-15 |
| D-05 | Rust version `2.0.0`; accepts/migrates Python 0.1.0 projects | §1.1, §6.5, FIG-16 |
| D-06 | Bundled + local discovery + lockfile; Git/registry deferred | §5.2, §9.1, FIG-08, FIG-22 |
| D-07 | Rust SDK crate; Cargo plugin binaries; `plugin scaffold` | §3.1, §5.1–5.4, FIG-07, FIG-08 |
| D-08 | Core lifecycle always; Debian/desktop/completions/autostart opt-in | §6.7, §9.2, FIG-18, FIG-23 |
| D-09 | Preserve 14 stacks, CLI commands/flags/manuals/metadata | §8.1, §10.4 |
| D-10 | Read `[_.prj]` + `[_.pscaf]`; `doctor --fix` migrates and adds manifest | §6.1, §6.5, FIG-12, FIG-16 |
| D-11 | Optional feature-gated MCP + OpenAI/Anthropic-compatible connectors | §7, FIG-20, FIG-21 |
| D-12 | First-party plugins as workspace crates initially | §3.1, FIG-02 |
| D-13 | Standalone repo canonical; reference dotfiles frozen until Phase 6 | §1, §10.4 |
| D-14 | `clap` derive; embedded ≤80-column manuals; clap completions | §8.2, §3.1 |
| D-15 | `pscaf-legacy` retained one release after cutover | §9.1, FIG-22 |
| D-16 | Package name `pscaf`; `pscaf2` is only the repository label | §3.1, §8.2 |
| D-17 | Development executable `pscafng`; renamed `pscaf` at Phase 6 | §1, §8.2, §9.1, §9.2 |
| D-18 | Explicit feature-gated agentic console; host-approved plans; deterministic fallback | §7.3, FIG-25, §8.1 |

### 11.2 Phase mapping

| Phase | Design elements delivered |
|-------|---------------------------|
| 0 — Decisions, fixtures, safety net | This DESIGN baseline; normalized repository workflow scaffolding (§9.3); CLI/metadata contract freeze; golden fixtures + parity harness; PLAN §9 gates. |
| 1 — Rust host skeleton and init parity | `pscaf-plugin-sdk`, `pscaf-manifest`, `pscaf-core` (Project, Plan/apply/journal, capability registry), `pscaf-templates` renderer, `pscaf-cli` init/stacks/help/version; first-party plugin manifests + templates for all 14 stacks. |
| 2 — Doctor, update, lifecycle core | `pscaf-doctor` checks/fixes/migrations; ownership manifest + `update`/`undo` conflict policy; version/release adapters, workflow/packaging/install generators, contracts and `AGENTS.md`. |
| 3 — Plugin ecosystem | Manifest v1 validation hardening, dependency resolution, external discovery + trust, hook RPC/SDK/testkit, lockfile, `plugin` commands and standalone plugin scaffold. |
| 4 — Self-hosting and release engineering | pscaf repository itself generated/maintained by pscafng; release/version/tag/verify, Debian package, install/uninstall smoke, CI wiring. |
| 5 — Optional agent layer | `pscaf-agent` MCP server (rmcp), tool policy/plan tokens, connectors/presets, offline fallback, feature-gated tests, interactive `agent console` TUI (FIG-25). |
| 6 — Cutover and cleanup | Dual-run parity, switch `~/.local/bin/pscaf`, rename executable from `pscafng` back to `pscaf`, keep `pscaf-legacy` one release, retire Python path. |

### 11.3 Verification mapping (PLAN §9)

| Verification layer | Design elements exercised |
|--------------------|---------------------------|
| Unit | `pscaf-manifest` validation, `PathPolicy`, `PlanValidator`, `Applier`, version adapters, template renderer, policy engine. |
| Golden / parity | CLI contract + fixtures vs Python reference; normalized binary name and documented exceptions. |
| Integration | init → doctor clean → update no-op → release dry-run; legacy migration; conflict + undo scenarios. |
| Contract / conformance | Manifest schema negatives (unknown fields, bad semver, path escape, duplicate ids), handshake success/mismatch/timeout/crash, capability golden schemas, `pscaf-plugin-testkit`. |
| Compatibility matrix | Host versions × plugin versions; declarative capabilities stay available when hooks incompatible. |
| Migration | Legacy `[_.prj]` (TOML + regex fallback) and prior template/plugin versions; idempotent reruns. |
| Packaging | `dpkg-deb` content inspection, `lintian`, man page width, completions, desktop entry, install/uninstall idempotence. |
| Safety | Path traversal/symlink fixtures, atomic rollback, conflict refusal, journal/undo, hook sandbox limits, redaction. |
| Agent | MCP tool schemas, plan-token policy, mock OpenAI/Anthropic endpoints, `--no-default-features` offline build. |
| Docs | Manual lines ≤80 columns; `scripts/check-diagrams` validates every PlantUML block in this document. |
| Release lifecycle | `scripts/release.sh` check/bump dry-run; tag/version agreement in CI and Release; GitHub release asset verification (`verify`). |

### 11.4 Phase 0 contract and deferred contracts

The Phase 0 contract is frozen in `docs/CONTRACT.md` with golden fixtures
and normalization rules in `fixtures/parity-exceptions.md`: CLI forms and
parser behavior, manual topics and stack-help shortcut, all 14 stack option
names/defaults/metadata keys, init finish order and messages, packaging
output, doctor detection/report/fix format and exit codes, `[_.pscaf]`
metadata (with legacy `[_.prj]` acceptance), and the parity harness
comparison rules. Changing any frozen item requires a contract update,
version bump where applicable and regenerated fixtures.

Contracts with no Python reference counterpart remain specified in this
document and are frozen when implemented with conformance fixtures:
ownership manifest and plugin manifest/lockfile JSONC (Appendix A, §5) in
Phase 3, and hook JSON-RPC plus agent/MCP tool schemas (§5.4, §7) in
Phases 3/5.

---

## 12. Document maintenance

- **When to update.** Any change to architecture, crate boundaries, public
  types, persistent formats, plugin protocol, CLI surface, lifecycle
  behaviour, security policy or phase scope must update this document in the
  same change as `PLAN.md`/`docs/DECISIONS.md` or code.
- **How to add a diagram.** Use the next unused `FIG-NN` identifier and a
  unique PlantUML name (`figNN-short-name`), embed the source in a
  `plantuml` fenced block, update the TOC/traceability where relevant, and run
  `./scripts/check-diagrams` before committing. Diagrams are the source of
  truth; do not commit only rendered binaries. Render with a pinned PlantUML
  jar/image (baseline 1.2024.3) and never send confidential design to the
  public PlantUML web service.
- **Prose style.** Wrap prose near 80 columns (tables and diagram sources
  are exempt); keep terminology aligned with `PLAN.md` and the decision
  ledger. Update the figure index below when adding/removing figures.

### 12.1 Figure index

| Figure | UML view | Subject |
|--------|----------|---------|
| FIG-01 | Use case diagram | Actors and host capabilities. |
| FIG-02 | Package diagram | Cargo workspace packages, plugins, dependency DAG. |
| FIG-03 | Component diagram | Runtime components and ports. |
| FIG-04 | Class diagram | Core project aggregate, ownership, Plan/apply/journal. |
| FIG-05 | Class diagram | Capability registry and policy layer. |
| FIG-06 | Object diagram | Example generated cargo project state. |
| FIG-07 | Class diagram | Plugin manifest, capabilities, lockfile model. |
| FIG-08 | Class diagram | Plugin host runtime and hook transport. |
| FIG-09 | State machine | Plugin activation and hook lifecycle. |
| FIG-10 | Sequence diagram | Plugin handshake (hello/ready). |
| FIG-11 | Sequence diagram | Capability invocation and host-owned mutation. |
| FIG-12 | Class diagram | Doctor checks, fixes and migration services. |
| FIG-13 | Activity diagram | Init workflow. |
| FIG-14 | Sequence diagram | Init interaction. |
| FIG-15 | Activity diagram | Update and conflict policy. |
| FIG-16 | Sequence diagram | Doctor --fix and legacy metadata migration. |
| FIG-17 | State machine | Project metadata and drift lifecycle. |
| FIG-18 | Class diagram | Version, release, packaging and workflow generators. |
| FIG-19 | Sequence diagram | Version bump and release verification. |
| FIG-20 | Class diagram | Optional agent layer components. |
| FIG-21 | Sequence diagram | MCP plan/apply policy and connector fallback. |
| FIG-22 | Deployment diagram | Runtime deployment and plugin discovery paths. |
| FIG-23 | Package/artifact diagram | Debian package and user install layout. |
| FIG-24 | Component/interaction diagram | Repository workflow, release script, CI/release workflows and Debian packaging. |
| FIG-25 | Sequence diagram | Interactive agentic console session, plan approval and connector fallback. |

---

## Appendix A — illustrative metadata and manifest data

Exact bytes/field names are frozen by the Phase 0 contract; these examples
show the intended shape and are kept consistent with FIG-04/FIG-06/FIG-07.

### A.1 Project metadata in `mise.toml`

```toml
# generated by pscaf (illustrative)
[_.pscaf]
stack = "cargo"
schema = 1
created = "2026-12-21"

[_.pscaf.options]
rust = "latest"
```

Legacy projects may contain `[_.prj]` (TOML or malformed-TOML fallback);
`doctor` reads it transparently and `doctor --fix` rewrites it to
`[_.pscaf]` while preserving unrelated `mise.toml` content.

### A.2 Ownership manifest `.pscaf/manifest.jsonc`

```jsonc
{
  "schemaVersion": 1,
  "template": {
    "id": "dev.pscaf.stack.cargo",
    "version": "1.2.0"
  },
  "files": [
    {
      "path": "mise.toml",
      "kind": "managed",
      "sha256": "a1b2c3...",
      "mode": "0644",
      "source": {
        "plugin": "dev.pscaf.stack.cargo",
        "version": "1.2.0",
        "template": "templates/mise.toml"
      }
    },
    {
      "path": "AGENTS.md",
      "kind": "managed",
      "sha256": "c3d4e5...",
      "mode": "0644",
      "source": {
        "plugin": "dev.pscaf.stack.cargo",
        "version": "1.2.0",
        "template": "templates/AGENTS.md"
      }
    }
  ]
}
```

### A.3 Plugin manifest excerpt `plugin.jsonc`

```jsonc
{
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
    "plugins": [],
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
  "migrations": []
}
```

### A.4 Plugin lockfile `.pscaf/plugins.lock.jsonc`

```jsonc
{
  "schemaVersion": 1,
  "entries": [
    {
      "id": "dev.pscaf.stack.cargo",
      "version": "1.2.0",
      "source": "bundled",
      "digest": "sha256:..."
    }
  ]
}
```

### A.5 Doctor report (illustrative JSON shape)

```json
{
  "ok": false,
  "diagnostics": [
    {
      "code": "metadata.legacy_prj",
      "severity": "warning",
      "category": "metadata",
      "message": "legacy [_.prj] metadata found; run doctor --fix to migrate to [_.pscaf]",
      "path": "mise.toml",
      "fixable": true,
      "remedy": { "kind": "migrate-legacy-metadata" }
    }
  ],
  "summary": { "errors": 0, "warnings": 1, "infos": 0 }
}
```
