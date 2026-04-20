use anyhow::Result;
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::Write as IoWrite;
use std::path::{Path, PathBuf};

use crate::lang::language_for_path;
use crate::output::json::{ContextDoc, UnresolvedReason, UnresolvedRef};

/// Entry point for the `diglett dig` command.
///
/// Builds a [`ContextDoc`] via BFS from `entry_paths` up to `max_depth` hops,
/// then writes JSON to `output` (or stdout if `None`).
pub fn dig(
    entry_paths: Vec<PathBuf>,
    max_depth: u32,
    pretty: bool,
    output: Option<PathBuf>,
) -> Result<()> {
    let doc = build_doc(entry_paths, max_depth)?;
    let json = doc.render(pretty)?;

    match output {
        Some(path) => {
            let mut f = fs::File::create(&path)?;
            f.write_all(json.as_bytes())?;
        }
        None => println!("{json}"),
    }

    Ok(())
}

/// Performs a BFS over the import graph starting from `entry_paths`.
///
/// Files deeper than `max_depth` edges from an entry point are not visited.
/// Files with unsupported extensions are skipped without error.
pub fn build_doc(entry_paths: Vec<PathBuf>, max_depth: u32) -> Result<ContextDoc> {
    let mut doc = ContextDoc::new();
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut queue: VecDeque<(PathBuf, u32)> = VecDeque::new();

    for p in &entry_paths {
        queue.push_back((p.canonicalize()?, 0));
    }

    while let Some((path, depth)) = queue.pop_front() {
        if visited.contains(&path) {
            continue;
        }
        visited.insert(path.clone());

        let Some(lang) = language_for_path(&path) else {
            continue;
        };

        let source = fs::read_to_string(&path)?;
        let mut file_doc = lang.parse_file(&path, &source)?;

        if let Ok(rel) = path.strip_prefix(std::env::current_dir()?) {
            file_doc.path = rel.to_string_lossy().into_owned();
        }

        for imp in &mut file_doc.imports {
            let specifier = imp.specifier.clone();

            if is_external(&specifier) {
                doc.unresolved.push(UnresolvedRef {
                    from_file: file_doc.path.clone(),
                    specifier,
                    reason: UnresolvedReason::ExternalPackage,
                });
                continue;
            }

            if specifier.starts_with("import(") {
                doc.unresolved.push(UnresolvedRef {
                    from_file: file_doc.path.clone(),
                    specifier,
                    reason: UnresolvedReason::DynamicImport,
                });
                continue;
            }

            match resolve_relative(&path, &specifier) {
                Some(resolved) => {
                    imp.resolved_path = Some(
                        resolved
                            .strip_prefix(std::env::current_dir().unwrap_or_default())
                            .unwrap_or(&resolved)
                            .to_string_lossy()
                            .into_owned(),
                    );

                    if depth < max_depth && !visited.contains(&resolved) {
                        queue.push_back((resolved, depth + 1));
                    }
                }
                None => {
                    doc.unresolved.push(UnresolvedRef {
                        from_file: file_doc.path.clone(),
                        specifier,
                        reason: UnresolvedReason::FileNotFound,
                    });
                }
            }
        }

        doc.files.push(file_doc);
    }

    Ok(doc)
}

/// Returns `true` for bare specifiers (npm packages, node builtins, etc.).
///
/// Relative (`./`, `../`) and absolute (`/`) specifiers return `false`.
pub fn is_external(specifier: &str) -> bool {
    !specifier.starts_with('.') && !specifier.starts_with('/')
}

