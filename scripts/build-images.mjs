// Draws every image LinkRouter needs from msix/art/icon.svg:
//
//   src-tauri/icons, ui/icon.png   app icons
//   msix/Assets                    icons and tiles inside the MSIX package
//   msix/store                     images to upload to the Store listing
//   docs                           README and website pictures
//
// Run with `node scripts/build-images.mjs` (Node 22 or later, no packages).
// Drawing is done by Microsoft Edge in the background, through its DevTools
// protocol. Set BROWSER_EXE to use another Chromium browser.

import { spawn, spawnSync } from "node:child_process";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const browserExe =
  process.env.BROWSER_EXE ||
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe";
const appVersion = (await readFile(join(repo, "Cargo.toml"), "utf8")).match(/^version = "(.+)"/m)[1];
const iconSvg = await readFile(join(repo, "msix/art/icon.svg"), "utf8");

// --- A minimal DevTools client -------------------------------------------

const profile = await mkdtemp(join(tmpdir(), "linkrouter-images-"));
const browser = spawn(browserExe, [
  "--headless=new",
  "--remote-debugging-port=0",
  `--user-data-dir=${profile}`,
  "--no-first-run",
  "--hide-scrollbars",
  "--force-color-profile=srgb",
  "about:blank",
], { stdio: "ignore" });
let startError;
browser.on("error", (e) => (startError = e));
// Edge may hand over to a second process and exit, so read the address from
// the file it writes instead of from its output.
let endpoint;
for (let tries = 0; !endpoint; tries++) {
  if (startError || tries > 150) throw startError ?? new Error("The browser did not start.");
  await new Promise((ok) => setTimeout(ok, 100));
  const [port, path] = await readFile(join(profile, "DevToolsActivePort"), "utf8")
    .then((text) => text.trim().split("\n"))
    .catch(() => []);
  if (path) endpoint = `ws://127.0.0.1:${port.trim()}${path.trim()}`;
}
const socket = new WebSocket(endpoint);
await new Promise((ok, fail) => {
  socket.onopen = ok;
  socket.onerror = () => fail(new Error("Could not connect to the browser."));
});

let nextId = 0;
const pending = new Map();
const waiters = new Map();
socket.onmessage = ({ data }) => {
  const msg = JSON.parse(data);
  if (msg.id) {
    const { ok, fail } = pending.get(msg.id);
    pending.delete(msg.id);
    if (msg.error) fail(new Error(msg.error.message));
    else ok(msg.result);
  } else {
    waiters.get(msg.method)?.();
    waiters.delete(msg.method);
  }
};
let sessionId;
const send = (method, params = {}) =>
  new Promise((ok, fail) => {
    const id = ++nextId;
    pending.set(id, { ok, fail });
    socket.send(JSON.stringify({ id, method, params, sessionId }));
  });
const event = (name) => new Promise((ok) => waiters.set(name, ok));

const { targetId } = await send("Target.createTarget", { url: "about:blank" });
({ sessionId } = await send("Target.attachToTarget", { targetId, flatten: true }));
await send("Page.enable");
await send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });

const setSize = (width, height, scale = 1) =>
  send("Emulation.setDeviceMetricsOverride", {
    width, height, deviceScaleFactor: scale, mobile: false,
  });

async function evaluate(expression) {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description);
  return r.result.value;
}

const capture = async () =>
  Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64");

/** Renders an HTML body to a PNG of width x height, times `scale`. */
async function draw(width, height, body, scale = 1) {
  await setSize(width, height, scale);
  const { frameTree } = await send("Page.getFrameTree");
  await send("Page.setDocumentContent", {
    frameId: frameTree.frame.id,
    html: `<!doctype html><style>
      *{box-sizing:border-box;margin:0}
      body{width:${width}px;height:${height}px;overflow:hidden;
        font-family:"Segoe UI Variable Display","Segoe UI",sans-serif}
    </style>${body}`,
  });
  await evaluate(`Promise.all([document.fonts.ready, ...[...document.images].map(i => i.decode())])`);
  return capture();
}

