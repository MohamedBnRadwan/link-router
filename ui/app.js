// LinkRouter picker and setup screen.
// The page talks only to LinkRouter itself through Tauri commands. It makes no
// network requests: the update check, when asked for, is done by LinkRouter.
// The link history never leaves this computer.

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
  renderLink(v, ctx.link);
  renderSource(v, ctx);

  const { site, level } = ctx.link.check;
  const dangerous = level === "danger";
  v.slot("remember-site").textContent = site;
  // A link that looks dangerous is never opened without asking.
  v.slot("remember-row").hidden = dangerous || !site || ctx.browsers.length === 0;
  if (dangerous) {
    v.slot("hint").textContent = "This link looks dangerous. To open it anyway, click a browser.";
  }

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
    key.textContent = i < 9 && !dangerous ? String(i + 1) : "";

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
    } else if (!dangerous && /^[1-9]$/.test(e.key) && !e.ctrlKey && !e.altKey && !e.metaKey) {
      const b = ctx.browsers[Number(e.key) - 1];
      if (b) openIn(b.id);
    }
  });

  const first = list.querySelector("button");
  if (first && !dangerous) first.focus();
}

// Percent-codes are easier to read decoded, unless that would hide something:
// broken codes, or characters that are invisible or reorder the text.
function readable(text) {
  try {
    const decoded = decodeURIComponent(text);
    return /[\p{C}\p{Z}]/u.test(decoded.replaceAll(" ", "")) ? text : decoded;
  } catch {
    return text;
  }
}

// Shows the link in parts: who runs the site in bold, then the path, then each
// parameter on its own line, then what the safety check found.
function renderLink(v, link) {
  const { check } = link;
  const url = new URL(link.url);
  const host = v.slot("host");
  if (check.site) {
    const cut = Math.max(link.host.lastIndexOf(check.site), 0);
    const site = document.createElement("strong");
    site.textContent = check.site;
    host.append(link.host.slice(0, cut), site, url.port ? `:${url.port}` : "");
  } else {
    host.textContent = "Local file";
  }

  const path = url.pathname === "/" ? "" : readable(url.pathname);
  v.slot("path").textContent = check.site ? path : path.replace(/^\//, "");
  const pairs = url.search.slice(1).split("&").filter(Boolean);
  if (url.hash.length > 1) pairs.push(url.hash);
  for (const pair of pairs) {
    const eq = pair.startsWith("#") ? -1 : pair.indexOf("=");
    const name = document.createElement("dt");
    const value = document.createElement("dd");
    name.textContent = readable(eq < 0 ? pair : pair.slice(0, eq));
    value.textContent = eq < 0 ? "" : readable(pair.slice(eq + 1).replaceAll("+", " "));
    v.slot("params").append(name, value);
  }
  v.slot("rest").hidden = !path && pairs.length === 0;

  v.slot("link-card").classList.add(check.level);
  const findings = [...check.findings];
  if (check.owner) {
    findings.push({ level: "ok", message: `This domain belongs to ${check.owner}.` });
  } else if (findings.length === 0 && check.site) {
    const encrypted = url.protocol === "https:" ? "Encrypted (HTTPS). " : "";
    findings.push({ level: "ok", message: `${encrypted}No warning signs in the address.` });
  }
  for (const f of findings) {
    const li = document.createElement("li");
    li.className = f.level;
    const text = document.createElement("span");
    text.textContent = f.message;
    li.append(text);
    v.slot("findings").append(li);
  }
  v.slot("findings").hidden = findings.length === 0;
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
  if (src.guessed) v.slot("from-label").textContent = "You probably clicked this link in";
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
    const remember = root.querySelector('[data-slot="remember"]').checked;
    await call("open_in", { browserId, remember });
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
    v.slot("autostart").disabled = true;
    v.action("startup-settings").hidden = true;
    return;
  }
  reg.textContent = status.registered ? "Done." : "Not registered yet.";
  regBtn.textContent = status.registered ? "Re-register" : "Register";
  regBtn.classList.toggle("ghost", status.registered);
  v.slot("step-register").classList.toggle("done", status.registered);
  def.textContent = status.is_default
    ? "Done. Links now come to LinkRouter."
    : "In Windows Settings, choose LinkRouter for HTTP and HTTPS.";
  if (status.packaged) {
    // Windows registers the Store version when it is installed.
    reg.textContent = "Done when you installed the app.";
    regBtn.hidden = true;
  }
  setBtn.disabled = !status.registered;
  setBtn.classList.toggle("ghost", status.is_default);
  v.slot("step-default").classList.toggle("done", status.is_default);
  const auto = v.slot("autostart");
  auto.hidden = status.packaged;
  auto.checked = Boolean(status.autostart);
  // Only Windows Settings can turn on the Store version's startup task.
  v.action("startup-settings").hidden = !status.packaged;
  v.action("unregister").hidden = status.packaged || !status.registered;
}

