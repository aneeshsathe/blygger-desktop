section: Changed

- **Preview: renders as studio 0.85 and 0.86 do (markdown-it 15.2.1,
  linkify-it 6.1.2).** A web address inside `^…^` stops at the closing
  `^`; a `>` indented four or more spaces continues the paragraph above
  it; the line after a link definition is a paragraph unless a block that
  may interrupt one starts there; `===` or `-` under a definition ends it;
  a backslash before a newline in a link address is no escape; and a `.`
  before `)` ends a linked address. `docs/RENDER.md` has the details.
