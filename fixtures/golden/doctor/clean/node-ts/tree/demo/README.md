# demo

Node 22 project initialized with mise + TypeScript.

## Quick start

```bash
mise trust     # allow mise.toml to run (once)
mise install   # install node
mise run install  # install dependencies from package.json
```

## Structure

- `mise.toml` — tool versions, environment, tasks
- `package.json` — project metadata, dependencies, scripts
- `.env` — local environment variables (copy from .env.example)
- `.envrc` — direnv: loads the environment on cd
- `.gitignore` — Node + editor + OS ignores
- `README.md` — quick start and task table
- `src/` — source code
- `tests/` — tests (node:test)
- `scripts/` — executable scripts (on PATH when in project)

## Commands

| Task | Command |
|------|---------|
| Install deps | `mise run install` |
| Dev | `mise run dev` |
| Test | `mise run test` |
| Lint | `mise run lint` |
| Format | `mise run fmt` |
| Build | `mise run build` |

## Adding dependencies

```bash
npm install <pkg>          # runtime dependency
npm install -D <pkg>       # development dependency
```
