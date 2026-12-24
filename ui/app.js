// LinkRouter's screens: the picker, setup, and "Rules and sites".
// The page talks only to LinkRouter itself through Tauri commands. It makes no
// network requests: the update check, when asked for, is done by LinkRouter.
// The link history never leaves this computer.

"use strict";

const invoke = window.__TAURI__.core.invoke;
const root = document.getElementById("root");

// `windows`, `linux` or `macos`.
let os = "windows";

// Shows a screen, without the parts that are for another system.
function view(id) {
  const node = document.getElementById(id).content.cloneNode(true);
  for (const part of node.querySelectorAll("[data-os]")) {
    if (!part.dataset.os.split(" ").includes(os)) part.remove();
  }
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
  // Let layout settle, then size the window to the content. WebKit, on Linux and
  // macOS, draws no frames while the window is hidden, so don't wait for long.
  await Promise.race([
    new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))),
    new Promise((r) => setTimeout(r, 100)),
  ]);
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

// A browser's own icon, or a letter when the system gives us none. A profile adds
// its account picture, or its first letter, in the corner.
function browserIcon(b) {
  const browser = b.browser_name || b.name;
  const picture = (className, src, name) => {
    if (src) {
      const img = element("img", className);
      img.src = src;
      img.alt = "";
      return img;
    }
    const letter = element("span", `${className} letter`, [...name][0].toUpperCase());
    letter.style.background = badgeColor(name);
    return letter;
  };
  const icon = element("span", "badge");
  icon.setAttribute("aria-hidden", "true");
  icon.append(picture("badge-app", b.icon, browser));
  if (b.profile_name) icon.append(picture("badge-profile", b.picture, b.profile_name));
  return icon;
}

function renderPick(ctx) {
  const v = view("pick-view");
  renderLink(v, ctx.link);
  renderSource(v, ctx);

  const { site, level } = ctx.link.check;
  const dangerous = level === "danger";
  v.slot("scope-site").textContent = `Every link on ${site}`;
  // Choosing what to remember means wanting it remembered.
  v.slot("scope").addEventListener("change", () => (v.slot("remember").checked = true));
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

    btn.append(browserIcon(b), text, key);
    btn.addEventListener("click", () => openIn(b.id));
    li.append(btn);
    list.append(li);
  });
  v.slot("empty").hidden = ctx.browsers.length > 0;

  const cancel = () => call("cancel", { reason: "dont_open" });
  v.action("cancel").addEventListener("click", cancel);
  v.action("report").addEventListener("click", async () => {
    await call("cancel", { reason: "did_not_click" });
    renderReport(ctx);
  });

  const copy = v.action("copy");
  copy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(ctx.link.url);
      copy.textContent = "Copied";
    } catch {
      copy.textContent = "Copy failed";
    }
  });

  document.onkeydown = (e) => {
    if (e.key === "Escape") {
      cancel();
    } else if (!dangerous && /^[1-9]$/.test(e.key) && !e.ctrlKey && !e.altKey && !e.metaKey) {
      const b = ctx.browsers[Number(e.key) - 1];
      if (b) openIn(b.id);
    }
  };

  const first = list.querySelector("button");
  if (first && !dangerous) first.focus();
}

const closeOnEscape = (close) => (e) => {
  if (e.key === "Escape") close();
};