/// Resolves a relative `specifier` from `from_file`'s directory.
///
/// Tries the specifier as-is, then appends `.ts`, `.tsx`, `.d.ts`,
/// `/index.ts`, and `/index.tsx` in order, returning the first path that
/// exists as a regular file.
pub fn resolve_relative(from_file: &Path, specifier: &str) -> Option<PathBuf> {
    let base = from_file.parent()?;
    let candidate = base.join(specifier);

    let suffixes = ["", ".ts", ".tsx", ".d.ts", "/index.ts", "/index.tsx"];
    for suffix in &suffixes {
        let p = if suffix.is_empty() {
            candidate.clone()
        } else {
            PathBuf::from(format!("{}{suffix}", candidate.display()))
        };
        if let Ok(canonical) = p.canonicalize() {
            if canonical.is_file() {
                return Some(canonical);
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    // --- is_external ---

    #[test]
    fn bare_specifier_is_external() {
        assert!(is_external("react"));
        assert!(is_external("lodash/merge"));
        assert!(is_external("@scope/pkg"));
    }

    #[test]
    fn relative_specifier_is_not_external() {
        assert!(!is_external("./foo"));
        assert!(!is_external("../bar"));
    }

    #[test]
    fn absolute_specifier_is_not_external() {
        assert!(!is_external("/usr/local/lib/foo"));
    }

    // --- resolve_relative ---

    fn make_dir() -> TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn resolves_explicit_ts_extension() {
        let dir = make_dir();
        let file = dir.path().join("foo.ts");
        fs::write(&file, "").unwrap();

        let from = dir.path().join("entry.ts");
        let resolved = resolve_relative(&from, "./foo.ts");
        assert_eq!(resolved.unwrap(), file.canonicalize().unwrap());
    }

    #[test]
    fn resolves_bare_specifier_by_appending_ts() {
        let dir = make_dir();
        let file = dir.path().join("utils.ts");
        fs::write(&file, "").unwrap();

        let from = dir.path().join("entry.ts");
        let resolved = resolve_relative(&from, "./utils");
        assert_eq!(resolved.unwrap(), file.canonicalize().unwrap());
    }

    #[test]
    fn resolves_index_ts_for_directory_import() {
        let dir = make_dir();
        let subdir = dir.path().join("helpers");
        fs::create_dir(&subdir).unwrap();
        let index = subdir.join("index.ts");
        fs::write(&index, "").unwrap();

        let from = dir.path().join("entry.ts");
        let resolved = resolve_relative(&from, "./helpers");
        assert_eq!(resolved.unwrap(), index.canonicalize().unwrap());
    }

    #[test]
    fn returns_none_for_missing_file() {
        let dir = make_dir();
        let from = dir.path().join("entry.ts");
        assert!(resolve_relative(&from, "./nonexistent").is_none());
    }

    // --- build_doc BFS ---

    #[test]
    fn single_file_no_imports_produces_one_file_doc() {
        let dir = make_dir();
        let entry = dir.path().join("a.ts");
        fs::write(&entry, "export function hello() {}").unwrap();

        let doc = build_doc(vec![entry], 3).unwrap();
        assert_eq!(doc.files.len(), 1);
        assert_eq!(doc.files[0].symbols[0].name, "hello");
    }

    #[test]
    fn external_imports_appear_in_unresolved() {
        let dir = make_dir();
        let entry = dir.path().join("a.ts");
        fs::write(&entry, r#"import React from "react";"#).unwrap();

        let doc = build_doc(vec![entry], 0).unwrap();
        assert_eq!(doc.unresolved.len(), 1);
        assert_eq!(doc.unresolved[0].specifier, "react");
        assert!(matches!(
            doc.unresolved[0].reason,
            UnresolvedReason::ExternalPackage
        ));
    }

    #[test]
    fn missing_relative_import_appears_in_unresolved() {
        let dir = make_dir();
        let entry = dir.path().join("a.ts");
        fs::write(&entry, r#"import x from "./ghost";"#).unwrap();

        let doc = build_doc(vec![entry], 3).unwrap();
        assert!(doc.unresolved.iter().any(|u| u.specifier == "./ghost"
            && matches!(u.reason, UnresolvedReason::FileNotFound)));
    }

    #[test]
    fn bfs_follows_resolved_imports() {
        let dir = make_dir();
        let b = dir.path().join("b.ts");
        fs::write(&b, "export const B = 1;").unwrap();

        let a = dir.path().join("a.ts");
        fs::write(&a, r#"import { B } from "./b";"#).unwrap();

        let doc = build_doc(vec![a], 3).unwrap();
        assert_eq!(doc.files.len(), 2);
    }

    #[test]
    fn max_depth_zero_stops_at_entry() {
        let dir = make_dir();
        let b = dir.path().join("b.ts");
        fs::write(&b, "export const B = 1;").unwrap();

        let a = dir.path().join("a.ts");
        fs::write(&a, r#"import { B } from "./b";"#).unwrap();

        let doc = build_doc(vec![a], 0).unwrap();
        assert_eq!(doc.files.len(), 1, "depth=0 should not follow imports");
    }

    #[test]
    fn duplicate_entry_paths_are_visited_once() {
        let dir = make_dir();
        let entry = dir.path().join("a.ts");
        fs::write(&entry, "export function x() {}").unwrap();

        let doc = build_doc(vec![entry.clone(), entry], 0).unwrap();
        assert_eq!(doc.files.len(), 1);
    }

    #[test]
    fn circular_imports_do_not_loop_forever() {
        let dir = make_dir();
        let a = dir.path().join("a.ts");
        let b = dir.path().join("b.ts");
        fs::write(&a, r#"import { B } from "./b";"#).unwrap();
        fs::write(&b, r#"import { A } from "./a";"#).unwrap();

        // Should terminate cleanly.
        let doc = build_doc(vec![a], 10).unwrap();
        assert_eq!(doc.files.len(), 2);
    }
}