const written = [];
async function save(path, data) {
  await mkdir(dirname(join(repo, path)), { recursive: true });
  await writeFile(join(repo, path), data);
  written.push(path);
}

// --- Icons and tiles -----------------------------------------------------

/** The icon, `size` px wide. Small sizes get thicker lines to stay legible. */
function icon(size, style = "") {
  const stroke = size <= 20 ? 66 : size <= 32 ? 58 : size <= 48 ? 52 : 46;
  const faint = size <= 32 ? 0.55 : 0.45;
  return iconSvg.replace(
    "<svg ",
    `<svg style="display:block;width:${size}px;height:${size}px;--stroke:${stroke};--faint:${faint};${style}" `,
  );
}

const center = (body) => `<div style="height:100%;display:grid;place-items:center">${body}</div>`;

/** The icon in the middle of a transparent canvas. */
const iconOn = (width, height, size) => draw(width, height, center(icon(Math.round(size))));

/** An .ico file: bitmaps for the small sizes, PNG for 256, as Windows expects. */
async function ico(sizes) {
  const images = [];
  for (const size of sizes) {
    const png = await iconOn(size, size, size);
    if (size >= 256) {
      images.push(png);
      continue;
    }
    const rgba = Buffer.from(
      await evaluate(`(async () => {
        const img = new Image();
        img.src = "data:image/png;base64,${png.toString("base64")}";
        await img.decode();
        const c = new OffscreenCanvas(${size}, ${size}).getContext("2d");
        c.drawImage(img, 0, 0);
        return btoa(String.fromCharCode(...c.getImageData(0, 0, ${size}, ${size}).data));
      })()`),
      "base64",
    );
    const maskRow = Math.ceil(size / 32) * 4;
    const bmp = Buffer.alloc(40 + size * size * 4 + maskRow * size);
    bmp.writeUInt32LE(40, 0);
    bmp.writeInt32LE(size, 4);
    bmp.writeInt32LE(size * 2, 8); // Color rows plus mask rows.
    bmp.writeUInt16LE(1, 12);
    bmp.writeUInt16LE(32, 14);
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const from = (y * size + x) * 4;
        const to = 40 + ((size - 1 - y) * size + x) * 4; // Bottom row first.
        bmp[to] = rgba[from + 2];
        bmp[to + 1] = rgba[from + 1];
        bmp[to + 2] = rgba[from];
        bmp[to + 3] = rgba[from + 3];
      }
    }
    images.push(bmp);
  }
  const header = Buffer.alloc(6 + 16 * sizes.length);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(sizes.length, 4);
  let offset = header.length;
  sizes.forEach((size, i) => {
    const at = 6 + 16 * i;
    header[at] = header[at + 1] = size % 256; // 0 means 256.
    header.writeUInt16LE(1, at + 4);
    header.writeUInt16LE(32, at + 6);
    header.writeUInt32LE(images[i].length, at + 8);
    header.writeUInt32LE(offset, at + 12);
    offset += images[i].length;
  });
  return Buffer.concat([header, ...images]);
}

async function appIcons() {
  await save("src-tauri/icons/32x32.png", await iconOn(32, 32, 32));
  await save("src-tauri/icons/128x128.png", await iconOn(128, 128, 128));
  await save("src-tauri/icons/128x128@2x.png", await iconOn(256, 256, 256));
  await save("src-tauri/icons/icon.png", await iconOn(512, 512, 512));
  await save("src-tauri/icons/icon.ico", await ico([16, 20, 24, 32, 40, 48, 64, 256]));
  await save("ui/icon.png", await iconOn(128, 128, 128));
}

