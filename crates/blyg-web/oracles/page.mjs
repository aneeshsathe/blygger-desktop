// www/net.js as a page loads it, in Node. net.js reads `location` and calls
// `fetch` (and, on a live start, `localStorage`) while it loads, so those are
// stubbed before each import. Each `open(pathname)` imports a fresh copy of
// the module (a query string makes it a new module), so a page at another
// address gets its own MOUNT. Nothing here leaves the process: `fetch`
// records the URL it was handed and answers an empty 200.

export const ORIGIN = 'https://blyg.example.com';
const NET = new URL('../www/net.js', import.meta.url).href;

/** Every URL net.js handed `fetch`, as it handed it, oldest first. */
const handed = [];

function stub(name, value) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}

stub('fetch', async (url) => {
  handed.push(String(url));
  return { status: 200, text: async () => '', headers: new Headers() };
});
stub('localStorage', { getItem: () => '1', setItem() {}, removeItem() {} });

const pages = new Map();
let loads = 0;

/** net.js loaded by a page at `https://blyg.example.com` + `pathname`. */
export function open(pathname) {
  let page = pages.get(pathname);
  if (!page) {
    stub('location', { origin: ORIGIN, protocol: 'https:', pathname, href: ORIGIN + pathname });
    page = import(`${NET}?page=${loads++}`).then((net) => ({ net, href: ORIGIN + pathname }));
    pages.set(pathname, page);
  }
  return page;
}

/** The URLs handed to `fetch` while `run` ran. */
export async function fetchesDuring(run) {
  const from = handed.length;
  await run();
  return handed.slice(from);
}
