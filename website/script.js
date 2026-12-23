"use strict";
{
  const all = (q) => document.querySelectorAll(q);
  const D = window.DRIVON;

  // The links and facts from config.js.
  for (const a of all("[data-download]")) {
    a.href = D.download;
    // Show the next step (the Windows warning) while the file downloads.
    a.addEventListener("click", () => setTimeout(() => document.getElementById("install").scrollIntoView(), 400));
  }
  for (const key of ["version", "size"]) for (const e of all(`[data-${key}]`)) e.textContent = D[key];
  for (const key of ["checksums", "source"]) for (const a of all(`[data-${key}]`)) if (D[key]) { a.href = D[key]; a.hidden = false; }
  if (!/Windows/.test(navigator.userAgent)) for (const e of all(".elsewhere")) e.hidden = false;

  // The example: one clock runs the sentence, the actions and Notepad.
  // Each action starts when the word it needs has been said.
  const words = [...all("#words span")];
  const acts = [...all("#acts span")];
  const AFTER = [1, 4, 5, 7];
  const TEXT = ["", "milk, ", "eggs, ", "bread"];
  const track = document.querySelector(".track");
  const lane = document.getElementById("acts");
  const head = document.getElementById("head");
  const typed = document.getElementById("typed");
  const label = document.getElementById("label");
  const notepad = document.querySelector(".notepad");
  let ends = [], starts = [], spans = [];

  function measure() {
    const box = lane.getBoundingClientRect();
    const at = (x) => (x - box.left) / box.width;
    ends = words.map((w) => at(w.getBoundingClientRect().right));
    starts = words.map((w) => at(w.getBoundingClientRect().left));
    spans = AFTER.map((w, i) => [ends[w] + 0.008, Math.min(i < 3 ? ends[AFTER[i + 1]] - 0.004 : 1, ends[w] + 0.2)]);
    acts.forEach((a, i) => { a.style.left = spans[i][0] * 100 + "%"; });
  }
  function show(x) {
    words.forEach((w, i) => w.classList.toggle("off", x < starts[i]));
    let text = "", now = x < starts[0] ? "Ready" : "Listening";
    spans.forEach(([a, b], i) => {
      const part = Math.max(0, Math.min(1, (x - a) / (b - a)));
      acts[i].style.width = part * (b - a) * 100 + "%";
      acts[i].style.visibility = part ? "" : "hidden";
      text += TEXT[i].slice(0, Math.round(part * 1.6 * TEXT[i].length));
      if (part > 0 && part < 1) now = i ? "Typing" : "Opening Notepad";
    });
    if (x >= 1) now = "Done";
    typed.textContent = text;
    label.textContent = now;
    notepad.style.visibility = x > spans[0][0] + 0.04 ? "" : "hidden";
    head.style.left = lane.offsetLeft + Math.max(0, Math.min(1, x)) * lane.offsetWidth + "px";
  }

  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const RUN = 6500, REST = 3500;
  let from = null, seen = true;
  function tick(now) {
    if (!seen || still.matches) { from = null; head.style.display = "none"; show(1); return; }
    from ??= now;
    const t = (now - from) % (RUN + REST);
    head.style.display = t < RUN ? "block" : "none";
    show(t < RUN ? t / RUN : 1);
    requestAnimationFrame(tick);
  }
  document.fonts.ready.then(() => {
    measure();
    show(1);
    new ResizeObserver(() => { measure(); if (still.matches) show(1); }).observe(lane);
    let running = false;
    new IntersectionObserver(([e]) => {
      seen = e.isIntersecting;
      if (seen && !running) requestAnimationFrame(tick);
      running = seen;
    }).observe(track);
    still.addEventListener("change", () => requestAnimationFrame(tick));
  });
}