function renderRules(v, ctx) {
  v.slot("rules-section").hidden = ctx.rules.length === 0;
  v.slot("rules").replaceChildren(
    ...ctx.rules.map((rule) => {
      const li = document.createElement("li");
      li.className = "rule";
      const text = document.createElement("span");
      text.textContent = `${rule.site} opens in ${rule.browser_name}`;
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "ghost small";
      remove.textContent = "Remove";
      remove.setAttribute("aria-label", `Remove ${rule.site}`);
      remove.addEventListener("click", async () => {
        ctx.rules = await call("forget_site", { site: rule.site });
        renderRules(v, ctx);
      });
      li.append(text, remove);
      return li;
    }),
  );
}

// Asks for the newest version only when the button is pressed.
function renderUpdate(v, ctx) {
  const text = v.slot("update-text");
  const button = v.action("check-updates");
  const download = v.action("download");
  text.textContent = `Version ${ctx.version}`;
  if (ctx.status.packaged) {
    text.textContent += ". The Microsoft Store keeps it up to date.";
    button.hidden = true;
    return;
  }
  button.addEventListener("click", async () => {
    button.disabled = true;
    text.textContent = "Checking…";
    try {
      const { latest, newer } = await invoke("check_for_updates");
      text.textContent = newer
        ? `Version ${latest} is out. You have ${ctx.version}.`
        : `You have the latest version, ${ctx.version}.`;
      button.hidden = newer;
      download.hidden = !newer;
    } catch (err) {
      text.textContent = "Couldn’t check. Make sure you’re online, then try again.";
      text.title = String(err);
    } finally {
      button.disabled = false;
    }
  });
  download.addEventListener("click", () => call("open_download_page"));
}

function renderSetup(ctx) {
  const v = view("setup-view");
  renderRules(v, ctx);
  renderUpdate(v, ctx);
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
  v.slot("autostart").addEventListener("change", async (e) => {
    try {
      await call("set_autostart", { enabled: e.target.checked });
    } finally {
      await refresh();
    }
  });
  v.action("startup-settings").addEventListener("click", () => call("open_startup_settings"));
  v.action("terms").addEventListener("click", () => renderTerms(ctx).then(reveal));
  v.action("settings").addEventListener("click", () => call("open_default_apps"));
  v.action("close").addEventListener("click", () => call("close_app"));
  v.action("help").addEventListener("click", () => renderHelp(ctx));
  // Pick up the change after the person returns from Windows Settings.
  window.onfocus = refresh;
}

// Asks for agreement until the current terms are accepted; afterwards the same
// page is there to read.
async function renderTerms(ctx) {
  window.onfocus = null;
  const text = await call("get_terms");
  const accepted = ctx.status.terms_accepted;
  const v = view("terms-view");
  v.slot("terms-intro").textContent = accepted
    ? "You accepted these terms."
    : "Please read and accept these to set up LinkRouter.";
  // Keep paragraph breaks, but let lines wrap to the window.
  v.slot("terms").textContent = text
    .replaceAll("\r", "")
    .trim()
    .split(/\n{2,}/)
    .map((p) => p.replaceAll("\n", " "))
    .join("\n\n");
  v.action("accept-terms").hidden = v.action("decline-terms").hidden = accepted;
  v.action("back").hidden = !accepted;
  const toSetup = () => {
    renderSetup(ctx);
    return reveal();
  };
  v.action("decline-terms").addEventListener("click", () => call("close_app"));
  v.action("back").addEventListener("click", toSetup);
  v.action("accept-terms").addEventListener("click", async () => {
    await call("accept_terms");
    ctx.status.terms_accepted = true;
    await toSetup();
  });
}

function renderHelp(ctx) {
  window.onfocus = null;
  const v = view("help-view");
  const other = ctx.status.packaged ? "unpackaged" : "packaged";
  root.querySelectorAll(`[data-only="${other}"]`).forEach((el) => el.remove());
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
  else if (!ctx.status.terms_accepted) await renderTerms(ctx);
  else renderSetup(ctx);
  await reveal();
}

start();
