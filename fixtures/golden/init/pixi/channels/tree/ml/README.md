# ml

Pixi + mise project with Python 3.11 on conda-forge, pytorch.

## Quick start

```bash
mise trust     # allow mise.toml to run (once)
mise install   # install pixi, ruff
pixi install   # create conda env and install deps
```

## Structure

- `mise.toml` — mise tools (pixi, ruff), env, PATH
- `pixi.toml` — conda packages, tasks, features
- `pixi.lock` — locked dependencies (commit this)
- `.env` — local environment variables (copy from .env.example)
- `.envrc` — direnv: loads the environment on cd
- `src/` — source code
- `tests/` — tests (pytest)
- `scripts/` — executable scripts (on PATH when in project)

## Commands

| Action | Command |
|--------|---------|
| Install deps | `pixi install` |
| Run tests | `pixi run test` or `mise run test` |
| Lint | `pixi run lint` or `mise run lint` |
| Format | `pixi run fmt` or `mise run fmt` |
| Type-check | `pixi run typecheck` or `mise run typecheck` |
| Add dep | `pixi add numpy` |
| Add dev dep | `pixi add --feature dev pytest` |
| Shell with env | `pixi shell` |

## Features

Optional feature sets (enable with `pixi install -f <name>`):

| Feature | Description |
|---------|-------------|
| `jupyter` | JupyterLab + notebooks |
| `ml` | numpy, pandas, scikit-learn |
