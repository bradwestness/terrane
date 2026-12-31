; Tarmac (.trn.*) auto-indentation queries

[
  (slot_block)
  (if_block)
  (else_clause)
  (empty_clause)
  (each_block)
  (params_directive)
] @indent.begin

[
  "@endslot"
  "@endif"
  "@endeach"
  ")"
] @indent.end @indent.branch

[
  "@else"
  "@empty"
] @indent.branch
