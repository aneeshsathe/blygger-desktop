section: Security

- **Web app: requests stay on your blyg's owner API.** The check every
  request passes through (`crates/blyg-web/www/net.js`, `apiPath`) now
  refuses paths that a browser would have resolved to somewhere else on
  the same site, with your Studio session attached. Nothing Burrow builds
  itself made such a path; the check no longer relies on that.
- **An id made only of dots is never sent.** A request naming such an id
  would have reached a different address than the one it named. The
  desktop app now refuses it with an error before anything is sent, and
  the web app's check refuses its path. Ids your blyg mints never look
  like that.
