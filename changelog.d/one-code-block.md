### Changed: one code block; readable accent text and status badges; ordered text inks

- `Code::block` renders the same card as a Markdown fenced block: the language, a copy
  button and syntax highlighting. The highlighter and the card move from rwire-markdown to
  rwire-components (`highlight_code`, `highlight_code_with`, `highlight_lines`,
  `CodeLabels`); rwire-markdown re-exports them, so its API is unchanged and it now depends
  on rwire-components. Removed: `Code::compute_block_tokens` and
  `Code::compute_block_code_tokens` (the block has no token list of its own any more).
