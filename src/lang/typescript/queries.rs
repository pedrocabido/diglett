/// Matches top-level symbol declarations.
/// Captures: @name (identifier), @kind (node type used in post-processing).
pub const SYMBOLS: &str = r#"
(program
  [
    (function_declaration name: (identifier) @name) @function
    (class_declaration name: (type_identifier) @name) @class
    (interface_declaration name: (type_identifier) @name) @interface
    (type_alias_declaration name: (type_identifier) @name) @type_alias
    (enum_declaration name: (identifier) @name) @enum
    (export_statement
      declaration: [
        (function_declaration name: (identifier) @name) @function
        (class_declaration name: (type_identifier) @name) @class
        (interface_declaration name: (type_identifier) @name) @interface
        (type_alias_declaration name: (type_identifier) @name) @type_alias
        (enum_declaration name: (identifier) @name) @enum
        (lexical_declaration
          (variable_declarator name: (identifier) @name)) @variable
      ]
    )
    (lexical_declaration
      (variable_declarator name: (identifier) @name)) @variable
  ]
)
"#;

/// Matches static import declarations.
/// Captures: @specifier (string content).
pub const IMPORTS: &str = r#"
(import_statement
  source: (string (string_fragment) @specifier))
"#;
