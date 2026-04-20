pub mod queries;

use anyhow::{Context, Result};
use std::path::Path;
use tree_sitter::{Node, Parser, Query, QueryCursor};

use crate::lang::Language;
use crate::output::json::{FileDoc, ImportRef, Symbol, SymbolKind};

/// Tree-sitter–based TypeScript/TSX language backend.
pub struct TypeScriptLang;

impl Language for TypeScriptLang {
    fn name(&self) -> &'static str {
        "typescript"
    }

    fn extensions(&self) -> &[&'static str] {
        &["ts", "tsx"]
    }

    /// Parses `source` with tree-sitter and returns symbols and imports.
    ///
    /// Only top-level declarations are extracted (v1 scope). Nested symbols,
    /// re-exports, and generic instantiation sites are not tracked.
    fn parse_file(&self, path: &Path, source: &str) -> Result<FileDoc> {
        let mut parser = Parser::new();
        let ts_lang = tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into();
        parser.set_language(&ts_lang)?;

        let tree = parser
            .parse(source, None)
            .context("tree-sitter failed to produce a parse tree")?;

        let symbols = extract_symbols(tree.root_node(), source, &ts_lang)?;
        let imports = extract_imports(tree.root_node(), source, &ts_lang)?;

        Ok(FileDoc {
            path: path.to_string_lossy().into_owned(),
            language: self.name().to_string(),
            symbols,
            imports,
        })
    }
}

/// Runs the SYMBOLS query and returns one [`Symbol`] per top-level declaration.
fn extract_symbols(
    root: Node,
    source: &str,
    lang: &tree_sitter::Language,
) -> Result<Vec<Symbol>> {
    let query = Query::new(lang, queries::SYMBOLS).context("invalid symbol query")?;
    let mut cursor = QueryCursor::new();
    let mut symbols = Vec::new();

    let name_idx = query.capture_index_for_name("name").unwrap();
    let kind_captures: &[(&str, SymbolKind)] = &[
        ("function", SymbolKind::Function),
        ("class", SymbolKind::Class),
        ("interface", SymbolKind::Interface),
        ("type_alias", SymbolKind::TypeAlias),
        ("enum", SymbolKind::Enum),
        ("variable", SymbolKind::Variable),
    ];

    for m in cursor.matches(&query, root, source.as_bytes()) {
        let name_node = m
            .captures
            .iter()
            .find(|c| c.index == name_idx)
            .map(|c| c.node);

        let kind = kind_captures.iter().find_map(|(cap_name, kind)| {
            let idx = query.capture_index_for_name(cap_name)?;
            m.captures.iter().any(|c| c.index == idx).then_some(*kind)
        });

        if let (Some(name_node), Some(kind)) = (name_node, kind) {
            symbols.push(Symbol {
                name: source[name_node.byte_range()].to_string(),
                kind,
                line: name_node.start_position().row + 1,
            });
        }
    }

    Ok(symbols)
}

