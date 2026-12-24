// Builds the website into target/site. Run `node scripts/build-site.mjs`, then
// open target/site/index.html. GitHub Actions publishes it to GitHub Pages.
//
// The pictures come from docs, and the privacy and terms pages from
// src-tauri/terms.txt, so the website always says the same as the app.

import { cp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const SITE_URL = "https://mohamedbnradwan.github.io/link-router/";
const REPO = "https://github.com/MohamedBnRadwan/link-router";
// Where the Linux and macOS downloads are. Publish that beta before the website,
// or its buttons lead nowhere.
const BETA = `${REPO}/releases/download/beta-1`;

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(repo, "target/site");
const read = (path) => readFile(join(repo, path), "utf8").then((t) => t.replaceAll("\r", ""));

const HEADER = `<header><div class="wrap">
  <a class="brand" href="./"><img src="images/icon.png" alt="" width="40" height="40"><span>LinkRouter</span></a>
  <a href="privacy.html">Privacy</a>
  <a href="terms.html">Terms</a>
  <a href="${REPO}">GitHub</a>
  <a class="button" href="https://apps.microsoft.com/detail/9NC9HHRCLQ75">Microsoft Store</a>
</div></header>`;
const FOOTER = `<footer><div class="wrap">
  <span>LinkRouter: Browser Picker</span>
  <a href="privacy.html">Privacy policy</a>
  <a href="terms.html">Terms of use</a>
  <a href="${REPO}/issues">Get help</a>
</div></footer>`;

const fill = (template, values) =>
  Object.entries({ SITE_URL, REPO, BETA, HEADER, FOOTER, ...values }).reduce(
    (text, [key, value]) => text.replaceAll(`{${key}}`, () => value),
    template,
  );

// --- terms.txt to HTML ---------------------------------------------------

const escape = (t) => t.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const paragraph = (t) =>
  `<p>${escape(t).replace(/https:\/\/\S+/g, (url) => `<a href="${url}">${url}</a>`)}</p>`;

const blocks = (await read("src-tauri/terms.txt"))
  .trim()
  .split(/\n{2,}/)
  .map((b) => b.replaceAll("\n", " "));
const version = blocks[1];
const sections = [];
for (const block of blocks.slice(2)) {
  const heading = block.match(/^\d+\. (.+)$/);
  if (heading) sections.push({ title: heading[1], paragraphs: [] });
  else sections.at(-1).paragraphs.push(block);
}
const section = (title) => {
  const found = sections.find((s) => s.title === title);
  if (!found) throw new Error(`terms.txt has no section called "${title}".`);
  return found.paragraphs.map(paragraph).join("\n");
};

const terms = `<p>${escape(version)}</p>\n${sections
  .map((s) => `<h2>${escape(s.title)}</h2>\n${s.paragraphs.map(paragraph).join("\n")}`)
  .join("\n")}`;

const privacy = `<p>${escape(version)}</p>
<p>This policy covers the Windows app LinkRouter: Browser Picker, by mo.radwan (MohamedBnRadwan on GitHub), and this website.</p>
<h2>What the app does with your information</h2>
${section("Your privacy")}
<p>The beta versions for Linux and macOS handle your information in the same way. There, WebKit draws LinkRouter’s windows instead of WebView2.</p>
<h2>This website</h2>
<p>This website has no cookies, forms or tracking. It is hosted by GitHub Pages, and GitHub may log visitors’ IP addresses, as described in the <a href="https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement">GitHub privacy statement</a>.</p>
<h2>Changes and contact</h2>
${section("Changes and contact")}`;

// --- Write the site ------------------------------------------------------

await rm(out, { recursive: true, force: true });
await mkdir(join(out, "images"), { recursive: true });
await writeFile(join(out, "index.html"), fill(await read("site/index.html"), {}));
const page = await read("site/page.html");
for (const [FILE, TITLE, CONTENT] of [
  ["privacy.html", "Privacy policy", privacy],
  ["terms.html", "Terms of use", terms],
]) {
  await writeFile(join(out, FILE), fill(page, { FILE, TITLE, CONTENT }));
}
for (const file of ["style.css", "site.js", "yard.js", "fonts", "vendor"]) {
  await cp(join(repo, "site", file), join(out, file), { recursive: true });
}
for (const file of ["banner.png", "picker.png", "setup.png", "icons"]) {
  await cp(join(repo, "docs", file), join(out, "images", file), { recursive: true });
}
await cp(join(repo, "ui/icon.png"), join(out, "images/icon.png"));
console.log(`Built ${out}`);
