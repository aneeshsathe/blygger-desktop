section: Changed

- **Reading: video clips play.** A clip in a post (studio 0.81 and later)
  is a player in the Reader, in a post quoted from another blyg, and in
  your own preview, instead of a "▶ Video" link: it has its controls, loads
  only its size and first frame until you press play, and never starts,
  loops or mutes itself. The Reading page loads clips over https only, from
  the hosts its images already come from; a clip with no https address
  shows its fallback link instead of an empty box. The web app's reader
  does the same. The demo scene `rd-clip` opens a post with one.
