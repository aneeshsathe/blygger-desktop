section: Fixed

- **Saved keeps syncing on studio 0.73 and newer, and never says it synced
  something it kept here.** Burrow held back the removals a blyg's lists would
  make for two different reasons — the studio speaks an API contract Burrow
  doesn't know, or the sign-in hasn't got the permission the blyg keeps private
  posts behind — and told them apart nowhere. So a sign-in made before studio
  0.73 was treated as a blyg from the future: Saved stopped sending the blyg
  anything, said "Changed here · kept on this computer until Burrow is updated"
  (an update would not have helped), and, where a queued change drained without
  being sent, said "Synced with your blyg." about a change that never left the
  computer.

  The two reasons are now one decision that carries which it is (`api::Held`),
  so each surface says the true thing. Saved is *sent* on any contract Burrow
  knows, whether or not the sign-in can see every entry: the contract has `PUT
  /api/shelf` keep the entries a sign-in cannot see in their places, so a
  replace from such a sign-in can't drop another device's private entry. And
  Saved never reads "Synced with your blyg." while the list here isn't the one
  the blyg agreed.
