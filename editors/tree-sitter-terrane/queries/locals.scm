; Terrane (.trn) lexical scope & definition queries

(module_form) @local.scope
(fn_form) @local.scope
(body_clause) @local.scope

(fn_form name: (identifier) @local.definition.function)
(const_form name: (identifier) @local.definition.constant)
(struct_form name: (type_identifier) @local.definition.type)
(enum_form name: (type_identifier) @local.definition.type)
(fn_type_form name: (type_identifier) @local.definition.type)
(param_decl name: (identifier) @local.definition.parameter)
(let_form name: (identifier) @local.definition.var)

(identifier) @local.reference
