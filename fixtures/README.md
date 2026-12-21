# Golden parity fixtures

Frozen Phase 0 fixtures captured from the Python reference
(`~/dotfiles/tools/pscaf`, `pscaf 0.1.0`) on 2026-12-21. The contract
is in [../docs/CONTRACT.md](../docs/CONTRACT.md); permitted normalization
is listed in [parity-exceptions.md](parity-exceptions.md).

## Layout

| Path | Purpose |
|---|---|
| `cases.json` | Case catalog: seed commands and per-case argv, sandbox mutations and environment profile |
| `seeds/<id>/` | Reference-generated project trees copied into a sandbox before a case runs |
| `golden/<case-id>/result.json` | Exit code, normalized stdout/stderr, recorded stub commands, directory list, file modes and SHA-256 values |
| `golden/<case-id>/tree/` | Normalized contents of every file in the sandbox after the run |
| `parity-exceptions.md` | The only allowed normalization rules and known exceptions |

## Running the harness

```bash
# Verify the Python reference still reproduces every golden fixture
./scripts/parity --reference-only

# Verify Phase 1 (CLI/init/help/errors) against a Rust binary
./scripts/parity --phase 1 --rust-bin target/debug/pscafng

# Verify everything (reference + Rust)
./scripts/parity

# Inspect one case
./scripts/parity --case init/cargo/default --verbose
```

Useful flags: `--reference-home DIR` (default `~/dotfiles/tools`),
`--phase N`, `--case SUBSTRING`, `--verbose`, `--no-report`,
`--report PATH` (default `dist/parity-report.json`). The harness exits
0 only when every selected implementation matches every golden fixture.

## Regenerating fixtures (owner-approved contract change only)

```bash
./scripts/parity --generate-seeds
./scripts/parity --update-golden
./scripts/parity --reference-only
```

Never weaken a fixture or add normalization to make an implementation
pass. Any new exception belongs in `parity-exceptions.md` with a
rationale and contract update.

## Case format

Each entry in `cases.json#cases` supports:

- `id` (required, path-like unique name), `argv` (required), `phase`
  (default 1), `normalize` (`default`, `usage`, `version`,
  `manual`).
- `seed` (directory under `seeds/`, copied to `seed_dest`, default
  `demo`), `env` (`tools`, `no-mise`, `bare`; default `tools`).
- `pre` and `mutations`: lists of sandbox operations (`mkdir`,
  `write`, `append`, `delete`, `chmod`, `replace`,
  `strip_metadata`). `pre` runs before copying the seed, `mutations`
  after.

Every case runs with `TZ=UTC`, umask `022` and a stub `PATH`
directory containing recording scripts for `mise`, `direnv`, `git`,
`uv`, `pixi`, `npm`, `go`, `cmake` and `cargo` (profile-dependent).
Stubs append `<name> <args...>` to `$PSCAF_PARITY_LOG` and exit 0.
