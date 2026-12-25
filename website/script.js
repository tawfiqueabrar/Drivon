"use strict";
{
  const all = (q) => document.querySelectorAll(q);
  const D = window.DRIVON;

  // Which system's steps are shown.
  const pick = document.getElementById("pick");
  const choose = (os) => {
    for (const b of pick.children) b.setAttribute("aria-pressed", String(b.dataset.pick === os));
    for (const e of all("[data-os]")) e.hidden = e.dataset.os !== os;
  };
  for (const b of pick.children) b.addEventListener("click", () => choose(b.dataset.pick));
  for (const e of all(".os")) e.hidden = true;
  pick.hidden = false;

  // The visitor's own system. Android calls itself Linux too.
  const agent = navigator.userAgent;
  const mine = /Windows NT/.test(agent) ? "windows" : /Linux|X11/.test(agent) && !/Android|CrOS/.test(agent) ? "linux" : "";
  choose(mine || "windows");
  if (mine) for (const a of all("[data-mine]")) a.dataset.download = mine;
  else for (const e of all(".elsewhere")) e.hidden = false;

  // The links and facts from config.js.
  for (const a of all("[data-download]")) {
    const os = a.dataset.download;
    a.href = D[os].download;
    // Show the next step while the file downloads.
    a.addEventListener("click", () => { choose(os); setTimeout(() => document.getElementById("install").scrollIntoView(), 400); });
  }
  for (const key of ["version", "size"]) for (const e of all(`[data-${key}]`)) e.textContent = D[e.dataset[key]][key].replace(" ", "\u00a0");
  for (const key of ["archive", "checksums", "source"]) for (const a of all(`[data-${key}]`)) { a.href = D[a.dataset[key]][key]; a.hidden = false; }

  // Copies the install commands.
  const copy = document.getElementById("copy");
  if (navigator.clipboard) {
    copy.hidden = false;
    copy.addEventListener("click", async () => {
      try { await navigator.clipboard.writeText(document.getElementById("commands").textContent); copy.textContent = "Copied"; }
      catch { copy.textContent = "Select the lines to copy them"; }
      setTimeout(() => { copy.textContent = "Copy"; }, 2000);
    });
  }

  // What to say: choosing a sentence plays it on the drawn desktop.
  const stage = document.getElementById("stage");
  const says = [...all(".says button")];
  for (const b of says) b.addEventListener("click", () => {
    for (const o of says) o.setAttribute("aria-pressed", String(o === b));
    stage.dataset.now = b.dataset.scene;
  });

  // The example: one clock runs the sentence, the actions and Notepad.
  // Each action starts when the word it needs has been said.
  const words = [...all("#words span")];
  const acts = [...all("#acts span")];
  const AFTER = [1, 4, 5, 7];
  const TEXT = ["", "milk, ", "eggs, ", "bread"];
  const track = document.querySelector(".track");
  const lane = document.getElementById("acts");
  const head = document.getElementById("head");
  const pause = document.getElementById("pause");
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
    acts.forEach((a, i) => { a.style.left = spans[i][0] * 100 + "%"; a.style.width = (spans[i][1] - spans[i][0]) * 100 + "%"; });
    head.parentElement.style.left = lane.offsetLeft + "px";
    head.parentElement.style.width = lane.offsetWidth + "px";
  }
  function show(x) {
    words.forEach((w, i) => w.classList.toggle("off", x < starts[i]));
    let text = "", now = x < starts[0] ? "Ready" : "Listening";
    spans.forEach(([a, b], i) => {
      const part = Math.max(0, Math.min(1, (x - a) / (b - a)));
      acts[i].style.clipPath = `inset(0 ${(1 - part) * 100}% 0 0 round 9px)`;
      text += TEXT[i].slice(0, Math.round(part * 1.6 * TEXT[i].length));
      if (part > 0 && part < 1) now = i ? "Typing" : "Opening Notepad";
    });
    if (x >= 1) now = "Done";
    typed.textContent = text;
    label.textContent = now;
    notepad.style.visibility = x > spans[0][0] + 0.04 ? "" : "hidden";
    head.style.transform = `translateX(${Math.min(1, x) * 100}%)`;
  }

  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const RUN = 6500, REST = 3500;
  let at = 0, last = null, frame = 0, seen = false, paused = false;
  function tick(now) {
    at = (at + (last === null ? 0 : now - last)) % (RUN + REST);
    last = now;
    head.style.visibility = at < RUN ? "visible" : "hidden";
    show(at < RUN ? at / RUN : 1);
    frame = requestAnimationFrame(tick);
  }
  // Runs only while it is on screen, not paused, and motion is welcome.
  function update() {
    cancelAnimationFrame(frame);
    last = null;
    pause.hidden = still.matches;
    pause.textContent = paused ? "Play the example" : "Pause the example";
    if (still.matches) { head.style.visibility = "hidden"; show(1); }
    else if (seen && !paused) frame = requestAnimationFrame(tick);
  }
  pause.addEventListener("click", () => { paused = !paused; update(); });
  still.addEventListener("change", update);
  document.fonts.ready.then(() => {
    new ResizeObserver(() => { measure(); show(still.matches || at >= RUN ? 1 : at / RUN); }).observe(lane);
    new IntersectionObserver(([e]) => { seen = e.isIntersecting; update(); }).observe(track);
  });
}
