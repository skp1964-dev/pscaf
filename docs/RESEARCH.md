# Prior-art research notes

Collected during planning for pscaf 2.0 (2026-12-21). This is a working
reference of patterns adopted, adapted or rejected — see `PLAN.md` §3.

## Scaffolding and template evolution

- **Cookiecutter** — one-shot templates with `pre_prompt`,
  `pre_gen_project`, `post_gen_project` hooks.
  <https://cookiecutter.readthedocs.io/>
  Adopt simple template rendering; reject arbitrary template-code
  execution as the default. Hooks must go through the declared plugin
  protocol.
- **Copier** — `.copier-answers.yml`, `copier update` using three-way
  merge/template evolution.
  <https://copier.readthedocs.io/>
  Adopt answers/template revision identity and an update flow, but use a
  host-owned ownership manifest plus deterministic migrations instead of
  Git three-way merge (offline, safer for generated projects).
- **Yeoman** — generator lifecycle, conflict resolution, composable
  generators.
  <https://yeoman.io/authoring/>
  Adopt ordered phases, conflict prompts and composition via plan
  fragments.
- **Projen** — synthesize/update project files, eject.
  <https://projen.io/>
  Adopt managed vs seeded file ownership and drift detection; reject
  requiring users to write JS to configure projects.
- **cargo-generate** — Git-sourced templates with Liquid placeholders and
  hooks. <https://cargo-generate.github.io/cargo-generate/>
  Informs local/Git plugin distribution and trust rules.
- **Nx generators + migrations** — versioned migrations keyed to generator
  version. <https://nx.dev/extending-nx/recipes/create-generator>
- **Backstage Software Templates** — golden-path templates and parameter
  schemas. <https://backstage.io/docs/features/software-templates/>
  Adopt discoverable capability metadata; expose it to agents via MCP.
- Other update-oriented scaffolders reviewed: `rlsbl`, `zenit`,
  `structkit`.

## Release, versioning and packaging

- **release-plz** — release PRs, changelogs, version bumps.
  <https://release-plz.dev/>
- **cargo-dist** — build/distribute/installers/GitHub Releases.
  <https://axodotdev.github.io/cargo-dist/>
- **cargo-release** — release workflow automation.
- Reference implementation patterns in `oc-context-studio`:
  `scripts/release.sh` (version sync across Cargo.toml, Cargo.lock,
  Debian changelog, package/plugin manifests; tag/verify),
  `.github/workflows/{ci,release,publish-npm}.yml`,
  `debian/` packaging/manpages/desktop/icon/completions,
  `mise.toml` + `Makefile` task façade, and contract scripts.
  Adopt generic equivalents in the host, driven by plugin declarations;
  optional integration with release-plz/cargo-dist when declared, never
  required.

## Plugin architecture and contracts

- **Clap** derive, external subcommands and shell completions.
  <https://clap.rs/>
  Primary dispatch stays capability-based; external subcommands optional.
- **JSONC / JSON5 + JSON Schema 2020-12** for authoring ergonomics with
  strict normalized parsing in Rust (`serde`, `json5`/`jsonc-parser`,
  explicit schema validation).
- Manifest contract v1 (proposed): schema/API/host versions, capability
  versions and requirements, plugin dependency ranges, tool requirements,
  stack/option schemas, templates, detection rules, hooks, migrations.
- Two-way handshake over versioned JSON-RPC stdio; sandbox limits; WASM
  support can come later behind the same transport-agnostic protocol.

## Agent integration (optional)

- **Model Context Protocol** specification and official Rust SDK
  (`rmcp`): <https://modelcontextprotocol.io/>,
  <https://github.com/modelcontextprotocol/rust-sdk>,
  <https://docs.rs/rmcp/latest/rmcp>
  Use for optional stdio/streamable-HTTP MCP server; wrap the same
  capability registry as the CLI.
- **OpenAI API** (Responses / Chat Completions):
  <https://platform.openai.com/docs/api-reference>
- **Anthropic Messages API**:
  <https://docs.anthropic.com/en/api/messages>
- **OpenCode MCP/agents**: <https://opencode.ai/docs/mcp-servers/>
- **GitHub Copilot**: <https://docs.github.com/en/copilot>
  Adapters are thin presets over generic OpenAI/Anthropic-compatible HTTP
  clients; baseline pscaf stays offline and agent-free.