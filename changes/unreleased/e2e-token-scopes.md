section: Development

- **The e2e suite tests pruning again.** Its token asked a studio for five
  permissions and never gained `owner:private`, so against a studio 0.73 or
  newer every list removal was withheld and every assertion about a row going
  away passed without testing anything. It asks for six now, down a ladder for
  older studios — six, then without `owner:private` (before studio 0.73), then
  without `reading:state` (before 0.39) — the way `oauth::Discovery::scope`
  keeps only what a blyg's `scopes_supported` lists
  (`scripts/e2e-wrangler.sh`).
