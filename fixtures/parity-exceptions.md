# Parity exceptions and normalization rules

These are the **only** differences allowed when comparing the Python
reference and Rust outputs. Everything else is byte-exact (stdout,
stderr, exit code, commands, directory list, file modes and contents).
The rules are implemented in `normalize_text()` in `scripts/parity`.

| ID | Scope | Rule | Rationale |
|---|---|---|---|
| EX-01 | All outputs and file contents | Replace the absolute sandbox path (and its realpath) with `<SANDBOX>` | Fixtures run in fresh temporary directories; paths must not be committed or nondeterministic |
| EX-02 | All outputs and file contents | Replace ISO dates `YYYY-MM-DD` with `<DATE>` | Current-date stamps in metadata, docs and project files change daily |
| EX-03 | Generated Debian changelog | Replace `Www, DD Mon YYYY HH:MM:SS ±ZZZZ` with `<TIMESTAMP>` | UTC timestamp at generation time |
| EX-04 | All outputs | Replace the development executable name `pscafng` with `pscaf` | D-17 keeps the dev binary name distinct until Phase 6; fixtures must compare command identity uniformly |
| EX-05 | `--version` output (`normalize=version`) | Normalize a standalone line `pscaf <semver>` to `pscaf <VERSION>` | Python reference is `0.1.0`; Rust starts at `2.0.0` (D-05) |
| EX-06 | Manual pages (`normalize=manual`) | On lines starting with `PSCAF` that contain `<DATE>`, normalize the first semver to `<VERSION>` | Manual headers embed version and date; bodies, wording, spacing and width are exact |
| EX-07 | Parser usage errors | Normalize non-empty stderr under `normalize=usage` to `<usage-error>\n` | Reference uses `argparse`, Rust uses `clap`; exit code 2 and stderr channel are frozen, prose is not |
| EX-08 | Malformed TOML/JSON diagnostics | After `is not valid TOML: ` or `is not valid JSON: `, replace the parser's error detail with `<parser-detail>` | Python `tomllib`/`json` and Rust `toml`/`serde_json` produce different detail strings; the prefix, code and exit status are frozen |
| EX-09 | Generated file modes | None: harness fixes umask `022` before running either implementation | Prevents developer umask from changing expected `0644`/`0755` modes |

## Parser behavior covered by EX-07

The exact `argparse`/clap usage prose is not part of the contract, but
these behaviors are:

- parser errors write to stderr, leave stdout empty and exit 2;
- `--help`/`-h` manuals, bare invocation, `init` synopsis and the
  stack-help shortcut print to stdout and exit 0;
- runtime errors use `Error: <message>\n` on stderr with exit 1;
- `KeyboardInterrupt` uses `\nInterrupted\n` on stderr with exit 130.

## Explicit non-exceptions

- No sorting/whitespace/message normalization.
- No ignoring files, extra files or mode differences.
- No masking of recorded stub command order or arguments.
- No dynamic date/version normalization inside example code or arbitrary
  text beyond EX-02/EX-05/EX-06.

Changes to this list require a contract update in
`docs/CONTRACT.md` and owner review.