async function packageAssets() {
  // [name, width, height, icon size as a share of the height]
  const tiles = [
    ["StoreLogo", 50, 50, 1],
    ["Square44x44Logo", 44, 44, 1],
    ["Square71x71Logo", 71, 71, 0.68],
    ["Square150x150Logo", 150, 150, 0.52],
    ["Wide310x150Logo", 310, 150, 0.52],
    ["Square310x310Logo", 310, 310, 0.45],
    ["SplashScreen", 620, 300, 0.5],
  ];
  for (const [name, w, h, share] of tiles) {
    for (const scale of [100, 125, 150, 200, 400]) {
      const [pw, ph] = [w, h].map((n) => Math.round((n * scale) / 100));
      await save(`msix/Assets/${name}.scale-${scale}.png`, await iconOn(pw, ph, ph * share));
    }
  }
  // The taskbar, Start, search and Settings use these exact pixel sizes.
  for (const size of [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]) {
    const png = await iconOn(size, size, size);
    for (const form of ["", "_altform-unplated", "_altform-lightunplated"]) {
      await save(`msix/Assets/Square44x44Logo.targetsize-${size}${form}.png`, png);
    }
  }
}

// --- The app's real screens, with sample data ----------------------------

// The browsers' own icons, read from the ones installed on this PC the same way
// LinkRouter does. A browser that isn't installed gets a letter instead.
const installed = {
  "Google Chrome": "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "Microsoft Edge": "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
};
function exeIcon(exe) {
  const { stdout } = spawnSync("powershell.exe", ["-NoProfile", "-Command", `
    Add-Type -AssemblyName System.Drawing
    Add-Type 'using System; using System.Runtime.InteropServices; public static class Shell {
      [DllImport("shell32", CharSet = CharSet.Unicode)]
      public static extern int SHDefExtractIconW(string file, int index, uint flags, out IntPtr icon, IntPtr small, uint size); }'
    $icon = [IntPtr]::Zero
    if ([Shell]::SHDefExtractIconW('${exe}', 0, 0, [ref]$icon, [IntPtr]::Zero, 64) -eq 0) {
      $png = New-Object IO.MemoryStream
      [Drawing.Icon]::FromHandle($icon).ToBitmap().Save($png, [Drawing.Imaging.ImageFormat]::Png)
      [Convert]::ToBase64String($png.ToArray())
    }`], { encoding: "utf8" });
  return stdout?.trim() ? `data:image/png;base64,${stdout.trim()}` : null;
}
const browserIcons = Object.fromEntries(Object.entries(installed).map(([name, exe]) => [name, exeIcon(exe)]));

const target = (browser_name, profile_name) => ({
  id: `${browser_name}:${profile_name ?? ""}`,
  name: profile_name ? `${browser_name} (${profile_name})` : browser_name,
  browser_name,
  profile_name,
  icon: browserIcons[browser_name],
});
const sample = {
  link: {
    host: "github.com",
    url: "https://github.com/MohamedBnRadwan/link-router/pulls",
    check: { level: "ok", findings: [], site: "github.com", owner: "GitHub" },
  },
  can_block_app: true,
  version: appVersion,
  source: { exe_name: "slack.exe", display_name: "Slack", exe_path: "C:\\Slack\\slack.exe" },
  browsers: [
    target("Google Chrome", "Personal"),
    target("Google Chrome", "Work"),
    target("Google Chrome", "Side project"),
    target("Microsoft Edge", "Personal"),
    target("Microsoft Edge", "Work"),
  ],
};
// What safety::check returns for this link.
const fakeLink = {
  host: "login.rnicrosoft.com",
  url: "https://login.rnicrosoft.com/account/verify?user=you%40example.com&next=%2Finbox",
  check: {
    level: "danger",
    site: "rnicrosoft.com",
    owner: null,
    findings: [{
      level: "danger",
      message: "This looks like Microsoft, but it isn't. The real address here is rnicrosoft.com.",
    }],
  },
};
// What get_rules returns.
const savedRules = {
  rules: {
    sites: { "github.com": "Google Chrome:Work", "youtube.com": "Google Chrome:Personal" },
    pages: { "docs.example.com/handbook": "Microsoft Edge:Work" },
    links: {},
    blocked_sites: ["example.net"],
    blocked_apps: { "updater.exe": "Example Updater" },
  },
  blocked_links: [{
    timestamp: Date.UTC(2026, 11, 21, 12) / 1000,
    url: "https://promo.example.org/offer",
    source: { display_name: "Example Updater" },
    decision: { action: "blocked", by: "app" },
  }],
};
const storeStatus = { supported: true, registered: true, is_default: true, packaged: true, terms_accepted: true, autostart: null };
const exeStatus = { supported: true, registered: true, is_default: false, packaged: false, terms_accepted: true, autostart: false };
const storePath = "C:\\Users\\you\\AppData\\Local\\Packages\\LinkRouter\\LocalState\\history.jsonl";
const exePath = "C:\\Users\\you\\AppData\\Local\\LinkRouter\\history.jsonl";

