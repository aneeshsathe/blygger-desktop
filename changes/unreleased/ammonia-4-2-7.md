section: Security

- **ammonia 4.2.7** (RUSTSEC-2026-0716: a `set` tag's `href` inside MathML
  could carry a `javascript:` link). Burrow's sanitizer allows neither tag,
  so it wasn't open to it; the update keeps `cargo deny` clean.
