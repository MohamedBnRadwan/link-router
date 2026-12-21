// LinkRouter picker and setup screen.
// The page talks only to LinkRouter itself through Tauri commands. It makes
// no network requests, and the link history never leaves this computer.

"use strict";

const invoke = window.__TAURI__.core.invoke;
const root = document.getElementById("root");

function view(id) {
  const node = document.getElementById(id).content.cloneNode(true);
  root.replaceChildren(node);
  return {
    slot: (name) => root.querySelector(`[data-slot="${name}"]`),
    action: (name) => root.querySelector(`[data-action="${name}"]`),
  };
}

function showError(message) {
  let bar = document.querySelector(".error-bar");
  if (!bar) {
    bar = document.createElement("div");
    bar.className = "error-bar";
    bar.setAttribute("role", "alert");
    root.prepend(bar);
  }
  bar.textContent = String(message);
}

async function call(cmd, args) {
  try {
    return await invoke(cmd, args);
  } catch (err) {
    showError(err);
    throw err;
  }
}

async function reveal() {
  // Let layout settle, then size the window to the content.
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  root.classList.add("measuring");
  const height = Math.ceil(root.getBoundingClientRect().height) + 2;
  root.classList.remove("measuring");
  await call("show_window", { height });
}

// Stable color per browser name for the letter badge.
function badgeColor(name) {
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.codePointAt(0)) % 360;
  return `hsl(${h} 55% 45%)`;
}

function renderPick(ctx) {
  const v = view("pick-view");
  v.slot("host").textContent = ctx.link.host;
  const url = v.slot("url");
  url.textContent = ctx.link.url;
  url.title = ctx.link.url;
  renderSource(v, ctx);

  const list = v.slot("browsers");
  ctx.browsers.forEach((b, i) => {
    const li = document.createElement("li");
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "browser";
    btn.dataset.id = b.id;

    const badge = document.createElement("span");
    badge.className = "badge";
    badge.textContent = (b.browser_name || b.name).charAt(0).toUpperCase();
    badge.style.background = badgeColor(b.browser_name || b.name);

    const text = document.createElement("span");
    text.className = "browser-text";
    const name = document.createElement("span");
    name.className = "browser-name";
    name.textContent = b.browser_name || b.name;
    text.append(name);
    if (b.profile_name) {
      const profile = document.createElement("span");
      profile.className = "browser-profile";
      profile.textContent = b.profile_name;
      text.append(profile);
    }

    const key = document.createElement("kbd");
    key.textContent = i < 9 ? String(i + 1) : "";

    btn.append(badge, text, key);
    btn.addEventListener("click", () => openIn(b.id));
    li.append(btn);
    list.append(li);
  });
  v.slot("empty").hidden = ctx.browsers.length > 0;

  root.querySelectorAll("[data-reason]").forEach((btn) =>
    btn.addEventListener("click", () => call("cancel", { reason: btn.dataset.reason })),
  );

  const copy = v.action("copy");
  copy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(ctx.link.url);
      copy.textContent = "Copied";
    } catch {
      copy.textContent = "Copy failed";
    }
  });

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      call("cancel", { reason: "dismissed" });
    } else if (/^[1-9]$/.test(e.key) && !e.ctrlKey && !e.altKey && !e.metaKey) {
      const b = ctx.browsers[Number(e.key) - 1];
      if (b) openIn(b.id);
    }
  });

  const first = list.querySelector("button");
  if (first) first.focus();
}

// The "You clicked this link in <app>" line, with the app's own icon when
// Windows gives us one and a letter badge otherwise.
function renderSource(v, ctx) {
  const box = v.slot("from");
  const icon = v.slot("from-icon");
  const name = v.slot("from-name");
  const exe = v.slot("from-exe");
  const src = ctx.source;
  if (!src) {
    box.classList.add("unknown");
    name.textContent = "Unknown app";
    icon.textContent = "?";
    box.title = "LinkRouter couldn't tell which app opened this link.";
    return;
  }
  name.textContent = src.display_name;
  if (src.exe_name.toLowerCase() !== `${src.display_name}.exe`.toLowerCase()) {
    exe.textContent = src.exe_name;
  }
  box.title = src.exe_path || src.exe_name;
  if (ctx.source_icon) {
    const img = document.createElement("img");
    img.src = ctx.source_icon;
    img.alt = "";
    icon.append(img);
    icon.classList.add("has-img");
  } else {
    icon.textContent = src.display_name.charAt(0).toUpperCase();
    icon.style.background = badgeColor(src.display_name);
  }
}

let opening = false;
async function openIn(browserId) {
  if (opening) return;
  opening = true;
  try {
    await call("open_in", { browserId });
  } catch {
    opening = false;
  }
}

function renderStatus(v, status) {
  const reg = v.slot("register-status");
  const def = v.slot("default-status");
  const regBtn = v.action("register");
  const setBtn = v.action("settings");
  if (!status.supported) {
    reg.textContent = "Not available on this system yet. Windows is supported first.";
    def.textContent = "";
    regBtn.disabled = setBtn.disabled = true;
    v.action("unregister").hidden = true;
    return;
  }
  reg.textContent = status.registered ? "Done." : "Not registered yet.";
  regBtn.textContent = status.registered ? "Re-register" : "Register";
  regBtn.classList.toggle("ghost", status.registered);
  v.slot("step-register").classList.toggle("done", status.registered);
  def.textContent = status.is_default
    ? "Done. Links now come to LinkRouter."
    : "In Windows Settings, choose LinkRouter for HTTP and HTTPS.";
  setBtn.disabled = !status.registered;
  setBtn.classList.toggle("ghost", status.is_default);
  v.slot("step-default").classList.toggle("done", status.is_default);
  v.action("unregister").hidden = !status.registered;
}

function renderSetup(ctx) {
  const v = view("setup-view");
  renderStatus(v, ctx.status);

  const found = v.slot("found");
  if (ctx.browsers.length === 0) {
    const li = document.createElement("li");
    li.className = "muted";
    li.textContent = "No browsers found.";
    found.append(li);
  }
  for (const b of ctx.browsers) {
    const li = document.createElement("li");
    li.textContent = b.name;
    found.append(li);
  }
  v.slot("privacy").textContent = ctx.history_path
    ? `Your link history is saved only on this PC, in ${ctx.history_path}. LinkRouter never sends it anywhere.`
    : "LinkRouter never sends your links anywhere.";

  const refresh = async () => renderStatus(v, await call("get_status"));
  v.action("register").addEventListener("click", async () => {
    await call("register_app");
    await refresh();
  });
  v.action("unregister").addEventListener("click", async () => {
    await call("unregister_app");
    await refresh();
  });
  v.action("settings").addEventListener("click", () => call("open_default_apps"));
  v.action("close").addEventListener("click", () => call("close_app"));
  v.action("help").addEventListener("click", () => renderHelp(ctx));
  // Pick up the change after the person returns from Windows Settings.
  window.onfocus = refresh;
}

function renderHelp(ctx) {
  window.onfocus = null;
  const v = view("help-view");
  v.action("back").addEventListener("click", () => {
    renderSetup(ctx);
    reveal();
  });
  reveal();
}

function renderInvalid(ctx) {
  const v = view("invalid-view");
  v.slot("error").textContent = ctx.error;
  v.slot("raw").textContent = ctx.raw;
  v.action("close").addEventListener("click", () => call("close_app"));
}

async function start() {
  const ctx = await call("get_context");
  if (ctx.mode === "pick") renderPick(ctx);
  else if (ctx.mode === "invalid") renderInvalid(ctx);
  else renderSetup(ctx);
  await reveal();
}

start();
