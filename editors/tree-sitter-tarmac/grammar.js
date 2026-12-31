/// <reference types="tree-sitter-cli/dsl" />
// @ts-check
// Tree-sitter grammar for Terrane Tarmac compile-time verified view templates
// (.trn.html, .trn.xml, .trn.rss, .trn.atom, .trn.svg, .trn.txt, .trn.md, .trn.json).
// Host document markup (HTML/XML/SVG/Markdown/JSON) is captured as `content` nodes
// and highlighted via `queries/injections.scm`.

module.exports = grammar({
  name: "tarmac",

  extras: ($) => [/[ \t\r\n]/],

  rules: {
    template: ($) => repeat($._node),

    _node: ($) =>
      choice(
        $.params_directive,
        $.extends_directive,
        $.include_directive,
        $.component_block,
        $.yield_directive,
        $.slot_block,
        $.if_block,
        $.each_block,
        $.raw_directive,
        $.error_directive,
        $.invalid_directive,
        $.checked_directive,
        $.selected_directive,
        $.json_directive,
        $.asset_directive,
        $.svg_directive,
        $.wasm_directive,
        $.theme_directive,
        $.interpolation,
        $.content,
      ),

    params_directive: ($) =>
      choice(
        seq(
          "<!--",
          field("keyword", alias("@params", $.directive_keyword)),
          optional(seq($.param_decl, repeat(seq(",", $.param_decl)), optional(","))),
          "-->",
        ),
        seq(
          field("keyword", alias("@params", $.directive_keyword)),
          "(",
          optional(seq($.param_decl, repeat(seq(",", $.param_decl)), optional(","))),
          ")",
        ),
      ),

    param_decl: ($) =>
      seq(
        field("name", $.identifier),
        ":",
        field("type", $.param_type),
      ),

    param_type: (_) =>
      choice(
        "bytes",
        "raw",
        "slice",
        "bool",
        "int",
        "i64",
        "str",
        "string",
        "FormErrors",
        token(/[A-Z][A-Za-z0-9_]*(\[\])?/),
      ),

    extends_directive: ($) =>
      seq(
        field("keyword", alias("@extends", $.directive_keyword)),
        "(",
        field("path", $.string_literal),
        ")",
      ),

    include_directive: ($) =>
      seq(
        field("keyword", alias("@include", $.directive_keyword)),
        "(",
        field("path", $.string_literal),
        repeat(seq(",", $.prop_arg)),
        ")",
      ),

    component_block: ($) =>
      seq(
        field("keyword", alias("@component", $.directive_keyword)),
        "(",
        field("path", $.string_literal),
        repeat(seq(",", $.prop_arg)),
        ")",
        repeat($._node),
        field("end_keyword", alias("@endcomponent", $.directive_keyword)),
      ),

    prop_arg: ($) =>
      seq(
        field("key", $.identifier),
        "=",
        field("value", $._expr),
      ),

    yield_directive: ($) =>
      seq(
        field("keyword", alias("@yield", $.directive_keyword)),
        "(",
        field("slot", $.string_literal),
        optional(seq(",", field("default", $.string_literal))),
        ")",
      ),

    slot_block: ($) =>
      seq(
        field("keyword", alias("@slot", $.directive_keyword)),
        "(",
        field("name", $.string_literal),
        ")",
        repeat($._node),
        field("end_keyword", alias("@endslot", $.directive_keyword)),
      ),

    if_block: ($) =>
      seq(
        field("keyword", alias("@if", $.directive_control)),
        "(",
        field("condition", $._expr),
        ")",
        repeat($._node),
        repeat($.elseif_clause),
        optional($.else_clause),
        field("end_keyword", alias("@endif", $.directive_control)),
      ),

    elseif_clause: ($) =>
      seq(
        field("keyword", alias("@elseif", $.directive_control)),
        "(",
        field("condition", $._expr),
        ")",
        repeat($._node),
      ),

    else_clause: ($) =>
      seq(
        field("keyword", alias("@else", $.directive_control)),
        repeat($._node),
      ),

    empty_clause: ($) =>
      seq(
        field("keyword", alias("@empty", $.directive_control)),
        repeat($._node),
      ),

    each_block: ($) =>
      seq(
        field("keyword", alias("@each", $.directive_control)),
        "(",
        field("item", $.identifier),
        alias("in", $.keyword_in),
        field("collection", $._expr),
        ")",
        repeat($._node),
        optional($.empty_clause),
        field("end_keyword", alias("@endeach", $.directive_control)),
      ),

    raw_directive: ($) =>
      seq(
        field("keyword", alias("@raw", $.directive_builtin)),
        "(",
        field("value", $._expr),
        ")",
      ),

    error_directive: ($) =>
      seq(
        field("keyword", alias("@error", $.directive_builtin)),
        "(",
        field("errors", $.identifier),
        ",",
        field("field", $.string_literal),
        ")",
      ),

    invalid_directive: ($) =>
      seq(
        field("keyword", alias("@invalid", $.directive_builtin)),
        "(",
        field("errors", $.identifier),
        ",",
        field("field", $.string_literal),
        ")",
      ),

    checked_directive: ($) =>
      seq(
        field("keyword", alias("@checked", $.directive_builtin)),
        "(",
        field("condition", $._expr),
        ")",
      ),

    selected_directive: ($) =>
      seq(
        field("keyword", alias("@selected", $.directive_builtin)),
        "(",
        field("condition", $._expr),
        ")",
      ),

    json_directive: ($) =>
      seq(
        field("keyword", alias("@json", $.directive_builtin)),
        "(",
        field("value", $._expr),
        ")",
      ),

    asset_directive: ($) =>
      seq(
        field("keyword", alias("@asset", $.directive_builtin)),
        "(",
        field("path", $.string_literal),
        ")",
      ),

    svg_directive: ($) =>
      seq(
        field("keyword", alias("@svg", $.directive_builtin)),
        "(",
        field("path", $.string_literal),
        ")",
      ),

    wasm_directive: ($) =>
      seq(
        field("keyword", alias("@wasm", $.directive_builtin)),
        "(",
        field("path", $.string_literal),
        repeat(seq(",", $.wasm_option)),
        ")",
      ),

    wasm_option: ($) =>
      seq(
        field("key", $.identifier),
        "=",
        field("value", $.string_literal),
      ),

    theme_directive: ($) =>
      seq(
        field("keyword", alias("@theme", $.directive_builtin)),
        "(",
        optional(
          seq(
            field("key", $.string_literal),
            optional(
              seq(
                ",",
                field("light", $.string_literal),
                ",",
                field("dark", $.string_literal),
              ),
            ),
          ),
        ),
        ")",
      ),

    interpolation: ($) =>
      seq(
        alias("{{", $.interpolation_open),
        field("expression", $._expr),
        alias("}}", $.interpolation_close),
      ),

    _expr: ($) =>
      choice(
        $.binary_expr,
        $.unary_expr,
        $.call_expr,
        $.member_expr,
        $.boolean_literal,
        $.int_literal,
        $.string_literal,
        $.identifier,
      ),

    binary_expr: ($) =>
      choice(
        prec.left(1, seq($._expr, field("operator", alias("||", $.operator)), $._expr)),
        prec.left(2, seq($._expr, field("operator", alias("&&", $.operator)), $._expr)),
        prec.left(
          3,
          seq(
            $._expr,
            field("operator", alias(choice("==", "!=", "<=", ">=", "<", ">"), $.operator)),
            $._expr,
          ),
        ),
      ),

    unary_expr: ($) =>
      prec(
        4,
        seq(
          field("operator", alias("!", $.operator)),
          field("operand", $._expr),
        ),
      ),

    call_expr: ($) =>
      prec(
        5,
        seq(
          field("function", alias("len", $.directive_builtin)),
          "(",
          field("arg", choice($.member_expr, $.identifier)),
          ")",
        ),
      ),

    member_expr: ($) =>
      prec.left(
        5,
        seq(
          field("object", choice($.member_expr, $.identifier)),
          ".",
          field("property", $.identifier),
        ),
      ),

    boolean_literal: (_) => choice("true", "false"),
    int_literal: (_) => token(seq(optional("-"), /[0-9]+/)),
    string_literal: (_) =>
      token(
        choice(
          seq("'", repeat(choice(/[^'\\]/, seq("\\", /./))), "'"),
          seq('"', repeat(choice(/[^"\\]/, seq("\\", /./))), '"'),
        ),
      ),
    identifier: (_) => token(/[A-Za-z_][A-Za-z0-9_]*/),

    // Host markup chunk (injected as HTML/XML/SVG/etc. via queries/injections.scm).
    content: (_) =>
      token(
        prec(
          -1,
          repeat1(
            choice(
              /[^@{<]+/,
              /<(?!!--\s*@params\b)/,
              /@(?!(?:params|extends|include|component|endcomponent|yield|slot|endslot|if|elseif|else|endif|each|endeach|raw|error|invalid|checked|selected|json|asset|svg|wasm|theme)\b)/,
              /\{[^{]/,
            ),
          ),
        ),
      ),
  },
});