// After "I didn't click this": offers to block the app and the site.
function renderReport(ctx) {
  const v = view("report-view");
  const { site } = ctx.link.check;
  const close = () => call("close_app");
  document.onkeydown = closeOnEscape(close);
  v.action("close").addEventListener("click", close);

  const block = (name, command, args) => {
    const button = v.action(name);
    button.addEventListener("click", async () => {
      await call(command, args);
      button.textContent = "Blocked";
      button.disabled = true;
      v.action("close").focus();
    });
  };
  v.slot("app-row").hidden = !ctx.can_block_app;
  if (ctx.can_block_app) {
    v.slot("app-name").textContent = ctx.source.display_name;
    v.slot("app-note").textContent = ctx.source.guessed
      ? "This app probably opened the link. None of its links will open."
      : "This app opened the link. None of its links will open.";
    block("block-app", "block_app");
  }
  v.slot("site-row").hidden = !site;
  v.slot("site-name").textContent = site;
  block("block-site", "block_site", { address: site });
  v.action("close").focus();
  reveal();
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
  if (check.hosting) findings.push({ level: "info", message: check.hosting });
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
// the system gives us one and a letter badge otherwise.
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
  if (src.exe_name.toLowerCase().replace(/\.(exe|app)$/, "") !== src.display_name.toLowerCase()) {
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
    const always = root.querySelector('[data-slot="remember"]').checked;
    const remember = always ? root.querySelector('[data-slot="scope"]').value : null;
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
    reg.textContent = "Not available on this system. LinkRouter supports Windows, Linux and macOS.";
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
    : {
        windows: "In Windows Settings, choose LinkRouter for HTTP and HTTPS.",
        linux: "Links still go to another browser.",
        macos: "macOS asks you to confirm.",
      }[os];
  // Only Windows makes the person choose the default browser in its settings.
  setBtn.textContent = os === "windows" ? "Open Settings" : "Make default";
  if (os !== "windows") setBtn.hidden = status.is_default;
  if (status.by_system) {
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
  v.action("unregister").hidden = status.by_system || !status.registered;
}

function element(tag, className, text) {
  const node = document.createElement(tag);
  node.className = className;
  if (text) node.textContent = text;
  return node;
}

// The "Rules and sites" window.
async function renderRules(ctx) {
  const v = view("rules-view");
  const close = () => call("close_window");
  document.onkeydown = closeOnEscape(close);
  v.action("close").addEventListener("click", close);

  // Every change returns the rules as they are now.
  const change = async (command, args) => {
    const saved = await call(command, args);
    document.querySelector(".error-bar")?.remove();
    show(saved);
  };
  const removeButton = (name, command, args) => {
    const button = element("button", "ghost small", "Remove");
    button.type = "button";
    button.setAttribute("aria-label", `Remove ${name}`);
    button.addEventListener("click", () => change(command, args));
    return button;
  };

  // A list that saves its choice, and goes back if that fails.
  const picker = (label, id, options, value, save) => {
    const select = element("select", "");
    select.setAttribute("aria-label", label);
    select.append(...options);
    select.value = value;
    select.dataset.id = id;
    select.addEventListener("change", async () => {
      try {
        await save(select.value);
        root.querySelector(`[data-id="${CSS.escape(id)}"]`)?.focus();
      } catch {
        select.value = value;
      }
    });
    return select;
  };

  // A site, page or link: how much the rule covers, and the browser to open it
  // in. A site can also be blocked. A rule can only be made to cover more,
  // because the rest of the link isn't saved.
  const scopeNames = { site: "Whole site", page: "Whole page", link: "Exact link" };
  const scopes = Object.keys(scopeNames);
  const ruleRow = (scope, key, browserId) => {
    const li = element("li", "");
    const browsers = ctx.browsers.map((b) => new Option(`Open in ${b.name}`, b.id));
    if (browserId && !ctx.browsers.some((b) => b.id === browserId)) {
      // The browser or profile is gone, so the picker shows for these links.
      browsers.unshift(new Option("Ask, because the browser is gone", browserId));
    }
    if (scope === "site") browsers.push(new Option("Never open (blocked)", ""));

    const wider = scopes.slice(0, scopes.indexOf(scope) + 1);
    const covers = scope === "site"
      ? element("span", "rule-scope", scopeNames.site)
      : picker(`What the rule for ${key} covers`, `scope ${key}`, wider.map((s) => new Option(scopeNames[s], s)), scope,
        (to) => change("widen_rule", { scope, key, to }));
    covers.classList.add("rule-scope");
    li.append(
      element("span", "rule-name", key),
      ...(browserId ? [covers] : []),
      picker(`What to do with ${key}`, `${scope} ${key}`, browsers, browserId, (id) =>
        id
          ? change("remember_rule", { scope, key, browserId: id })
          : change("block_site", { address: key })),
      removeButton(key, "forget_rule", { scope, key }),
    );
    return li;
  };
  const appRow = ([exeName, name]) => {
    const li = element("li", "");
    li.append(
      element("span", "rule-name", name),
      element("span", "rule-note", exeName),
      removeButton(name, "unblock_app", { exeName }),
    );
    return li;
  };
  const linkRow = ({ url, timestamp, source, decision }) => {
    const li = element("li", "");
    const app = source ? source.display_name : "an unknown app";
    const why = decision.by === "app" ? "app blocked" : "site blocked";
    const when = new Date(timestamp * 1000).toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
    li.append(element("span", "rule-link", url), element("span", "rule-note", `${when}, from ${app} (${why})`));
    return li;
  };

  const show = ({ rules, blocked_links: links }) => {
    const always = [["site", rules.sites], ["page", rules.pages], ["link", rules.links]]
      .flatMap(([scope, chosen]) => Object.entries(chosen).map(([key, id]) => ruleRow(scope, key, id)));
    const apps = Object.entries(rules.blocked_apps);
    v.slot("always").replaceChildren(...always);
    v.slot("blocked-sites").replaceChildren(...rules.blocked_sites.map((site) => ruleRow("site", site, "")));
    v.slot("blocked-apps").replaceChildren(...apps.map(appRow));
    v.slot("blocked-links").replaceChildren(...links.map(linkRow));
    v.slot("no-always").hidden = always.length > 0;
    v.slot("no-apps").hidden = apps.length > 0;
    v.slot("no-links").hidden = links.length > 0;
  };
  v.slot("add-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const address = v.slot("address");
    await change("block_site", { address: address.value });
    address.value = "";
  });
  show(await call("get_rules"));
}

// Asks for the newest version only when the button is pressed, and always says
// what came out of it.
function renderUpdate(v, ctx) {
  const text = v.slot("update-text");
  const say = (level, message) => {
    text.className = level;
    text.textContent = message;
    // A longer message may need a taller window.
    if (root.scrollHeight > root.clientHeight) reveal();
  };
  const button = v.action("check-updates");
  const download = v.action("download");
  v.slot("version").textContent = `Version ${ctx.version}`;
  if (ctx.status.packaged) {
    text.textContent = "The Microsoft Store keeps it up to date.";
    button.hidden = true;
    return;
  }
  button.addEventListener("click", async () => {
    button.disabled = true;
    say("", "Checking…");
    try {
      const { latest, newer, ahead } = await invoke("check_for_updates");
      if (newer) say("new", `Version ${latest} is available.`);
      else if (ahead) say("ok", `Newer than the latest release on GitHub, ${latest}.`);
      else say("ok", "You’re up to date. This is the latest release.");
      button.hidden = newer;
      download.hidden = !newer;
    } catch (err) {
      say("failed", `Couldn’t check for updates: ${err}. Make sure you’re online, then try again.`);
    } finally {
      button.disabled = false;
      button.textContent = "Check again";
    }
  });
  download.addEventListener("click", () => call("open_download_page"));
}

function renderSetup(ctx) {
  const v = view("setup-view");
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
    li.append(browserIcon(b), element("span", "", b.name));
    found.append(li);
  }
  v.slot("privacy").textContent = ctx.history_path
    ? `Your link history is saved only on this computer, in ${ctx.history_path}. LinkRouter never sends it anywhere.`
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
  v.action("settings").addEventListener("click", async () => {
    await call("open_default_apps");
    await refresh();
  });
  v.action("close").addEventListener("click", () => call("close_app"));
  v.action("help").addEventListener("click", () => renderHelp(ctx));
  v.action("rules").addEventListener("click", () => call("open_rules"));
  // Pick up the change after the person returns from the system's settings
  // or answers its question.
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
  os = ctx.status.os;
  if (ctx.mode === "pick") renderPick(ctx);
  else if (ctx.mode === "invalid") renderInvalid(ctx);
  else if (ctx.mode === "rules") await renderRules(ctx);
  else if (!ctx.status.terms_accepted) await renderTerms(ctx);
  else renderSetup(ctx);
  await reveal();
}

start();
