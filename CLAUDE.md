# CLAUDE.md — diglett

Context for Claude Code sessions on this project.

## Keeping this file (and README.md) up to date

**Both `CLAUDE.md` and `README.md` are living documents.** Update them whenever something meaningful changes — a new architectural decision, a new dependency constraint, a new limitation discovered, a workflow tweak that saved time, or anything that surprised you and would have been useful to know at the start of the session.

- `CLAUDE.md` is for agents and developers working *inside* the codebase — commands, decisions, traps, conventions.
- `README.md` is for anyone arriving cold from the outside — usage, examples, honest limitations.

If you added a feature, updated the test count, changed the JSON schema, or learned something about how tree-sitter queries work: **update both files before closing the session.** Future-you (and future-Claude) will thank you.

## What this project is

`diglett` is a Rust CLI binary that parses TypeScript source files with tree-sitter, extracts top-level symbols and import statements, follows imports via BFS, and emits a JSON context document. The primary use-case is feeding structured code context to LLMs and analysis pipelines.

Named after the Pokémon that burrows underground — it digs through your codebase.

## Build & run

```bash
cargo build                    # dev build
cargo build --release          # stripped + LTO binary at target/release/diglett
cargo run -- dig <file> --pretty   # run without installing
```

## Test

```bash
cargo test                     # all 49 tests (43 unit + 6 integration)
cargo test --test integration  # integration only
cargo insta review             # interactive snapshot review after output changes
INSTA_UPDATE=always cargo test # auto-accept snapshots (use in CI or first-run)
```

Snapshots live in `tests/snapshots/`. They are committed and represent the JSON output contract. **Always update and commit snapshots when the output shape changes.**

## TDD workflow

This project is developed test-first. Every feature, fix, or refactor follows the same cycle:

```
Red → Green → (commit) → Refactor → (commit)
```

### The cycle in practice

**1. Red — write a failing test first**

Before writing any implementation code, write the test that describes the desired behaviour. For a unit change, add a `#[test]` in the relevant module's `#[cfg(test)]` block. For a new pipeline behaviour, add a case in `tests/integration.rs`.

```bash
cargo test          # confirm the new test fails — if it passes you wrote it wrong
```

**2. Green — write the minimum code to pass**

No extra abstractions, no speculative generality. Make the test pass with the simplest correct code.

```bash
cargo test          # all tests must be green before moving on
```

**3. Commit**

A green checkpoint is a safe landing. Commit here so the refactor step is easily reversible.

**4. Refactor — clean up without changing behaviour**

Tests stay green throughout. If they go red during refactor, you changed behaviour — revert and try again.

```bash
cargo test          # must stay green at every step
```

**5. Commit again**

### Where each kind of test lives

| What to test | Where to put it | Tool |
|---|---|---|
| A pure function (`is_external`, `resolve_relative`) | `#[cfg(test)]` in the same file | `#[test]` |
| A parser behaviour (new symbol kind, edge case) | `src/lang/typescript/mod.rs` tests | `#[test]` with inline source string |
| A schema / serialisation invariant | `src/output/json.rs` tests | `#[test]` |
| Full pipeline input → JSON output | `tests/integration.rs` | `insta::assert_snapshot!` |

### Snapshot tests are the JSON contract

Integration tests use [insta](https://insta.rs/) snapshots. When you add a new integration test or change output shape:

```bash
INSTA_UPDATE=always cargo test   # write / update .snap files
cargo insta review               # review diffs interactively before committing
```

Snapshot files in `tests/snapshots/` are **committed to git**. Reviewers can see exactly what the JSON output looks like — no mental model required.

### Rules

- Never write implementation code before a failing test exists for it.
- Never mark a feature done if `cargo test` is red.
- `unwrap()` is banned in production paths. In tests, `unwrap()` is fine — a panic is a test failure, which is the correct signal.
- When fixing a bug: write a test that reproduces it *first*, watch it fail, then fix.

## Project structure

```
src/
├── main.rs          — binary entry, delegates to lib
├── lib.rs           — crate root, re-exports all modules
├── cli/mod.rs       — clap arg definitions (Cli, Command::Dig)
├── lang/
│   ├── mod.rs       — Language trait + language_for_path() dispatch
│   └── typescript/
│       ├── mod.rs   — TypeScriptLang: parses with tree-sitter, runs queries
│       └── queries.rs — tree-sitter S-expressions for symbols and imports
├── output/
│   └── json.rs      — ContextDoc, FileDoc, Symbol, ImportRef, UnresolvedRef (serde)
└── resolver/
    └── mod.rs       — build_doc() BFS, is_external(), resolve_relative()
tests/
├── integration.rs   — full-pipeline tests using insta JSON snapshots
├── fixtures/        — sample .ts files for manual testing
└── snapshots/       — committed insta snapshot files
```

## Key architectural decisions

- **Single crate with module seams** — `lib.rs` exposes all modules so integration tests can import `diglett::resolver::build_doc` directly. The binary in `main.rs` uses the lib.
- **`Language` trait** — the extension point for new language backends. Implement `name()`, `extensions()`, `parse_file()`, register in `language_for_path()`. No other changes required.
- **`schema_version: "1"` from day one** — bump when the JSON shape breaks. Consumers can gate on it.
- **First-class `unresolved` array** — nothing is silently dropped. Every import that can't be resolved gets an entry with a typed `reason`.
- **BFS traversal** — `build_doc()` in `resolver/mod.rs` uses a `VecDeque` + `HashSet` to walk the import graph without infinite loops. Depth is capped by `--max-depth`.
- **Top-level symbols only (v1)** — nested scopes, re-exports, generics, and dynamic imports are explicitly punted. Dynamic imports surface as `unresolved` with `reason: "dynamic_import"`.

## Dependency constraints

- **`tree-sitter` is pinned to `0.23.2`** — `tree-sitter-typescript` has not published a 0.26-compatible version on crates.io as of 2026-04. Do not bump `tree-sitter` until `tree-sitter-typescript` catches up.
- **`tree-sitter-typescript` is pinned to `0.23.2`** — latest available.
- All other deps are pinned to their latest compatible versions as of 2026-04.

## Adding a new language backend

1. Create `src/lang/<language>/mod.rs` and `queries.rs`.
2. Implement `pub struct <Language>Lang` and `impl Language for <Language>Lang`.
3. Add the crate (e.g. `tree-sitter-python`) to `Cargo.toml`.
4. Register extensions in `src/lang/mod.rs` → `language_for_path()`.
5. Add a fixture file in `tests/fixtures/` and a snapshot integration test.

## v1 known limitations (do not silently work around these)

- Nested scope symbols not extracted.
- `export { x } from "y"` re-exports not followed.
- `tsconfig` `paths` aliases surfaced as `unresolved` with `tsconfig_paths_not_supported`.
- Dynamic `import()` surfaced as `unresolved` with `dynamic_import`.
- `.js` / `.mjs` / `.cjs` files skipped (no JS backend yet).

## Code style

- No comments unless the *why* is non-obvious. Doc comments (`///`) on every public item.
- No `unwrap()` in production code paths — use `?` with `anyhow::Context`.
- `SymbolKind` is `Copy` — pass by value, no cloning needed.
- Integration tests normalise temp paths via `normalise_paths(&json, &dir)` before snapshotting — keeps snapshots portable across machines.
