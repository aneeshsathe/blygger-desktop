section: Added

- **Writing: a warning before an edit moves a generated TK's label.** Your
  blyg keeps each generated scope's AI label by its place among the post's
  scopes (blygger-studio#226), so a scope typed in front of a generated
  one would publish your words labelled as generated and the model's
  without a label. The editor now says so above the text as soon as an edit
  would do it, naming the scopes, and suggests adding new scopes after the
  generated ones. It's a warning, never a dialog, and it stays quiet while
  the generated scopes keep their places (`app/tk_position.rs`,
  `blyg_core::tk_order`).
