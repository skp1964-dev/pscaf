# demo

Go 1.23 project initialized with mise.

## Quick start

```bash
mise trust
mise install
mise run tidy
mise run build
mise run test
```

## Structure

- `mise.toml` — tool versions, env, tasks
- `go.mod` — module definition
- `main.go` — entry point
- `Makefile` — convenience targets
- `.golangci.yml` — linter config
