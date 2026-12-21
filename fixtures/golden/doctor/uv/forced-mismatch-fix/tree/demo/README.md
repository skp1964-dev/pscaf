# demo

Python 3.12 project initialized with mise + uv.

## Quick start

```bash
mise trust     # allow mise.toml to run (once)
mise install   # install python, uv, ruff
mise run install  # install dependencies from pyproject.toml
```

## Structure

- `mise.toml` — tool versions, environment, tasks
- `pyproject.toml` — project metadata, dependencies (uv)
- `.env` — local environment variables (copy from .env.example)
- `.envrc` — direnv: loads the environment on cd
- `src/` — source code (add your package here)
- `tests/` — tests (pytest)
- `scripts/` — executable scripts (on PATH when in project)

## Commands

| Task | Command |
|------|---------|
| Install deps | `mise run install` |
| Run tests | `mise run test` |
| Lint | `mise run lint` |
| Format | `mise run fmt` |
| Shell with env | `mise shell` |
| Run arbitrary cmd | `mise exec -- <cmd>` |

## Adding dependencies

```bash
mise run add pandas        # runtime dep (uv add)
mise run add-dev pytest    # dev dep (uv add --dev)
```
