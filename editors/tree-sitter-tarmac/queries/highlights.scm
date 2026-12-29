; Tarmac (.trn.html, .trn.xml, .trn.svg, ...) Tree-sitter syntax highlighting queries

(directive_keyword) @keyword.directive
(directive_control) @keyword.control
(directive_builtin) @function.builtin
(keyword_in) @keyword.operator

(param_decl name: (identifier) @variable.parameter)
(param_type) @type.builtin

(extends_directive path: (string_literal) @string.special.path)
(include_directive path: (string_literal) @string.special.path)
(asset_directive path: (string_literal) @string.special.path)
(svg_directive path: (string_literal) @string.special.path)
(wasm_directive path: (string_literal) @string.special.path)
(slot_block name: (string_literal) @label)
(yield_directive slot: (string_literal) @label)

(interpolation_open) @punctuation.special
(interpolation_close) @punctuation.special

(member_expr property: (identifier) @property)
(each_block item: (identifier) @variable)
(identifier) @variable
(operator) @operator

(boolean_literal) @boolean
(int_literal) @number
(string_literal) @string

["(" ")" "," ":" "."] @punctuation.delimiter
