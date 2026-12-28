# GitHub Linguist Registration Pack (`editors/linguist/`)

This directory holds everything needed to submit an upstream PR to
[`github-linguist/linguist`](https://github.com/github-linguist/linguist) registering **Terrane**
(`.trn`) syntax highlighting on GitHub:

- `languages.terrane.yml` — Language metadata entry for `lib/linguist/languages.yml` (Terrane amber-gold `#c88a2e`, `tm_scope: source.terrane`).
- TextMate grammar: [`editors/terrane-vscode/syntaxes/terrane.tmLanguage.json`](../terrane-vscode/syntaxes/terrane.tmLanguage.json) (MIT / Apache-2.0 dual-licensed).
- Canonical `.trn` language samples:
  - [`examples/snippets/.trn/transfer_guard.trn`](../../examples/snippets/.trn/transfer_guard.trn)
  - [`examples/snippets/.trn/order_fsm.trn`](../../examples/snippets/.trn/order_fsm.trn)

## PR Diff-Collapse Convention (`.gitattributes`)

Terrane's standard `.gitattributes` marks checked-in agent implementations as generated so GitHub PR
reviews highlight human-authored `.trn.v.md` specifications first while still syntax-highlighting
`.trn` files when expanded:

```gitattributes
**/.trn/**/*.trn linguist-generated=true
**/.trn/**/*.wasm binary linguist-generated=true
```

## Upstream Submission Checklist (`github-linguist/linguist`)

1. Verify GitHub search usage meets `github-linguist`'s public repository threshold for new languages (`CONTRIBUTING.md` in `github-linguist/linguist`).
2. Add the `Terrane:` stanza from `languages.terrane.yml` to `lib/linguist/languages.yml`.
3. Add `https://github.com/bradwestness/terrane` (`editors/terrane-vscode/syntaxes/terrane.tmLanguage.json`) to `grammars.yml`.
4. Copy `examples/snippets/.trn/transfer_guard.trn` and `examples/snippets/.trn/order_fsm.trn` into `samples/Terrane/`.
5. Run `bundle exec rake samples && bundle exec rake test` in the Linguist fork and open the upstream PR.
