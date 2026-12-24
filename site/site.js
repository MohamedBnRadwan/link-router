// Connects the page to the yard: scrolling, the "choose a browser" demo, the
// sample addresses and the "always open" box. The page reads the same without
// this file.

const root = document.documentElement;
const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => [...document.querySelectorAll(selector)];
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;

// --- The headline comes in word by word, once --------------------------------

const title = $("h1");
title.setAttribute("aria-label", title.textContent);
title.replaceChildren(
  ...title.textContent.split(" ").flatMap((word, i) => {
    const mask = document.createElement("span"), inner = document.createElement("span");
    mask.className = "word";
    mask.setAttribute("aria-hidden", "true");
    inner.textContent = word;
    inner.style.animationDelay = `${120 + i * 70}ms`;
    mask.append(inner);
    return i ? [" ", mask] : [mask];
  }),
);

// --- Sample addresses ---------------------------------------------------------

let yard = null;
const box = $("#address");
const samples = $$(".samples button");
let level = "danger";
for (const sample of samples) {
  sample.addEventListener("click", () => {
    for (const other of samples) other.setAttribute("aria-pressed", String(other === sample));
    for (const part of box.querySelectorAll("[data-part]")) part.textContent = sample.dataset[part.dataset.part];
    level = sample.dataset.level;
    box.className = `address ${level}`;
    yard?.setSignal(level);
  });
}

// --- Choose a browser ---------------------------------------------------------

const desk = $("#desk"), says = $("#desk-says"), choices = $$("#desk button");
const FROM = {
  Chat: ["github.com", "/link-router/pulls"],
  Mail: ["calendar.example.com", "/invite/42"],
  Docs: ["wikipedia.org", "/wiki/Railroad_switch"],
};
let ready = false, flat = false, touched = false, picked = -1, queued = -1, demo = 0;
const setReady = (yes) => { ready = yes; desk.classList.toggle("ready", yes); };

function choose(key, byHand = true) {
  if (byHand) touched = true;
  clearTimeout(demo);
  // Picked while the scene loads or the last link is still running: use it for
  // the next one.
  if (!ready) { queued = key; return; }
  picked = key;
  if (!flat) {
    if (!yard.pick(key)) return;
    if (!still) setReady(false);
  }
  choices.forEach((b, i) => b.classList.toggle("picked", i === key));
  if (flat) onArrived(key);
}
choices.forEach((button, i) => button.addEventListener("click", () => choose(i)));

function onWaiting(app) {
  const [site, path] = FROM[app];
  $("#desk-app").textContent = app;
  $("#desk-site").textContent = site;
  $("#desk-path").textContent = path;
  choices.forEach((b) => b.classList.remove("picked"));
  setReady(true);
  if (queued >= 0) {
    demo = setTimeout(choose, 500, queued);
    queued = -1;
  }
  // Show how it works once, unless the visitor is already trying it.
  if (!touched && section === 0 && !still) demo = setTimeout(() => choose(1, false), 1600);
}
function onArrived(key) {
  if (key !== picked) return;
  picked = -1;
  says.textContent = choices[key].dataset.done;
}

// --- Follow the scroll --------------------------------------------------------

const stops = $$("[data-station]");
const day = $("#day"), remember = $("#remember"), pause = $("#pause");
let anchors = [], section = 0, paused = false, covered = false;

const measure = () => {
  // The first section can be taller than a phone. Its scene stays until its end.
  anchors = stops.map((el, i) => (i ? el.offsetTop + el.offsetHeight / 2 - innerHeight / 2 : Math.max(0, el.offsetHeight - innerHeight)));
};
const progress = (y) => {
  for (let i = 0; i < anchors.length - 1; i++) {
    if (y < anchors[i + 1]) return i + Math.max(0, (y - anchors[i]) / (anchors[i + 1] - anchors[i]));
  }
  return anchors.length - 1;
};

function setModeFor(name) {
  if (name === "hero") yard.setMode("wait");
  else if (name === "address") yard.setMode("check");
  else if (name === "remember") yard.setMode(remember.checked ? "flow" : "wait", [1]);
  else if (name === "decline") yard.setMode("flow", [4]);
  else yard.setMode("flow", name === "private" ? [0, 3, 1, 4, 2] : [0, 1, 2, 3]);
}
const update = () => yard?.run(!still && !paused && !covered && !document.hidden);

function onScroll() {
  root.classList.toggle("scrolled", scrollY > innerHeight * 0.6);
  if (!yard) return;
  const at = progress(scrollY), nearest = Math.round(at);
  covered = day.getBoundingClientRect().top <= 0;
  root.classList.toggle("covered", day.getBoundingClientRect().top < innerHeight * 0.5);
  update();
  if (nearest !== section) {
    section = nearest;
    clearTimeout(demo);
    setModeFor(yard.names[section]);
  }
  yard.travel(at);
}

async function start() {
  const { createYard } = await import("./yard.js");
  await document.fonts.load('800 40px "Overpass"');
  const canvas = $("#yard");
  yard = createYard(canvas, { still, on: { waiting: onWaiting, arrived: onArrived } });
  yard.setSignal(level);
  measure();
  onScroll();
  root.classList.add("live");
  if (still) onWaiting("Chat");
  else pause.hidden = false;

  addEventListener("scroll", onScroll, { passive: true });
  addEventListener("resize", () => { yard.resize(); measure(); onScroll(); });
  addEventListener("load", measure);
  document.addEventListener("visibilitychange", update);
  if (matchMedia("(hover: hover)").matches && !still) {
    addEventListener("pointermove", (e) => {
      yard.look((e.clientX / innerWidth) * 2 - 1, (e.clientY / innerHeight) * 2 - 1);
    }, { passive: true });
  }
  $("#hero").addEventListener("click", (e) => {
    if (e.target.closest("a, button, .desk")) return;
    const key = yard.keyAt(e.clientX, e.clientY);
    if (key >= 0) choose(key);
  });
  addEventListener("keydown", (e) => {
    if (section !== 0 || e.repeat || e.ctrlKey || e.metaKey || e.altKey) return;
    const key = e.key === "Escape" ? choices.length - 1 : Number(e.key) - 1;
    if (key >= 0 && key < choices.length && (e.key === "Escape" || key < 4)) choose(key);
  });
  remember.addEventListener("change", () => setModeFor(yard.names[section]));
  pause.addEventListener("click", () => {
    paused = !paused;
    pause.textContent = paused ? "Play animation" : "Pause animation";
    update();
  });
}

// Without WebGL the page keeps its plain blue background, and the demo only
// says where the link went.
start().catch((error) => {
  console.warn("The 3D scene is off:", error.message);
  root.classList.add("flat");
  flat = true;
  says.textContent = "Try it. Press a key and see where the link goes.";
  setReady(true);
  if (queued >= 0) choose(queued);
});
