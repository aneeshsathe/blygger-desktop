section: Changed

- **Client access: each grant says when it ends in the studio's words.**
  From studio 0.84 an OAuth grant lasts while its client keeps renewing it
  and ends after 90 days without a renewal. Blyg › Client Access… and the
  web app's Client access now show a manual token's "expires" date, and an
  OAuth grant's "last renewed" and "ends if unused" dates, as the studio's
  own page does (`blyg_core::access_ai::Authorization::times`).
- **Browser sign-in: a grant is renewed until the blyg refuses it.** Burrow
  no longer treats the end an access token names as final: a grant an older
  studio approved can be renewed past its old 30-day end on studio 0.84,
  and each renewal moves the end to 90 days later. Renewals keep the
  `offline_access` permission (Burrow sends no narrower scope), which studio
  0.84 requires.
