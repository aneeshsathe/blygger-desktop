section: Fixed

- **Reading: lists in the studio's order.** Chronological lists, Raw and the
  posts that answer one of yours now order as blygger-studio 0.78 does
  (`reading-data.ts`): someone else's post at the earlier of its date and
  when your blyg saw it, to the whole second; dated alike, a blyg's post
  before your own, then by subscription and post id, ascending (Burrow
  broke such ties the other way). `blyg_core::order`.
- **Reading: your posts take their place when you publish them.** Your own
  post is placed by when it was last published, in Chronological and in the
  pace-layered Feed, not by when its draft was made, and an edit you haven't
  published doesn't move it (`own::published_at`).
- **Feed: a blyg's new post enters at its publishing.** In the
  pace-layered Feed, a first version from a blyg whose changelog Burrow
  hasn't fetched entered when its draft was made; it now enters when it was
  published, as the studio's changelog says (`pace::RowFacts`).
- **Reading: nothing floats.** A post edited since you read it keeps its
  place in every list (hoppers, Private, Mentions, the smart feeds); its dot
  and "edited" badge say it changed, as in the studio. Private follows the
  Feed's order (pace-layered or chronological), as Mentions already did.
- **Titles: pasted generated text names a post.** A heading that opens a
  `[TK]impyrt=…[/TK]` scope (pasted generated text, and the form a fork of
  a generated post comes back in) is the post's title and `[[id]]` label,
  as a model's output already was, and its words count toward the length.
