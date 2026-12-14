section: Fixed

- **Reduce Motion: nothing moves, resizes or repeats.** With Reduce Motion
  on (System Settings › Accessibility › Display, or `BLYGGER_REDUCE_MOTION=1`),
  the syncing dot, an AI job's dot and the tour's ring hold still instead of
  breathing; the status bar flashes its over-limit colour instead of
  shaking; toasts, quick capture, the Publish, Site, Reading and extension
  sheets, the reading slots and a profile fade in where they rest instead of
  sliding; and the notes pane and the browser pane open at their width and
  fade. With it off, nothing changes. Windows reads no system setting yet,
  so there only the variable turns it on (`crates/blyg-app/src/delight.rs`,
  `motion`).
