use serde::{Deserialize, Serialize};

/// Schema version emitted in every output document.
/// Increment when the JSON shape changes in a breaking way.
pub const SCHEMA_VERSION: &str = "1";

/// Root output document produced by a `diglett dig` run.
#[derive(Debug, Serialize, Deserialize)]
pub struct ContextDoc {
    pub schema_version: String,
    pub files: Vec<FileDoc>,
    /// Imports that could not be resolved to a file in the walk.
    pub unresolved: Vec<UnresolvedRef>,
}

/// Symbol and import information for a single source file.
#[derive(Debug, Serialize, Deserialize)]
pub struct FileDoc {
    /// Path relative to the working directory, or absolute if outside it.
    pub path: String,
    pub language: String,
    pub symbols: Vec<Symbol>,
    pub imports: Vec<ImportRef>,
}

/// A top-level declaration extracted from a source file.
#[derive(Debug, Serialize, Deserialize)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    /// 1-based source line of the declaration keyword.
    pub line: usize,
}

/// Discriminator for the kind of top-level declaration.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Function,
    Class,
    Interface,
    TypeAlias,
    Enum,
    Variable,
}

/// A static `import … from "…"` statement found in a source file.
#[derive(Debug, Serialize, Deserialize)]
pub struct ImportRef {
    /// Module specifier exactly as written in source.
    pub specifier: String,
    /// Resolved file path relative to cwd, present only when the resolver
    /// successfully located the file on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_path: Option<String>,
}

/// An import that the resolver could not map to a file.
#[derive(Debug, Serialize, Deserialize)]
pub struct UnresolvedRef {
    /// File containing the unresolvable import.
    pub from_file: String,
    pub specifier: String,
    pub reason: UnresolvedReason,
}

/// Why a particular import specifier could not be resolved.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UnresolvedReason {
    /// Bare specifier (e.g. `"react"`) — an external npm package.
    ExternalPackage,
    /// Relative or absolute path that does not exist on disk.
    FileNotFound,
    /// tsconfig `paths` alias — not expanded in v1.
    TsconfigPathsNotSupported,
    /// Dynamic `import()` expression — not tracked in v1.
    DynamicImport,
}

impl ContextDoc {
    /// Creates an empty document stamped with the current [`SCHEMA_VERSION`].
    pub fn new() -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            files: Vec::new(),
            unresolved: Vec::new(),
        }
    }

    /// Serialises the document to JSON. Pass `pretty = true` for indented output.
    pub fn render(&self, pretty: bool) -> anyhow::Result<String> {
        if pretty {
            Ok(serde_json::to_string_pretty(self)?)
        } else {
            Ok(serde_json::to_string(self)?)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_doc_has_correct_schema_version() {
        let doc = ContextDoc::new();
        assert_eq!(doc.schema_version, SCHEMA_VERSION);
        assert!(doc.files.is_empty());
        assert!(doc.unresolved.is_empty());
    }

    #[test]
    fn render_compact_contains_no_newlines() {
        let doc = ContextDoc::new();
        let json = doc.render(false).unwrap();
        assert!(!json.contains('\n'));
        assert!(json.contains(r#""schema_version":"1""#));
    }

    #[test]
    fn render_pretty_is_indented() {
        let doc = ContextDoc::new();
        let json = doc.render(true).unwrap();
        assert!(json.contains('\n'));
    }

    #[test]
    fn symbol_kind_serialises_to_snake_case() {
        assert_eq!(
            serde_json::to_string(&SymbolKind::TypeAlias).unwrap(),
            r#""type_alias""#
        );
        assert_eq!(
            serde_json::to_string(&SymbolKind::Function).unwrap(),
            r#""function""#
        );
    }

    #[test]
    fn unresolved_reason_serialises_to_snake_case() {
        assert_eq!(
            serde_json::to_string(&UnresolvedReason::ExternalPackage).unwrap(),
            r#""external_package""#
        );
        assert_eq!(
            serde_json::to_string(&UnresolvedReason::FileNotFound).unwrap(),
            r#""file_not_found""#
        );
    }

    #[test]
    fn import_ref_omits_resolved_path_when_none() {
        let imp = ImportRef { specifier: "react".into(), resolved_path: None };
        let json = serde_json::to_string(&imp).unwrap();
        assert!(!json.contains("resolved_path"));
    }

    #[test]
    fn import_ref_includes_resolved_path_when_some() {
        let imp = ImportRef {
            specifier: "./foo".into(),
            resolved_path: Some("src/foo.ts".into()),
        };
        let json = serde_json::to_string(&imp).unwrap();
        assert!(json.contains("resolved_path"));
    }

    #[test]
    fn render_round_trips_through_deserialise() {
        let mut doc = ContextDoc::new();
        doc.files.push(FileDoc {
            path: "a.ts".into(),
            language: "typescript".into(),
            symbols: vec![Symbol { name: "foo".into(), kind: SymbolKind::Function, line: 1 }],
            imports: vec![],
        });
        let json = doc.render(false).unwrap();
        let decoded: ContextDoc = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.files.len(), 1);
        assert_eq!(decoded.files[0].symbols[0].kind, SymbolKind::Function);
    }
}
