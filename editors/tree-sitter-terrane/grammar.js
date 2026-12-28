/// <reference types="tree-sitter-cli/dsl" />
// @ts-check
// Tree-sitter grammar for Terrane (.trn) canonical SSA/ANF S-expression IR.

module.exports = grammar({
  name: "terrane",

  extras: ($) => [
    /\s/,
    $.comment,
  ],

  word: ($) => $.identifier,

  rules: {
    source_file: ($) => repeat($._form),

    comment: (_) => token(seq(";", /[^\r\n]*/)),

    _form: ($) =>
      choice(
        $.module_form,
        $.use_form,
        $.const_form,
        $.struct_form,
        $.enum_form,
        $.fn_type_form,
        $.fn_form,
        $.contract_form,
        $.let_form,
        $.set_form,
        $.host_call,
        $.hole_expr,
        $.list,
        $._atom,
      ),

    module_form: ($) =>
      seq(
        "(",
        field("keyword", alias("module", $.keyword_declaration)),
        field("name", $.module_path),
        repeat($._form),
        ")",
      ),

    use_form: ($) =>
      seq(
        "(",
        field("keyword", alias("use", $.keyword_import)),
        field("path", $.module_path),
        optional(seq(alias("as", $.keyword_import), field("alias", $.identifier))),
        ")",
      ),

    const_form: ($) =>
      seq(
        "(",
        field("keyword", alias("const", $.keyword_declaration)),
        field("name", $.identifier),
        field("type", $._type),
        field("value", $._form),
        ")",
      ),

    struct_form: ($) =>
      seq(
        "(",
        field("keyword", alias("struct", $.keyword_declaration)),
        field("name", $.type_identifier),
        repeat($.field_decl),
        ")",
      ),

    field_decl: ($) =>
      seq(
        "(",
        alias("field", $.keyword_declaration),
        field("name", $.identifier),
        field("type", $._type),
        ")",
      ),

    enum_form: ($) =>
      seq(
        "(",
        field("keyword", alias("enum", $.keyword_declaration)),
        field("name", $.type_identifier),
        repeat($.variant_decl),
        ")",
      ),

    variant_decl: ($) =>
      seq(
        "(",
        alias("variant", $.keyword_declaration),
        field("name", $.type_identifier),
        repeat($._type),
        ")",
      ),

    fn_type_form: ($) =>
      seq(
        "(",
        field("keyword", alias("fn_type", $.keyword_declaration)),
        field("name", $.type_identifier),
        repeat($._form),
        ")",
      ),

    fn_form: ($) =>
      seq(
        "(",
        field(
          "keyword",
          alias(choice("fn", "ghost_fn"), $.keyword_declaration),
        ),
        field("name", $.identifier),
        repeat(
          choice(
            $.params_clause,
            $.eff_clause,
            $.ret_clause,
            $.contract_form,
            $.body_clause,
            $._form,
          ),
        ),
        ")",
      ),

    params_clause: ($) =>
      seq(
        "(",
        alias("params", $.keyword_clause),
        repeat(choice($.param_decl, $._type)),
        ")",
      ),

    param_decl: ($) =>
      seq(
        "(",
        field("mode", $.ownership_mode),
        field("name", $.identifier),
        field("type", $._type),
        ")",
      ),

    ownership_mode: (_) => choice("val", "mv", "ref", "mut"),

    eff_clause: ($) =>
      seq(
        "(",
        alias("eff", $.keyword_clause),
        repeat($.capability),
        ")",
      ),

    capability: (_) =>
      choice(
        "pure",
        "alloc",
        "io",
        "fs",
        "net",
        "http",
        "db",
        "clock",
        "rand",
        "rng",
        "proc",
        "async",
        "smt",
        "dom",
        "ffi",
      ),

    ret_clause: ($) =>
      seq(
        "(",
        alias("ret", $.keyword_clause),
        field("type", $._type),
        ")",
      ),

    body_clause: ($) =>
      seq(
        "(",
        alias("body", $.keyword_clause),
        repeat($._form),
        ")",
      ),

    contract_form: ($) =>
      seq(
        "(",
        field(
          "keyword",
          alias(
            choice("req", "ens", "inv", "decreases", "assert", "lemma", "old"),
            $.keyword_contract,
          ),
        ),
        repeat($._form),
        ")",
      ),

    let_form: ($) =>
      seq(
        "(",
        field("keyword", alias(choice("let", "let_mut"), $.keyword_binding)),
        field("name", $.identifier),
        field("value", $._form),
        ")",
      ),

    set_form: ($) =>
      seq(
        "(",
        field("keyword", alias(choice("set", "set_field"), $.keyword_binding)),
        repeat1($._form),
        ")",
      ),

    host_call: ($) =>
      seq(
        "(",
        field("keyword", alias("host", $.keyword_host)),
        field("op", $.host_op),
        repeat($._form),
        ")",
      ),

    hole_expr: ($) =>
      seq(
        "(",
        alias("hole", $.keyword_hole),
        field("name", $.typed_hole),
        ")",
      ),

    list: ($) =>
      seq(
        "(",
        optional(seq(field("head", $._head_atom), repeat($._form))),
        ")",
      ),

    _head_atom: ($) =>
      choice(
        $.keyword_control,
        $.keyword_operator,
        $.qualified_identifier,
        $._atom,
      ),

    keyword_control: (_) =>
      choice(
        "if",
        "then",
        "elif",
        "else",
        "while",
        "for",
        "switch",
        "match",
        "case",
        "default",
        "break",
        "continue",
        "ret",
        "do",
        "arena_scope",
        "scope",
        "spawn",
        "join",
        "race",
        "select",
        "lambda",
        "closure",
        "fn_ref",
        "cap",
        "call",
        "call_fn",
      ),

    keyword_operator: (_) =>
      choice(
        "add",
        "sub",
        "mul",
        "div",
        "rem",
        "neg",
        "band",
        "bor",
        "bxor",
        "shl",
        "shr",
        "shr_u",
        "eq",
        "ne",
        "lt",
        "le",
        "gt",
        "ge",
        "and",
        "or",
        "not",
        "implies",
        "forall",
        "exists",
        "fadd",
        "fsub",
        "fmul",
        "fdiv",
        "fmin",
        "fmax",
        "fabs",
        "fneg",
        "fsqrt",
        "ffloor",
        "fceil",
        "ftrunc",
        "fnearest",
        "feq",
        "fne",
        "flt",
        "fle",
        "fgt",
        "fge",
        "i64_to_f64",
        "f64_to_i64",
        "f64_to_bits",
        "f64_from_bits",
        "alloc",
        "alloc_bytes",
        "len",
        "load",
        "store",
        "load_u8",
        "store_u8",
        "copy_bytes",
        "subslice_bytes",
        "subslice_buf",
        "new",
        "get",
        "make",
        "tag",
        "simd_xor_bytes",
        "simd_find_u8",
        "simd_add_i64",
        "simd_sub_i64",
        "simd_sum_i64",
        "simd_add_f64",
        "simd_mul_f64",
        "simd_dot_f64",
      ),

    _type: ($) =>
      choice(
        $.primitive_type,
        $.qualified_identifier,
        $.type_identifier,
        $.identifier,
      ),

    primitive_type: (_) =>
      choice("i64", "f64", "bool", "bytes", "buf", "unit"),

    _atom: ($) =>
      choice(
        $.boolean_literal,
        $.unit_literal,
        $.float_literal,
        $.int_literal,
        $.string_literal,
        $.typed_hole,
        $.primitive_type,
        $.qualified_identifier,
        $.host_op,
        $.wildcard,
        $.type_identifier,
        $.identifier,
      ),

    boolean_literal: (_) => choice("true", "false"),
    unit_literal: (_) => "unit",
    wildcard: (_) => "_",
    int_literal: (_) => token(seq(optional("-"), /[0-9]+/)),
    float_literal: (_) => token(seq(optional("-"), /[0-9]+\.[0-9]+/)),
    string_literal: (_) =>
      token(seq('"', repeat(choice(/[^"\\]/, seq("\\", /./))), '"')),
    typed_hole: (_) => token(seq("?", /[A-Za-z_][A-Za-z0-9_]*/)),
    module_path: (_) =>
      token(/[A-Za-z_][A-Za-z0-9_]*(\/[A-Za-z_][A-Za-z0-9_]*)*/),
    qualified_identifier: (_) =>
      token(
        seq(
          /[A-Za-z_][A-Za-z0-9_]*(\/[A-Za-z_][A-Za-z0-9_]*)*/,
          "::",
          /[A-Za-z_][A-Za-z0-9_]*/,
        ),
      ),
    host_op: (_) =>
      token(seq(/[a-z][a-z0-9_]*/, ".", /[a-z][a-z0-9_]*/)),
    type_identifier: (_) => token(/[A-Z][A-Za-z0-9_]*/),
    identifier: (_) => token(/[a-z_][A-Za-z0-9_]*/),
  },
});
