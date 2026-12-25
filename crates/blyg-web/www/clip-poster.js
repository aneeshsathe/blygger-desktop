// --- video clips --- A clip's poster, picked in the browser at upload, by
// the studio's rule (blygger-studio 0.83 `src/ui/poster-frame.ts`, ported):
// a player that hasn't played shows the clip's first frame, and phone clips
// often open on black or a blur, so this looks a little way in. It draws a
// few interior frames, keeps the one with the most going on (the widest
// spread of brightness on a coarse grid, which a black, white or flat frame
// lacks), and makes it a JPEG of at most 256 KB.
//
// Best effort: any failure (a codec this browser can't decode, a seek that
// never lands, a canvas it won't encode) gives null, and the clip goes up
// without a poster. Whether one goes is Burrow's Rust (`w_clip_poster_ok`).
// Loaded by writing.js when a clip is first attached.

/** Where to look, as shares of the clip's length. */
const SHARES = [0.1, 0.25, 0.5];
/** The poster's longest side, in pixels: player size, not the clip's. */
const MAX_SIDE = 960;
const STEP_MS = 8000;
const POSTER_MAX_BYTES = 256 * 1024;

/** Spread of brightness over a coarse grid: 0 for a flat frame, higher for one with detail. */
export function frameDetail(pixels) {
  const n = pixels.length / 4;
  if (!n) return 0;
  const luma = (i) => 0.2126 * pixels[i * 4] + 0.7152 * pixels[i * 4 + 1] + 0.0722 * pixels[i * 4 + 2];
  // Two passes: the one-pass form leaves rounding noise on a flat frame.
  let sum = 0;
  for (let i = 0; i < n; i++) sum += luma(i);
  const mean = sum / n;
  let squares = 0;
  for (let i = 0; i < n; i++) squares += (luma(i) - mean) ** 2;
  return Math.sqrt(squares / n);
}

function once(target, event) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => done(new Error(`${event} timed out`)), STEP_MS);
    const ok = () => done();
    const fail = () => done(new Error('the clip could not be decoded'));
    function done(error) {
      clearTimeout(timer);
      target.removeEventListener(event, ok);
      target.removeEventListener('error', fail);
      if (error) reject(error); else resolve();
    }
    target.addEventListener(event, ok, { once: true });
    target.addEventListener('error', fail, { once: true });
  });
}

function encode(canvas, quality) {
  return new Promise((resolve) => canvas.toBlob(resolve, 'image/jpeg', quality));
}

/** The poster for `clip` (a File), as a JPEG Blob, or null. */
export async function pickPoster(clip) {
  const url = URL.createObjectURL(clip);
  const video = document.createElement('video');
  video.muted = true;
  video.playsInline = true;
  video.preload = 'auto';
  try {
    const loaded = once(video, 'loadeddata');
    video.src = url;
    // iPad and iPhone Safari load no frame of a video that hasn't played,
    // whatever preload says. A muted inline video may play without a tap,
    // so start one to load the first frame, and pause before taking stills.
    const playing = video.play().catch(() => undefined);
    await loaded;
    await playing;
    video.pause();
    const { videoWidth: w, videoHeight: h } = video;
    if (!w || !h) return null;
    const duration = Number.isFinite(video.duration) && video.duration > 0 ? video.duration : 0;
    const times = duration ? SHARES.map((share) => share * duration) : [0.5, 1, 2];
    const scale = Math.min(1, MAX_SIDE / Math.max(w, h));
    const canvas = document.createElement('canvas');
    canvas.width = Math.round(w * scale);
    canvas.height = Math.round(h * scale);
    const grid = document.createElement('canvas');
    grid.width = grid.height = 32;
    const draw = canvas.getContext('2d'), sample = grid.getContext('2d', { willReadFrequently: true });
    if (!draw || !sample) return null;
    let best = null;
    for (const time of times) {
      const seeked = once(video, 'seeked');
      video.currentTime = Math.min(time, Math.max(0, duration - 0.05) || time);
      await seeked;
      sample.drawImage(video, 0, 0, 32, 32);
      const score = frameDetail(sample.getImageData(0, 0, 32, 32).data);
      if (!best || score > best.score) best = { score, time: video.currentTime };
    }
    if (!best) return null;
    if (Math.abs(video.currentTime - best.time) > 0.001) {
      const seeked = once(video, 'seeked');
      video.currentTime = best.time;
      await seeked;
    }
    draw.drawImage(video, 0, 0, canvas.width, canvas.height);
    for (const quality of [0.82, 0.65, 0.5]) {
      const blob = await encode(canvas, quality);
      if (blob && blob.size <= POSTER_MAX_BYTES) return blob;
    }
    return null;
  } catch {
    return null;
  } finally {
    video.removeAttribute('src');
    video.load();
    URL.revokeObjectURL(url);
  }
}
