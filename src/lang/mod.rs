pub mod typescript;

use anyhow::Result;
use crate::output::json::FileDoc;

/// Parsing and symbol-extraction interface implemented by each language backend.
pub trait Language {
    /// Short lowercase name used in the `language` field of [`FileDoc`].
    fn name(&self) -> &'static str;

    /// File extensions (without leading dot) handled by this backend.
    fn extensions(&self) -> &[&'static str];

    /// Parses `source` and returns a [`FileDoc`] with symbols and imports.
    /// `path` is used only to populate `FileDoc::path`; the file is not read here.
    fn parse_file(&self, path: &std::path::Path, source: &str) -> Result<FileDoc>;
}

/// Returns a boxed [`Language`] for `path`'s extension, or `None` if unsupported.
pub fn language_for_path(path: &std::path::Path) -> Option<Box<dyn Language>> {
    let ext = path.extension()?.to_str()?;
    match ext {
        "ts" | "tsx" => Some(Box::new(typescript::TypeScriptLang)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn ts_extension_returns_typescript_backend() {
        let lang = language_for_path(Path::new("foo.ts"));
        assert!(lang.is_some());
        assert_eq!(lang.unwrap().name(), "typescript");
    }

    #[test]
    fn tsx_extension_returns_typescript_backend() {
        let lang = language_for_path(Path::new("foo.tsx"));
        assert!(lang.is_some());
        assert_eq!(lang.unwrap().name(), "typescript");
    }

    #[test]
    fn unsupported_extensions_return_none() {
        for ext in ["rs", "py", "js", "go", "txt"] {
            let path = format!("foo.{ext}");
            assert!(
                language_for_path(Path::new(&path)).is_none(),
                ".{ext} should not be supported in v1"
            );
        }
    }

    #[test]
    fn no_extension_returns_none() {
        assert!(language_for_path(Path::new("Makefile")).is_none());
    }
}
