# diglett 🕳️

> *"It burrows through the ground at high speed. It can even overturn a large truck."*
> — Pokédex, Generation I

[![Build](https://img.shields.io/badge/build-passing-brightgreen)](#)
[![Tests](https://img.shields.io/badge/tests-49%20passing-brightgreen)](#running-the-tests)
[![License](https://img.shields.io/badge/license-MIT-blue)](#license)
[![Rust](https://img.shields.io/badge/rust-1.95%2B-orange)](#installation)

**diglett** is a command-line tool that burrows through your TypeScript codebase, surfaces every top-level symbol, and maps the underground tunnels (imports) between files — outputting a clean, agent-friendly JSON document.

Feed it to an LLM, a code-analysis pipeline, or your own tooling. It speaks JSON and it never shouts.

---

## Pokédex Entry

```
No. 050 — DIGLETT
Type    : Ground (Rust)
Height  : 0.2 m  (one binary)
Weight  : 0.8 kg (release build, stripped)

Ability : Arena Trap — nothing in your codebase escapes.

DIGLETT burrows through TypeScript source trees at high speed.
It uses tree-sitter to carve precise tunnels, emerges with every
symbol it finds, and faithfully reports the ones it couldn't reach.
It will NOT silently lie to you. That's not very Pokémon-like.
```

---

## What it digs up

Given any TypeScript file (or set of files), diglett extracts:

| Symbol kind | Example |
|---|---|
| `function` | `export function greet() {}` |
| `class` | `export class Dog {}` |
| `interface` | `export interface Animal {}` |
| `type_alias` | `export type ID = string \| number` |
| `enum` | `export enum Color { Red, Green }` |
| `variable` | `export const VERSION = "1.0"` |

It also follows `import` statements across files (BFS up to `--max-depth` hops), resolves relative paths, and puts anything it couldn't dig to in a first-class `unresolved` array — with a reason. No silent failures. Diglett has integrity.

---

## Installation

### From source (recommended for now)

A wild Diglett appeared! Use the right Poké Ball:

```bash
git clone https://github.com/your-handle/diglett
cd diglett
cargo build --release
# Binary lands at ./target/release/diglett
```

Add it to your PATH or symlink it somewhere comfortable:

```bash
ln -s "$(pwd)/target/release/diglett" /usr/local/bin/diglett
```

### Prerequisites

- Rust 1.95+ (install via [rustup](https://rustup.rs/) or `brew install rust`)

---

## Usage

```
diglett <COMMAND>

Commands:
  dig    Analyse one or more files and emit a JSON context document
  help   Print this message or the help of the given subcommand(s)
```

### `diglett dig`

```
diglett dig [OPTIONS] <PATHS>...

Arguments:
  <PATHS>...  Entry-point file(s) or directory to analyse

Options:
      --max-depth <MAX_DEPTH>  Maximum BFS depth for cross-file resolution [default: 3]
      --pretty                 Emit pretty-printed JSON
  -o, --output <FILE>          Write output to FILE instead of stdout
  -h, --help                   Print help
```

**Exit codes:**

| Code | Meaning |
|------|---------|
| `0`  | Success |
| `1`  | Usage error / bad arguments |
| `2`  | I/O or parse error |

---

## Examples

### Analyse a single file

```bash
diglett dig src/index.ts --pretty
```

```json
{
  "schema_version": "1",
  "files": [
    {
      "path": "src/index.ts",
      "language": "typescript",
      "symbols": [
        { "name": "greet",   "kind": "function",   "line": 4 },
        { "name": "Dog",     "kind": "class",       "line": 8 },
        { "name": "Animal",  "kind": "interface",   "line": 12 },
        { "name": "ID",      "kind": "type_alias",  "line": 16 },
        { "name": "Color",   "kind": "enum",        "line": 18 },
        { "name": "VERSION", "kind": "variable",    "line": 20 }
      ],
      "imports": []
    }
  ],
  "unresolved": []
}
```

### Follow imports across files

```bash
diglett dig src/app.ts --max-depth 5 --pretty
```

Diglett will burrow from `app.ts` up to 5 hops deep, adding each reachable TypeScript file to the output:

```json
{
  "schema_version": "1",
  "files": [
    {
      "path": "src/app.ts",
      "language": "typescript",
      "symbols": [],
      "imports": [
        { "specifier": "./utils", "resolved_path": "src/utils.ts" }
      ]
    },
    {
      "path": "src/utils.ts",
      "language": "typescript",
      "symbols": [
        { "name": "answer", "kind": "variable", "line": 1 }
      ],
      "imports": []
    }
  ],
  "unresolved": []
}
```

### When diglett can't reach a tunnel

Unresolvable imports don't blow up the run — they surface in `unresolved` with a reason:

```bash
diglett dig src/mystery.ts --pretty
```

```json
{
  "schema_version": "1",
  "files": [...],
  "unresolved": [
    {
      "from_file": "src/mystery.ts",
      "specifier": "react",
      "reason": "external_package"
    },
    {
      "from_file": "src/mystery.ts",
      "specifier": "./vanished",
      "reason": "file_not_found"
    }
  ]
}
```

Possible `reason` values:

| Reason | Description |
|--------|-------------|
| `external_package` | Bare specifier — an npm package or Node built-in |
| `file_not_found` | Relative path that doesn't exist on disk |
| `tsconfig_paths_not_supported` | tsconfig `paths` alias (v1 limitation) |
| `dynamic_import` | `import()` expression (v1 limitation) |

### Pipe to jq

```bash
# List every function name in the repo
diglett dig src/index.ts | jq '[.files[].symbols[] | select(.kind == "function") | .name]'

# Count unresolved imports
diglett dig src/ | jq '.unresolved | length'

# Write output to file
diglett dig src/index.ts --pretty --output context.json
```

---

## JSON Schema

The output always includes `"schema_version": "1"`. When the shape changes in a breaking way, this number increments. You can rely on it to gate your parsing logic.

```
ContextDoc
├── schema_version: string        # always "1" in v1
├── files: FileDoc[]
│   ├── path: string              # relative to cwd
│   ├── language: string          # "typescript"
│   ├── symbols: Symbol[]
│   │   ├── name: string
│   │   ├── kind: SymbolKind      # see table above
│   │   └── line: number          # 1-based
│   └── imports: ImportRef[]
│       ├── specifier: string     # as written in source
│       └── resolved_path?: string  # present if resolution succeeded
└── unresolved: UnresolvedRef[]
    ├── from_file: string
    ├── specifier: string
    └── reason: UnresolvedReason
```

---

## v1 Limitations (no silent failures)

Diglett is young and still learning new moves. These cases are known, handled explicitly, and will not silently corrupt output:

- **Nested scopes** — only top-level declarations are extracted; symbols inside function bodies or class methods are skipped.
- **Re-exports** — `export { foo } from "./bar"` is not followed.
- **Generics** — instantiation sites are not tracked.
- **Dynamic imports** — `import("./chunk")` is listed in `unresolved` with `"reason": "dynamic_import"`.
- **tsconfig paths** — path aliases are listed in `unresolved` with `"reason": "tsconfig_paths_not_supported"`.
- **JavaScript files** — `.js` / `.mjs` / `.cjs` files are skipped (no language backend yet).

These will be addressed in future versions. Until then, diglett tells you exactly what it couldn't do.

---

## Architecture

```
src/
├── main.rs                        — binary entry point
├── lib.rs                         — library root (for integration tests)
├── cli/mod.rs                     — clap command definitions
├── lang/
│   ├── mod.rs                     — Language trait + dispatch by file extension
│   └── typescript/
│       ├── mod.rs                 — tree-sitter parser, symbol + import extraction
│       └── queries.rs             — tree-sitter S-expression queries
├── output/
│   └── json.rs                    — ContextDoc schema (serde types)
└── resolver/
    └── mod.rs                     — BFS orchestration, relative path resolution
```

The `Language` trait is the seam for future backends (Python, Go, etc.). Adding a new language means implementing three methods and registering an extension.

---

## Running the tests

```bash
cargo test
```

49 tests, zero tolerance for flakiness:

```
running 43 tests   (unit — each module)
running 6 tests    (integration — full pipeline + insta snapshots)
```

Integration tests use [insta](https://insta.rs/) for JSON snapshot testing. The snapshots live in `tests/snapshots/` and are committed — they are the JSON contract. If you change the output shape, run `cargo insta review` to accept the new snapshots.

```bash
# Review snapshot diffs interactively
cargo insta review

# Accept all new snapshots non-interactively (CI)
INSTA_UPDATE=always cargo test
```

---

## Contributing

PRs welcome! A few ground rules (Diglett is particular about its tunnels):

1. **No silent failures.** If something can't be resolved, surface it in `unresolved` with a reason.
2. **Snapshot tests are the contract.** If your change affects JSON output, update snapshots with `cargo insta review` and include them in the PR.
3. **New language backend?** Implement `Language`, add extension dispatch in `lang/mod.rs`, add a fixture file and snapshot.
4. `cargo test` must be green. `cargo clippy` must be happy. That's it.

### TDD — Diglett digs test-first

This project follows a strict Red → Green → Refactor cycle. Diglett wouldn't burrow forward without knowing the ground is solid.

```
1. Write a failing test   →  cargo test  (confirm it's red)
2. Write minimum code     →  cargo test  (make it green)
3. Commit the green state
4. Refactor if needed     →  cargo test  (must stay green throughout)
5. Commit again
```

**Unit tests** live in `#[cfg(test)]` blocks inside each source file — test the function you just touched, right next to it. **Integration tests** live in `tests/integration.rs` and use [insta](https://insta.rs/) snapshots to pin the full JSON output. When you change output shape, run `cargo insta review` and commit the updated `.snap` files — they're the changelog for humans.

Bug fix? Write the reproducing test first, watch it fail, *then* fix. If you can't reproduce it in a test, you don't understand it yet.

### Keeping the docs current

`README.md` and `CLAUDE.md` are part of every PR. If you added a feature, changed behaviour, updated the test count, or discovered a new limitation — update both files. Stale docs are worse than no docs: they confidently lie.

---

## Roadmap

- [ ] JavaScript (`.js` / `.mjs`) support
- [ ] Python backend
- [ ] Re-export tracking (`export { x } from "y"`)
- [ ] tsconfig `paths` resolution
- [ ] Directory entry point (walk all `.ts` files)
- [ ] `--exclude` glob patterns
- [ ] LSP-style watch mode

---

## License

MIT. Use it, fork it, feed it to your LLM pipeline. Just don't make it lie about what it found.

---

*Diglett used DIG! It's super effective!* 🕳️
