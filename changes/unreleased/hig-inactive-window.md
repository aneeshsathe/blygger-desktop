section: Changed

- **Windows: a window behind another looks inactive.** When the main window,
  About or the capture panel isn't in front, it draws in a quieter version of
  its theme: the selected row is greyed toward the sidebar, links and other
  accent marks lose most of their colour, and the title is muted. Bringing the
  window to the front restores its colours. Text still meets the contrast
  floor in every built-in theme (`crates/blyg-app/src/theme_inactive.rs`;
  HIG plan 03:M-G).