/** Same widths as show_window. */
const windowWidth = (mode) => (mode === "rules" ? 540 : 440);

/** Loads ui/index.html with fake app data and captures the window content. */
async function appScreen({ dark = false, help = false, scale = 1, status, ...data }) {
  const context = { ...sample, status, ...data };
  const { identifier } = await send("Page.addScriptToEvaluateOnNewDocument", {
    source: `window.__TAURI__ = { core: { invoke: async (cmd, args) => {
      if (cmd === "get_context") return ${JSON.stringify(context)};
      if (cmd === "get_rules") return ${JSON.stringify(savedRules)};
      if (cmd === "get_status") return ${JSON.stringify(status)};
      if (cmd === "show_window") window.shownHeight = args.height;
    } } };`,
  });
  await send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-color-scheme", value: dark ? "dark" : "light" }],
  });
  const width = windowWidth(data.mode);
  await setSize(width, 520, scale);
  const loaded = event("Page.loadEventFired");
  await send("Page.navigate", { url: pathToFileURL(join(repo, "ui/index.html")).href });
  await loaded;
  const shown = `(async () => { while (!window.shownHeight) await new Promise(r => setTimeout(r, 20));
    return window.shownHeight; })()`;
  let height = await evaluate(shown);
  if (help) {
    height = await evaluate(`(() => { window.shownHeight = 0;
      document.querySelector('[data-action="help"]').click(); return ${shown}; })()`);
  }
  height = Math.min(760, Math.max(240, height)); // Same limits as show_window.
  await setSize(width, height, scale);
  const png = await capture();
  await send("Page.removeScriptToEvaluateOnNewDocument", { identifier });
  await send("Page.navigate", { url: "about:blank" });
  await send("Emulation.setEmulatedMedia", { features: [] });
  return { png, height };
}

async function docs() {
  const status = exeStatus;
  await save("docs/picker.png", (await appScreen({ mode: "pick", status, scale: 2 })).png);
  await save("docs/warning.png", (await appScreen({ mode: "pick", status, link: fakeLink, scale: 2 })).png);
  await save("docs/setup.png", (await appScreen({
    mode: "setup", status, history_path: exePath, scale: 2,
  })).png);
  await save("docs/rules.png", (await appScreen({ mode: "rules", status, scale: 2 })).png);
  await save("docs/help.png", (await appScreen({ mode: "setup", status, help: true })).png);
}

// --- Store listing -------------------------------------------------------

const FIELD = "background:linear-gradient(155deg,#4d7dfb 0%,#2a4fdb 55%,#1c38ab 100%)";

/**
 * The icon's idea drawn large: one link comes in, several routes are possible,
 * and the picked one is solid and reaches its window.
 */
