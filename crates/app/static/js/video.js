"use strict";
// Video's inlezen voor een effect. Kan de lichttafel het zelf (ffmpeg), dan gaat
// het bestand daarheen. Anders speelt deze browser de video af, twee keer zo
// snel, en stuurt de verkleinde beelden.

const VIDEO_FPS = 25, VIDEO_SIDE = 64, VIDEO_MAX = 600 * VIDEO_FPS;
const VIDEO_EXT = /\.(mp4|m4v|mov|mkv|webm|avi|wmv|mpe?g|m2ts|mts|ts|ogv|3gp|flv|mxf|vob)$/i;
const isVideo = (f) => f.type.startsWith("video/") || VIDEO_EXT.test(f.name);

/** Zet een video in de show; geeft het antwoord van de lichttafel. */
async function sendVideo(file, name, progress) {
  progress("");
  const info = await fetch("/video").then((r) => r.json()).catch(() => ({}));
  if (info.ffmpeg) return fetch("/video?naam=" + name, { method: "POST", body: file });
  const v = await readVideo(file, (p) => progress(" " + Math.round(p * 100) + "%"));
  return fetch(`/video-beelden?naam=${name}&breedte=${v.width}&hoogte=${v.height}`, { method: "POST", body: new Blob(v.frames) });
}

/** Speelt de video onzichtbaar af en bewaart elk beeld klein. */
async function readVideo(file, progress) {
  const v = document.createElement("video");
  v.muted = true; v.playsInline = true; v.preload = "auto";
  const url = URL.createObjectURL(file);
  let hide, guard;
  try {
    await new Promise((ok, no) => {
      const bad = () => no(new Error(tx("deze video is hier niet te openen. Maak er een MP4 (H.264) van, of zet het programma ffmpeg op de lichttafel")));
      v.onloadeddata = ok; v.onerror = bad; setTimeout(bad, 20000);
      v.src = url;
    });
    const k = Math.min(1, VIDEO_SIDE / Math.max(v.videoWidth, v.videoHeight));
    const width = Math.max(1, Math.round(v.videoWidth * k)), height = Math.max(1, Math.round(v.videoHeight * k));
    if (!v.videoWidth) throw new Error(tx("er zit geen beeld in dit bestand"));
    const c = document.createElement("canvas"); c.width = width; c.height = height;
    const g = c.getContext("2d", { willReadFrequently: true });
    g.imageSmoothingQuality = "high";
    const frames = [];
    const grab = (time) => {
      const n = Math.min(VIDEO_MAX, Math.floor(time * VIDEO_FPS + 0.01) + 1);
      if (n <= frames.length) return;
      g.drawImage(v, 0, 0, width, height);
      const d = g.getImageData(0, 0, width, height).data, rgb = new Uint8Array(width * height * 3);
      for (let i = 0, o = 0; i < d.length; i += 4) { rgb[o++] = d[i]; rgb[o++] = d[i + 1]; rgb[o++] = d[i + 2]; }
      // Een overgeslagen beeld: het vorige blijft zo lang staan.
      while (frames.length < n - 1) frames.push(frames.length ? frames[frames.length - 1] : rgb);
      frames.push(rgb);
    };
    grab(0);
    v.playbackRate = 2;
    await new Promise((ok, no) => {
      const stuck = () => no(new Error(tx("het inlezen van de video stopte halverwege")));
      let seen = performance.now(), at = -1;
      const next = (_, m) => {
        grab(m && m.mediaTime !== undefined ? m.mediaTime : v.currentTime);
        if (frames.length >= VIDEO_MAX) return ok();
        progress(Number.isFinite(v.duration) ? Math.min(1, v.currentTime / Math.min(v.duration, VIDEO_MAX / VIDEO_FPS)) : 0);
        ask();
      };
      const ask = () => (v.requestVideoFrameCallback ? v.requestVideoFrameCallback(next) : requestAnimationFrame(next));
      // Een venster op de achtergrond krijgt geen beelden: dan even wachten.
      hide = () => { seen = performance.now(); if (document.hidden) v.pause(); else v.play().catch(stuck); };
      document.addEventListener("visibilitychange", hide);
      guard = setInterval(() => {
        if (v.currentTime !== at || document.hidden) { at = v.currentTime; seen = performance.now(); } else if (performance.now() - seen > 15000) stuck();
      }, 1000);
      v.onended = () => ok(); v.onerror = stuck;
      ask();
      v.play().catch(stuck);
    });
    return { width, height, frames };
  } finally {
    clearInterval(guard);
    if (hide) document.removeEventListener("visibilitychange", hide);
    v.onerror = null; v.pause(); v.removeAttribute("src"); URL.revokeObjectURL(url);
  }
}
