; Terrane (.trn) auto-indentation queries

[
  (module_form)
  (struct_form)
  (enum_form)
  (fn_type_form)
  (fn_form)
  (params_clause)
  (body_clause)
  (contract_form)
  (list)
] @indent.begin

")" @indent.end @indent.branch
(comment) @indent.ignore
