section: Added

- **Blyg › Set Up Your Blyg…: the studio's setup walk-through, for your
  blyg's own settings.** The studio's seven steps in its words (You, Mode,
  Look, Home page, Reading, Writing and AI, Others), one at a time, then
  Review: each setting shows what it is now, and "was …" with **Keep it**
  once you change it. Nothing is written until Review; **Save and finish**
  (or **Skip setup and keep everything as it is**) writes it once, through
  the same settings write Site Settings uses, marking setup done as the
  studio does (`setup`, `setupSeenVersion`). After a save, **Discover
  Blygs** finds a few blygs to read, as the studio's Read step does.
  Burrow sets the title, your name, bio and links, the canonical address,
  the time zone, Mode, picker typing, highlighting generated text, accepting
  mentions and showing responses; each step names the rest as your studio's
  settings. It's not Burrow's own tour, which teaches Burrow
  (blygger-studio 0.83 `setup.tsx:40-480`; `crates/blyg-app/src/onboarding/blyg_setup.rs`,
  `crates/blyg-core/src/setup_walk.rs`).
- **What's new in your blyg's settings.** After a sync, a blyg whose setup
  was never done is offered the walk once a launch, and one whose studio has
  settings newer than the owner last saw (`setupSeenVersion`, the studio's
  `whats-new.ts` table) is offered a walk of only those steps, each new
  setting marked new, with **Walk through everything** beside it.
