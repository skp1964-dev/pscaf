# demo

Basic Rust project initialized with mise + cargo.

## Quick start

```bash
mise trust
mise install
mise run build
mise run run
mise run test
```

## Structure

- `mise.toml` — tool versions, env, tasks
- `Cargo.toml` — crate metadata and dependencies
- `Cargo.lock` — locked dependencies (commit this)
- `src/main.rs` — entry point
- `scripts/` — executable scripts (on PATH when in project)

## Commands

| Task | Command |
|------|---------|
| Build | `mise run build` |
| Run | `mise run run` |
| Test | `mise run test` |
| Release build | `mise run build-release` |
| Lint | `mise run lint` |
| Format | `mise run fmt` |
| Add dependency | `mise run add serde` |