/// Runs the IMPORTS query and returns one [`ImportRef`] per static import statement.
///
/// Dynamic `import()` expressions are not matched here; the resolver marks them
/// as unresolved with [`UnresolvedReason::DynamicImport`].
fn extract_imports(
    root: Node,
    source: &str,
    lang: &tree_sitter::Language,
) -> Result<Vec<ImportRef>> {
    let query = Query::new(lang, queries::IMPORTS).context("invalid import query")?;
    let mut cursor = QueryCursor::new();
    let mut imports = Vec::new();

    let spec_idx = query.capture_index_for_name("specifier").unwrap();

    for m in cursor.matches(&query, root, source.as_bytes()) {
        if let Some(cap) = m.captures.iter().find(|c| c.index == spec_idx) {
            imports.push(ImportRef {
                specifier: source[cap.node.byte_range()].to_string(),
                resolved_path: None,
            });
        }
    }

    Ok(imports)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> FileDoc {
        TypeScriptLang
            .parse_file(Path::new("test.ts"), source)
            .expect("parse failed")
    }

    // --- symbol extraction ---

    #[test]
    fn extracts_top_level_function() {
        let doc = parse("function hello() {}");
        assert_eq!(doc.symbols.len(), 1);
        assert_eq!(doc.symbols[0].name, "hello");
        assert_eq!(doc.symbols[0].kind, SymbolKind::Function);
        assert_eq!(doc.symbols[0].line, 1);
    }

    #[test]
    fn extracts_exported_function() {
        let doc = parse("export function greet(name: string) {}");
        assert_eq!(doc.symbols[0].kind, SymbolKind::Function);
        assert_eq!(doc.symbols[0].name, "greet");
    }

    #[test]
    fn extracts_class() {
        let doc = parse("class Dog {}");
        assert_eq!(doc.symbols[0].kind, SymbolKind::Class);
        assert_eq!(doc.symbols[0].name, "Dog");
    }

    #[test]
    fn extracts_interface() {
        let doc = parse("interface Animal { name: string; }");
        assert_eq!(doc.symbols[0].kind, SymbolKind::Interface);
        assert_eq!(doc.symbols[0].name, "Animal");
    }

    #[test]
    fn extracts_type_alias() {
        let doc = parse("type ID = string | number;");
        assert_eq!(doc.symbols[0].kind, SymbolKind::TypeAlias);
        assert_eq!(doc.symbols[0].name, "ID");
    }

    #[test]
    fn extracts_enum() {
        let doc = parse("enum Color { Red, Green }");
        assert_eq!(doc.symbols[0].kind, SymbolKind::Enum);
        assert_eq!(doc.symbols[0].name, "Color");
    }

    #[test]
    fn extracts_const_variable() {
        let doc = parse("const VERSION = '1.0';");
        assert_eq!(doc.symbols[0].kind, SymbolKind::Variable);
        assert_eq!(doc.symbols[0].name, "VERSION");
    }

    #[test]
    fn extracts_all_six_kinds_together() {
        let src = r#"
function greet() {}
class Dog {}
interface Animal {}
type ID = string;
enum Color { Red }
const VERSION = '1';
"#;
        let doc = parse(src);
        assert_eq!(doc.symbols.len(), 6);
    }

    #[test]
    fn empty_file_yields_no_symbols() {
        let doc = parse("");
        assert!(doc.symbols.is_empty());
    }

    #[test]
    fn line_numbers_are_one_based() {
        let src = "\n\nfunction deep() {}";
        let doc = parse(src);
        assert_eq!(doc.symbols[0].line, 3);
    }

    // --- import extraction ---

    #[test]
    fn extracts_relative_import() {
        let doc = parse(r#"import { foo } from "./other";"#);
        assert_eq!(doc.imports.len(), 1);
        assert_eq!(doc.imports[0].specifier, "./other");
    }

    #[test]
    fn extracts_bare_package_import() {
        let doc = parse(r#"import React from "react";"#);
        assert_eq!(doc.imports[0].specifier, "react");
    }

    #[test]
    fn extracts_multiple_imports() {
        let src = r#"
import A from "a";
import B from "./b";
import C from "../c";
"#;
        let doc = parse(src);
        assert_eq!(doc.imports.len(), 3);
    }

    #[test]
    fn resolved_path_is_none_after_parse() {
        let doc = parse(r#"import X from "./x";"#);
        assert!(doc.imports[0].resolved_path.is_none());
    }

    #[test]
    fn no_imports_in_plain_source() {
        let doc = parse("const x = 1;");
        assert!(doc.imports.is_empty());
    }

    // --- metadata ---

    #[test]
    fn file_doc_language_is_typescript() {
        let doc = parse("");
        assert_eq!(doc.language, "typescript");
    }

    #[test]
    fn file_doc_path_matches_given_path() {
        let doc = TypeScriptLang
            .parse_file(Path::new("src/foo.ts"), "")
            .unwrap();
        assert_eq!(doc.path, "src/foo.ts");
    }
}
