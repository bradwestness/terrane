; Terrane (.trn) Tree-sitter syntax highlighting queries (Neovim / Helix / Zed)

(comment) @comment

(keyword_declaration) @keyword.function
(keyword_import) @keyword.import
(keyword_clause) @keyword
(keyword_binding) @keyword.storage
(keyword_control) @keyword.control
(keyword_contract) @keyword.directive
(keyword_host) @keyword.operator
(keyword_hole) @keyword.exception
(keyword_operator) @operator

(ownership_mode) @keyword.modifier
(capability) @attribute

(primitive_type) @type.builtin
(type_identifier) @type
(module_path) @module

(fn_form name: (identifier) @function)
(const_form name: (identifier) @constant)
(param_decl name: (identifier) @variable.parameter)
(field_decl name: (identifier) @property)
(variant_decl name: (type_identifier) @constructor)
(let_form name: (identifier) @variable)

(qualified_identifier) @function.call
(host_op) @function.builtin
(typed_hole) @error

(boolean_literal) @boolean
(unit_literal) @constant.builtin
(int_literal) @number
(float_literal) @number.float
(string_literal) @string
(wildcard) @variable.builtin

["(" ")"] @punctuation.bracket