function routes(width, height, { fromX, forkX, toX, midY, gap, win, picked, count, stroke }) {
  const ys = Array.from({ length: count }, (_, i) => midY + (i - (count - 1) / 2) * gap);
  const bend = (toX - forkX) / 2;
  const route = (y, i) => {
    const on = i === picked;
    const h = win * 0.7;
    const bar = h * 0.24;
    return `<g opacity="${on ? 1 : 0.3}">
      <path d="M${forkX} ${midY}C${forkX + bend} ${midY} ${toX - bend} ${y} ${toX} ${y}" fill="none"
        stroke="#fff" stroke-width="${stroke}"/>
      <rect x="${toX}" y="${y - h / 2}" width="${win}" height="${h}" rx="${win * 0.09}"
        fill="${on ? "#fff" : "none"}" stroke="#fff" stroke-width="${stroke * 0.5}"/>
      <path d="M${toX} ${y - h / 2 + bar}h${win}" stroke="${on ? "#2a4fdb" : "#fff"}" stroke-width="${stroke * 0.35}"/>
      ${on ? `<path d="M${toX + win * 0.33} ${y + bar / 2}l${win * 0.12} ${win * 0.12}l${win * 0.23} ${-win * 0.23}"
        fill="none" stroke="#2a4fdb" stroke-width="${stroke * 0.9}" stroke-linecap="round" stroke-linejoin="round"/>` : ""}
    </g>`;
  };
  // The picked route goes last, on top of the faint ones.
  const order = ys.map((y, i) => [y, i]).sort((a, b) => (a[1] === picked) - (b[1] === picked));
  return `<svg width="${width}" height="${height}" style="position:absolute;inset:0">
    ${order.map(([y, i]) => route(y, i)).join("")}
    <path d="M${fromX} ${midY}H${forkX}" stroke="#fff" stroke-width="${stroke}" stroke-linecap="round"/>
    <circle cx="${fromX}" cy="${midY}" r="${stroke * 1.5}" fill="#fff"/>
  </svg>`;
}

const field = (body) => `<div style="position:relative;height:100%;overflow:hidden;color:#fff;${FIELD}">${body}</div>`;

// Microsoft asks for no text in the hero image.
const hero = () =>
  field(routes(1920, 1080, {
    fromX: 260, forkX: 620, toX: 1300, midY: 540, gap: 250, win: 250, picked: 1, count: 4, stroke: 26,
  }));

const cover = (width, height, { iconSize, title, line, top, art }) =>
  field(`${routes(width, height, art)}
    <div style="position:absolute;left:72px;top:${top}px">
      <div style="width:max-content;border-radius:${iconSize * 0.227}px;box-shadow:0 0 0 3px #ffffff59">${icon(iconSize)}</div>
      <div style="font-size:${title}px;font-weight:700;margin-top:${title * 0.4}px;letter-spacing:-.02em;line-height:1.1">LinkRouter</div>
      <div style="font-size:${title * 0.52}px;font-weight:600;line-height:1.2">Browser Picker</div>
      <div style="font-size:${line}px;margin-top:${line * 0.4}px;color:#dfe7ff">Every link in the right browser</div>
    </div>`);

const poster = () =>
  cover(720, 1080, {
    iconSize: 132, title: 100, line: 38, top: 72,
    art: { fromX: 96, forkX: 210, toX: 470, midY: 770, gap: 170, win: 170, picked: 0, count: 3, stroke: 18 },
  });
const boxArt = () =>
  cover(1080, 1080, {
    iconSize: 132, title: 112, line: 44, top: 72,
    art: { fromX: 110, forkX: 330, toX: 740, midY: 760, gap: 190, win: 190, picked: 0, count: 3, stroke: 20 },
  });

/** The wide picture at the top of the README. */
const banner = () =>
  field(`${routes(1280, 400, {
    fromX: 690, forkX: 800, toX: 1040, midY: 200, gap: 118, win: 130, picked: 0, count: 3, stroke: 13,
  })}
    <div style="position:absolute;left:72px;top:0;height:100%;display:flex;flex-direction:column;justify-content:center">
      <div style="display:flex;align-items:center;gap:24px">
        <div style="border-radius:22px;box-shadow:0 0 0 3px #ffffff59">${icon(96)}</div>
        <div style="font-size:76px;font-weight:700;letter-spacing:-.02em">LinkRouter</div>
      </div>
      <div style="font-size:32px;margin-top:22px;color:#dfe7ff">Every link in the right browser</div>
    </div>`);

