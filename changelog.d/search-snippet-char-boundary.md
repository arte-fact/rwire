### Fixed: `SearchIndex::search` no longer panics on non-ASCII text

- The result snippet was cut at byte offsets, so a match next to a multi-byte
  character panicked ("byte index 5 is not a char boundary; it is inside
  'é'"): any accented page could take a search down. The window around the
  match is now snapped to char boundaries, and the word-boundary step skips
  the whole width of the space it found (a no-break space is two bytes).
- The match is found in the lowercased content and its offset is now mapped
  back to the original content before cutting: lowercasing can change byte
  lengths (`İ` becomes two characters), which shifted or broke the snippet.
- Regression tests: the accented probe, every four-character query over an
  accented page, a lowercasing that grows the text, a no-break space before
  the snippet.
