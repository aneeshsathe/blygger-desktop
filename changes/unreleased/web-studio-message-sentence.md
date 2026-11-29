section: Fixed

- **Burrow web: a studio message in a toast reads as a sentence.** The
  studio writes its messages lowercase ("invalid url"), and Copies
  elsewhere spliced one straight in, so a toast read "Your blyg refused
  that address. invalid url" — or ended in a dangling space when the blyg
  said nothing. One helper capitalises them for every line of the page's
  text now (`crates/blyg-web/src/api.rs` `capitalised`,
  `syndication.rs` `sentence`).