/** A 1920x1080 listing screenshot: a heading next to the real app window. */
async function screenshot(name, heading, text, screen) {
  const { png, height } = await appScreen({ status: storeStatus, history_path: storePath, scale: 2, ...screen });
  const width = windowWidth(screen.mode);
  const zoom = Math.min(1.5, 960 / (height + 32));
  const colors = screen.dark ? "background:#202026;color:#ececf1" : "background:#fff;color:#17171c";
  const body = field(`
    <div style="position:absolute;left:140px;top:0;width:780px;height:100%;display:flex;flex-direction:column;justify-content:center">
      <h1 style="font-size:84px;line-height:1.08;letter-spacing:-.02em;font-weight:700;text-wrap:balance">${heading}</h1>
      <p style="font-size:34px;line-height:1.45;margin-top:32px;color:#dfe7ff;text-wrap:pretty">${text}</p>
    </div>
    <div style="position:absolute;right:170px;top:50%;width:${width}px;transform:translateY(-50%) scale(${zoom});transform-origin:right center;
      border-radius:8px;overflow:hidden;box-shadow:0 18px 50px #0b1a5a80;${colors}">
      <div style="height:32px;display:flex;align-items:center;gap:8px;padding:0 14px 0 10px;font:12px 'Segoe UI'">
        ${icon(16)}<span style="flex:1">LinkRouter</span>
        <svg width="10" height="10" stroke="currentColor"><path d="M0 0L10 10M10 0L0 10"/></svg>
      </div>
      <img src="data:image/png;base64,${png.toString("base64")}" width="${width}" height="${height}" style="display:block">
    </div>`);
  await save(`msix/store/screenshots/${name}.png`, await draw(1920, 1080, body));
}

async function storeListing() {
  await save("docs/banner.png", await draw(1280, 400, banner(), 2));
  for (const size of [300, 150, 71]) {
    await save(`msix/store/app-tile-${size}x${size}.png`, await iconOn(size, size, size));
  }
  await save("msix/store/hero-1920x1080.png", await draw(1920, 1080, hero()));
  await save("msix/store/hero-3840x2160.png", await draw(1920, 1080, hero(), 2));
  await save("msix/store/poster-720x1080.png", await draw(720, 1080, poster()));
  await save("msix/store/poster-1440x2160.png", await draw(720, 1080, poster(), 2));
  await save("msix/store/box-art-1080x1080.png", await draw(1080, 1080, boxArt()));
  await save("msix/store/box-art-2160x2160.png", await draw(1080, 1080, boxArt(), 2));

  await screenshot("1-picker", "Pick a browser for every link",
    "Click a link in any app and choose where it opens. Press 1 to 9 to pick faster.", { mode: "pick" });
  await screenshot("2-profiles-dark", "Keep work and personal apart",
    "Each browser profile has its own row. The picker follows the Windows light or dark theme.",
    { mode: "pick", dark: true });
  await screenshot("3-warning", "Spot fake links before you open them",
    "LinkRouter warns you when an address imitates a well-known one. The check runs on your PC.",
    { mode: "pick", link: fakeLink });
  await screenshot("4-setup", "Set it as your default browser once",
    "Your link history stays on this PC. LinkRouter sends nothing to the internet.", { mode: "setup" });
  await screenshot("5-help", "A short guide is built in",
    "Open a link, copy it, or block the app that opened it.", { mode: "setup", help: true });
  await screenshot("6-rules", "Change or remove any rule",
    "See the sites that always open in one browser, and the apps and sites you blocked.", { mode: "rules" });
}

try {
  await appIcons();
  await packageAssets();
  await docs();
  await storeListing();
  console.log(`Wrote ${written.length} images.`);
} finally {
  sessionId = undefined;
  await send("Browser.close").catch(() => {});
  // The browser holds its files for a moment while it closes.
  await rm(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 }).catch(() => {});
}
