section: Added

- **Preview and Stream: studio 0.78's formatting.** The preview renders
  `x^2^` as a superscript, `H~2~O` as a subscript (no spaces inside, so a
  stray `~5` stays as typed) and `==this==` highlighted; a list item that
  starts `[ ] ` or `[x] ` shows ☐ or ☑; and `![alt](url){width=33%}`,
  `{width=400}` or `{height=200}` right after an image sizes it (anything
  else in the braces stays text). The Stream highlights marked text, hangs
  a task's box where the bullet goes, names an image's size in its
  placeholder, and draws superscripts and subscripts in Unicode's raised
  and lowered letters where every character has one (`x²`, `H₂O`), as
  written otherwise. Byte-identical to blygger-studio 0.78.2 on all 338
  parity cases (`crates/blyg-render`, `docs/RENDER.md`).
- **Links: an AI-disclosed post keeps its heading.** A `[[id]]` link to a
  post whose generated block opens with a heading shows that heading, as
  the studio does since 0.78, instead of a quoted excerpt.
