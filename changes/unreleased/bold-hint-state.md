section: Removed

- **State: the Windows bold-key hint's flag.** 0.36.0 removed the hint;
  `state.json`'s `bold_key_hint_shown` went with it now. A state file that
  holds it still loads (unknown fields are skipped), and the next save
  leaves it out.
