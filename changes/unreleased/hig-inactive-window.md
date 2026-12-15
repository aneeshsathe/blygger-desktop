section: Changed

- **Windows: a window behind another looks inactive.** When the main window,
  About or the capture panel isn't in front, it draws in a quieter version of
  its theme. The selected row and the sidebar's accent marks are greyed, with
  their lightness kept, and the title-bar ink is muted (Paper's title is
  already its muted grey and stays as it is). Links keep their colour.
  Bringing the window to the front restores its colours, and text still
  reads in every built-in theme and in themes of your own. With Increase
  Contrast on, the quieter version still meets its higher contrast
  (`crates/blyg-app/src/theme_inactive.rs`, `docs/THEMES.md`; HIG plan
  03:M-G).
