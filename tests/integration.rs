/// Integration tests: run the full pipeline (parse → resolve → render) and
/// assert the JSON output against insta snapshots.
///
/// On first run, or after `cargo insta review`, snapshots are written to
/// `tests/snapshots/`. They are committed and act as the JSON contract.
use std::fs;
use tempfile::TempDir;

use diglett::resolver::build_doc;

// ── helpers ──────────────────────────────────────────────────────────────────

fn tmp() -> TempDir {
    tempfile::tempdir().unwrap()
}

fn write(dir: &TempDir, name: &str, src: &str) -> std::path::PathBuf {
    let p = dir.path().join(name);
    fs::write(&p, src).unwrap();
    p
}

// ── single-file snapshots ─────────────────────────────────────────────────────

#[test]
fn snapshot_all_symbol_kinds() {
    let dir = tmp();
    let entry = write(
        &dir,
        "all_kinds.ts",
        r#"
export function greet(name: string): string { return name; }
export class Dog {}
export interface Animal { name: string; }
export type ID = string | number;
export enum Color { Red, Green }
export const VERSION = "1.0";
"#,
    );

    let doc = build_doc(vec![entry], 0).unwrap();
    let json = doc.render(true).unwrap();
    let json = normalise_paths(&json, &dir);
    insta::assert_snapshot!("all_symbol_kinds", json);
}

#[test]
fn snapshot_external_and_missing_imports() {
    let dir = tmp();
    let entry = write(
        &dir,
        "imports.ts",
        r#"
import React from "react";
import { foo } from "./missing";
import path from "node:path";
"#,
    );

    let doc = build_doc(vec![entry], 3).unwrap();
    let json = doc.render(true).unwrap();
    let json = normalise_paths(&json, &dir);
    insta::assert_snapshot!("external_and_missing_imports", json);
}

#[test]
fn snapshot_cross_file_resolution() {
    let dir = tmp();
    write(&dir, "b.ts", "export const answer = 42;");
    let entry = write(&dir, "a.ts", r#"import { answer } from "./b";"#);

    let doc = build_doc(vec![entry], 3).unwrap();
    let json = doc.render(true).unwrap();
    let json = normalise_paths(&json, &dir);
    insta::assert_snapshot!("cross_file_resolution", json);
}

#[test]
fn snapshot_max_depth_respected() {
    let dir = tmp();
    write(&dir, "c.ts", "export const deep = true;");
    write(&dir, "b.ts", r#"import { deep } from "./c";"#);
    let entry = write(&dir, "a.ts", r#"import { x } from "./b";"#);

    // depth=1: a → b is followed, b → c is NOT.
    let doc = build_doc(vec![entry], 1).unwrap();
    let json = doc.render(true).unwrap();
    let json = normalise_paths(&json, &dir);
    insta::assert_snapshot!("max_depth_1", json);
}

#[test]
fn snapshot_empty_file() {
    let dir = tmp();
    let entry = write(&dir, "empty.ts", "");

    let doc = build_doc(vec![entry], 0).unwrap();
    let json = doc.render(true).unwrap();
    let json = normalise_paths(&json, &dir);
    insta::assert_snapshot!("empty_file", json);
}

#[test]
fn schema_version_is_always_1() {
    let dir = tmp();
    let entry = write(&dir, "v.ts", "");
    let doc = build_doc(vec![entry], 0).unwrap();
    assert_eq!(doc.schema_version, "1");
}

// ── helpers ──────────────────────────────────────────────────────────────────

/// Replaces the unique `TempDir` path with `<tmp>` so snapshots are portable.
///
/// Uses both the raw path and its canonical form because macOS symlinks
/// `/var/folders/…` → `/private/var/folders/…`.
fn normalise_paths(json: &str, dir: &TempDir) -> String {
    let raw = dir.path().to_string_lossy().into_owned();
    let canonical = dir
        .path()
        .canonicalize()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| raw.clone());
    // Replace canonical first so the longer string is matched before raw.
    let json = json.replace(&canonical, "<tmp>");
    json.replace(&raw, "<tmp>")
}
