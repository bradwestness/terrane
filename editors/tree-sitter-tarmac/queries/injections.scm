; Inject host HTML markup into Tarmac template content chunks (Neovim / Helix / Zed).
; Combined injection preserves HTML tag balance across `@if`, `@each`, `@slot`, and `{{ expr }}`.

((content) @injection.content
  (#set! injection.language "html")
  (#set! injection.combined))
