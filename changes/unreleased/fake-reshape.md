section: Development

- **Sample backend: each feature's answers live in its own file.** The
  sample backend's `Backend` methods are inherent methods in
  `crates/blyg-app/src/fake/<feature>.rs`, beside its sample data
  (`fake/<feature>_seed.rs`), and `crates/blyg-app/build_forwarding.rs`
  writes `impl Backend for FakeBackend` from the trait. A required method
  with no answer fails the build, naming it. A new `Backend` method no
  longer touches `fake.rs`.
- **Check: sample HTML is what a blyg would serve.** `fake/sample_html_tests.rs`
  walks every sample reading row, the Background lens and the pinned
  versions, and fails on a raw `[[`, `![[` or `[[+` outside code.
