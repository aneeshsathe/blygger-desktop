// --- web 0.78 --- Images made smaller before they're sent (studio 0.78,
// `image-shrink.ts`): a photo straight off a phone is often over the
// blyg's 5 MB limit and far wider than any page shows.
//
// An image is resized only when its longest side is over 2400 px or the
// file is over 5 MB, and only JPEG, PNG and WebP: a GIF (it may move) and
// an SVG (it has no pixels) go as they are. JPEG and WebP are encoded at
// 0.85; PNG stays lossless, and a PNG still over the limit is tried as
// WebP at 0.9. An encoding counts only when the browser made the type it
// was asked for. Of what was tried, the smallest is kept, and only if it
// is smaller than the file chosen: a resize never makes an upload larger.
// Used for post images and the avatar (www/writing.js).
//
// Pure where it can be: `shrinkPlan`, `renamed` and `chooseResult` decide;
// `shrinkImage` runs them over a codec it is handed, so the oracle
// (oracles/image-shrink.oracle.mjs) can judge them with a codec model, and
// the page hands it the browser's canvas (`browserCodec`).

export const MAX_EDGE = 2400;
export const UPLOAD_LIMIT = 5 * 1024 * 1024;
export const RESIZABLE = ['image/jpeg', 'image/png', 'image/webp'];
const QUALITY = 0.85;
const PNG_FALLBACK = { type: 'image/webp', quality: 0.9 };
const EXT = { 'image/jpeg': 'jpg', 'image/png': 'png', 'image/webp': 'webp' };

/** What to encode a `type` image of `width`×`height` and `size` bytes as,
    or null to send it as it is. */
export function shrinkPlan({ type, size, width, height }) {
  if (!RESIZABLE.includes(type) || !(width > 0) || !(height > 0)) return null;
  const scale = Math.min(1, MAX_EDGE / Math.max(width, height));
  if (scale === 1 && size <= UPLOAD_LIMIT) return null;
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
    type,
    quality: type === 'image/png' ? undefined : QUALITY,
  };
}

/** `name` with the extension `type` has (`photo.HEIC` → `photo.jpg`). */
export function renamed(name, type) {
  const ext = EXT[type];
  if (!ext) return name;
  const base = String(name || 'image').replace(/\.[^./\\]*$/, '');
  return `${base || 'image'}.${ext}`;
}

/** Of the encodings `tried`, the one to send instead of `file`: the
    smallest, if it is smaller than `file`; else null (send `file`). */
export function chooseResult(file, tried) {
  let best = null;
  for (const t of tried) if (t && (best === null || t.size < best.size)) best = t;
  return best !== null && best.size < file.size ? best : null;
}

/** `file` as it should be sent: itself, or a smaller encoding of it.
    `codec.decode(file)` gives `{width, height, image}`; `codec.encode(image,
    width, height, type, quality)` a Blob or null. `wrap(blob, name)` makes
    the result (a File, in the page). Never throws for a file it can't
    read: that one is sent as it is. */
export async function shrinkImage(file, codec, wrap = (blob, name) => new File([blob], name, { type: blob.type })) {
  if (!RESIZABLE.includes(file.type)) return file;
  let decoded;
  try {
    decoded = await codec.decode(file);
  } catch {
    return file;
  }
  const plan = shrinkPlan({ type: file.type, size: file.size, width: decoded.width, height: decoded.height });
  if (!plan) return file;
  const tried = [];
  const attempt = async (type, quality) => {
    try {
      const blob = await codec.encode(decoded.image, plan.width, plan.height, type, quality);
      if (blob && blob.type === type) tried.push(blob);
      return blob && blob.type === type ? blob : null;
    } catch {
      return null;
    }
  };
  const first = await attempt(plan.type, plan.quality);
  if (plan.type === 'image/png' && (first === null || first.size > UPLOAD_LIMIT)) {
    await attempt(PNG_FALLBACK.type, PNG_FALLBACK.quality);
  }
  const best = chooseResult(file, tried);
  return best === null ? file : wrap(best, renamed(file.name, best.type));
}

/** The browser's codec: decode with `createImageBitmap`, encode on a
    canvas (an OffscreenCanvas where there is one). */
export function browserCodec() {
  return {
    async decode(file) {
      const image = await createImageBitmap(file);
      return { width: image.width, height: image.height, image };
    },
    async encode(image, width, height, type, quality) {
      if (typeof OffscreenCanvas !== 'undefined') {
        const c = new OffscreenCanvas(width, height);
        c.getContext('2d').drawImage(image, 0, 0, width, height);
        return c.convertToBlob({ type, quality });
      }
      const c = document.createElement('canvas');
      c.width = width;
      c.height = height;
      c.getContext('2d').drawImage(image, 0, 0, width, height);
      return new Promise((done) => c.toBlob(done, type, quality));
    },
  };
}
