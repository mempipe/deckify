// Drives the built demo in headless Chrome: edits a deck alone, then in two
// tabs sharing a room. Prints every check and exits non-zero if one fails.
//
//   node web/build.mjs && node scripts/check-browser.mjs
//
// Needs Google Chrome. Starts its own collaboration server on a spare port.

import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { chromeEndpoint, launchChrome } from "./chrome.mjs";

const root = resolve(import.meta.dirname, "..");
if (!existsSync(join(root, "web/dist/browser-demo.js"))) {
  console.error("No built demo: run node web/build.mjs");
  process.exit(1);
}

const SERVER_PORT = 18767;
const CHROME_PORT = 19227;
let failures = 0;
const check = (ok, what) => {
  console.log(`${ok ? "ok" : "FAIL"} ${what}`);
  if (!ok) failures += 1;
};

const server = spawn(process.execPath, [join(root, "web/collab-server.ts"), "--port", String(SERVER_PORT)], {
  cwd: root,
  stdio: ["ignore", "pipe", "inherit"],
});
await new Promise((resolve, reject) => {
  server.stdout.on("data", (chunk) => chunk.toString().includes("Collaboration demo") && resolve());
  server.on("exit", (code) => reject(new Error(`server exited with ${code}`)));
});
const profile = mkdtempSync(join(tmpdir(), "deckify-check-"));
const chrome = launchChrome(profile, CHROME_PORT, "1400,900");
process.on("exit", () => {
  server.kill();
  chrome.kill();
  // Chrome may still be writing its profile as it exits; the system's temporary directory is cleared in time anyway.
  try {
    rmSync(profile, { recursive: true, force: true });
  } catch {}
});
await chromeEndpoint(chrome, CHROME_PORT);

/** A tab driven over the DevTools protocol. `before` is a script that runs before the page's own. */
async function tab(url, before) {
  const target = await (await fetch(`http://127.0.0.1:${CHROME_PORT}/json/new?${encodeURIComponent(before ? "about:blank" : url)}`, { method: "PUT" })).json();
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve) => socket.addEventListener("open", resolve, { once: true }));
  let id = 0;
  const pending = new Map();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      pending.get(message.id)(message);
      pending.delete(message.id);
    }
  });
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      id += 1;
      pending.set(id, (message) => (message.error ? reject(new Error(message.error.message)) : resolve(message.result)));
      socket.send(JSON.stringify({ id, method, params }));
    });
  const run = async (expression) => {
    const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };
  const until = async (what, expression, ms = 15000) => {
    const deadline = Date.now() + ms;
    while (Date.now() < deadline) {
      if (await run(expression).catch(() => false)) return true;
      await delay(100);
    }
    const said = await run("[...document.querySelectorAll('.deckify-toast')].map((t) => t.textContent).join(' / ')").catch(() => "");
    throw new Error(`timed out waiting for ${what}${said ? `; the editor said: ${said}` : ""}`);
  };
  if (before) {
    await send("Page.enable");
    await send("Page.addScriptToEvaluateOnNewDocument", { source: before });
    await send("Page.navigate", { url });
  }
  const mouse = async (type, x, y, clickCount = 1) =>
    send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount });
  const center = (selector) =>
    run(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
  return {
    send,
    run,
    until,
    async click(selector, count = 1) {
      const [x, y] = await center(selector);
      for (let n = 1; n <= count; n++) {
        await mouse("mousePressed", x, y, n);
        await mouse("mouseReleased", x, y, n);
      }
    },
    /**
     * Lets go further on than the last movement, as a hand still moving does.
     * Returns how far what is dragged had followed by then.
     */
    async drag(selector, dx, dy) {
      const [x, y] = await center(selector);
      await mouse("mouseMoved", x, y);
      await mouse("mousePressed", x, y);
      for (let step = 1; step <= 4; step++) await mouse("mouseMoved", x + (dx * step) / 5, y + (dy * step) / 5);
      await run("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))");
      const [left, top] = await center(selector);
      await mouse("mouseReleased", x + dx, y + dy);
      return [Math.round(left - x), Math.round(top - y)];
    },
    type: (text) => send("Input.insertText", { text }),
    async key(key, code, keyCode, { text, modifiers = 0, commands } = {}) {
      for (const type of ["keyDown", "keyUp"]) {
        await send("Input.dispatchKeyEvent", { type, key, code, windowsVirtualKeyCode: keyCode, modifiers, ...(type === "keyDown" && { text, commands }) });
      }
    },
    close: () => socket.close(),
  };
}

const base = `http://127.0.0.1:${SERVER_PORT}/web/index.html`;
const deckText = (shape) =>
  `[...document.querySelectorAll('.deckify-drawing [data-shape="${shape}"] [data-paragraph]')].map((p) => p.textContent)`;
const title = "slide:257/shape:1";

// Alone.
const page = await tab(`${base}?fixture=generated/basic.pptx`);
await page.until("the deck", "document.querySelectorAll('.deckify-slide').length === 3");
check(true, "the slide list shows the deck's 3 slides");
const notices = await page.run(`(async () => {
  const link = document.querySelector('a[href$="NOTICES.txt"]');
  return link ? (await fetch(link.href)).text() : "";
})()`);
check(["Ecma International", "Microsoft Corporation", "## react ", "## lucide-react ", "## @fontsource/carlito ", "Steve Canny", "Mempipe Source License 1.0"]
  .every((name) => notices.includes(name)), "the demo links to the engine, bundle, sample and project licenses");
await page.click(".deckify-slide:nth-child(2)");
await page.until("slide 2", `!!document.querySelector('.deckify-drawing [data-shape="${title}"]')`);
check(true, "choosing a slide draws it");

await page.click(`.deckify-drawing [data-shape="${title}"] [data-paragraph]`, 2);
await page.until("editing", "!!document.querySelector('.deckify-drawing [contenteditable=true]')");
await page.run(`(() => { const p = document.querySelector('.deckify-drawing [data-shape="${title}"] [data-start]').firstChild; getSelection().collapse(p, 0); })()`);
await page.type("New ");
await page.until("typed text", `${deckText(title)}[0] === "New Second slide"`);
check(true, "typing in a shape changes its text where it is drawn");
await page.key("z", "KeyZ", 90, { modifiers: 4 });
check(await page.run(`${deckText(title)}[0] === "Second slide"`), "Command-Z undoes typing");
await page.key("Z", "KeyZ", 90, { modifiers: 12 });
check(await page.run(`${deckText(title)}[0] === "New Second slide"`), "Command-Shift-Z restores typing");
await page.run(`getSelection().collapse(document.querySelector('.deckify-drawing [contenteditable=true] [data-start]').firstChild, 4)`);
await page.key("Enter", "Enter", 13, { text: "\r" });
await page.until("a split", `${deckText(title)}.length === 2`);
check(true, "Enter splits the paragraph");
await page.key("Backspace", "Backspace", 8);
await page.until("a join", `${deckText(title)}.length === 1`);
check(true, "Backspace at a paragraph's start joins it to the one before");

// Select the text box and drag it.
const box = "slide:257/shape:3";
const frame = (shape) => `(() => { const r = document.querySelector('.deckify-drawing [data-shape="${shape}"] > rect').getBoundingClientRect(); return [r.left, r.top, r.width, r.height].map(Math.round); })()`;
/** Whether a frame's left, top, width and height changed by these, give or take what rounding does. */
const changed = (from, to, by) => by.every((change, i) => Math.abs(to[i] - from[i] - change) <= 2);
await page.click(".deckify-stage", 1);
check(await page.run("!document.querySelector('.deckify-drawing [contenteditable=true]')"), "leaving text stops native edits");
await page.click(`.deckify-drawing [data-shape="${box}"] [data-paragraph]`);
await page.until("a selection", "!!document.querySelector('.deckify-move')");
const before = await page.run(frame(box));
const followed = await page.drag(".deckify-move", 40, 20);
check(followed.join() === "32,16", `the selection follows the pointer (${followed})`);
await page.until("the move", `(${frame(box)})[0] !== ${before[0]}`);
const after = await page.run(frame(box));
check(changed(before, after, [40, 20, 0, 0]), `dragging moves the shape by the drag (${before} to ${after})`);

await page.click('[data-deckify="undo"]');
await page.until("the undone move", `(${frame(box)})[0] === ${before[0]}`);
check(true, "Undo takes the move back");
await page.click(`.deckify-drawing [data-shape="${title}"] [data-paragraph]`);
const corner = await page.run(frame(title));
await page.drag('.deckify-handle[data-handle="nw"]', 40, 20);
await page.until("the resize", `(${frame(title)})[0] !== ${corner[0]}`);
const resized = await page.run(frame(title));
check(changed(corner, resized, [40, 20, -40, -20]), `dragging a handle resizes the shape by the drag (${corner} to ${resized})`);
await page.click('[data-deckify="undo"]');
await page.until("the undone resize", `(${frame(title)})[0] === ${corner[0]}`);
await page.click(`.deckify-drawing [data-shape="${box}"] [data-paragraph]`);
await page.send("Emulation.setDeviceMetricsOverride", { width: 1024, height: 768, deviceScaleFactor: 1, mobile: false });
await page.run("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))");
check(await page.run(`Math.abs(document.querySelector('.deckify-selection').getBoundingClientRect().width -
  document.querySelector('.deckify-drawing [data-shape="${box}"] > rect').getBoundingClientRect().width) < 1`), "handles follow the resized drawing");
await page.send("Emulation.clearDeviceMetricsOverride");

// A table's size cannot be set: no handle, though it moves.
await page.click(`.deckify-drawing [data-shape="slide:257/shape:9"]`);
await page.until("the table selected", "!!document.querySelector('.deckify-move')");
check((await page.run("document.querySelectorAll('.deckify-handle').length")) === 0, "a table shows no resize handle");

// Slides.
await page.click('[data-deckify="add-slide"]');
await page.until("the layout menu", "!!document.querySelector('.deckify-menu-item')");
await page.click(".deckify-menu-item");
await page.until("a fourth slide", "document.querySelectorAll('.deckify-slide').length === 4");
check(true, "adding a slide from a layout adds it to the list");
await page.click('[data-deckify="delete-slide"]');
await page.until("three slides", "document.querySelectorAll('.deckify-slide').length === 3");
check(true, "deleting a slide removes it");
check((await page.run("document.querySelectorAll('.deckify-slide-picture').length")) === 3, "the slide pictures follow the deck");
check((await page.run("getComputedStyle(document.querySelector('.deckify-slide-picture')).cursor")) === "pointer", "a slide's picture shows that it can be clicked");
await page.click(".deckify-slide");
await page.key("z", "KeyZ", 90, { modifiers: 4 });
check(await page.run("document.querySelectorAll('.deckify-slide').length === 4"), "keyboard undo still works after choosing a slide");
await page.key("Z", "KeyZ", 90, { modifiers: 12 });
await page.until("the deletion redone", "document.querySelectorAll('.deckify-slide').length === 3");

// A refused edit says why: typing a line break the engine cannot write.
await page.click(".deckify-slide:nth-child(2)");
await page.until("slide 2", `!!document.querySelector('.deckify-drawing [data-shape="${title}"]')`);
await page.click(`.deckify-drawing [data-shape="${title}"] [data-paragraph]`, 2);
await page.until("editing", "!!document.querySelector('.deckify-drawing [contenteditable=true]')");
await page.key("Enter", "Enter", 13, { text: "\r", modifiers: 8 });
await page.until("a toast", "!!document.querySelector('.deckify-toast')");
check(true, "an edit the engine cannot make is said in a toast");
page.close();

const bullets = await tab(`${base}?fixture=real-world/python-pptx.pptx`);
await bullets.until("bulleted deck", "document.querySelectorAll('.deckify-slide').length === 3");
await bullets.click(".deckify-slide:nth-child(2)");
await bullets.until("a bullet", "!!document.querySelector('.deckify-drawing .bullet')");
const firstRun = ".deckify-drawing .bullet ~ [data-start]";
await bullets.click(firstRun, 2);
await bullets.key("Home", "Home", 36, { commands: ["moveToBeginningOfLine"] });
await bullets.type("X");
check(await bullets.run(`document.querySelector('${firstRun}').textContent.startsWith("XRevenue")`), "Home types before the first word in a bullet");
bullets.close();

// Formatting. The text box's paragraphs are "Bold plain", a line break and a field, "Second point" in red, and an empty one.
const words = "slide:257/shape:2";
const pen = await tab(`${base}?fixture=generated/basic.pptx`);
await pen.until("the deck", "document.querySelectorAll('.deckify-slide').length === 3");
await pen.click(".deckify-slide:nth-child(2)");
await pen.until("slide 2", `!!document.querySelector('.deckify-drawing [data-shape="${words}"]')`);
/** Each piece of the text that is drawn with a CSS property at a value. */
const drawnWith = (property, value) =>
  `[...document.querySelectorAll('.deckify-drawing [data-shape="${words}"] [data-start]')].filter((run) => run.textContent && getComputedStyle(run)[${JSON.stringify(property)}] === ${JSON.stringify(value)}).map((run) => run.textContent).join("|")`;
const boldText = drawnWith("fontWeight", "700");
const control = (name) => `document.querySelector('[data-deckify="${name}"]')`;
const pressed = (name) => `${control(name)}.getAttribute("aria-pressed")`;
/** Selects from one offset in a paragraph to another, over its drawn runs. */
const selectText = (paragraph, from, to) => pen.run(`(() => {
  const at = (offset) => {
    const runs = [...document.querySelectorAll('.deckify-drawing [data-shape="${words}"] [data-paragraph]')][${paragraph}].querySelectorAll("[data-start]");
    const run = [...runs].findLast((run) => run.textContent && Number(run.dataset.start) <= offset && (offset === 0 || Number(run.dataset.start) < offset));
    return [run.firstChild, offset - Number(run.dataset.start)];
  };
  getSelection().setBaseAndExtent(...at(${from}), ...at(${to}));
  return new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))));
})()`);
const selectedText = "getSelection().toString()";

check(await pen.run(`${control("bold")}.hasAttribute("data-disabled")`), "with nothing selected, there is nothing to format");
await pen.click(`.deckify-drawing [data-shape="${words}"] [data-paragraph]`);
await pen.until("mixed text", `${pressed("bold")} === "mixed"`);
check(true, "a shape with bold and plain text shows bold as mixed");
const shadow = (name) => `getComputedStyle(${control(name)}).boxShadow`;
check((await pen.run(shadow("bold"))) !== (await pen.run(shadow("italic"))), "mixed does not look like off");
await pen.click('[data-deckify="italic"]');
await pen.until("italic text", `${pressed("italic")} === "true"`);
check((await pen.run(drawnWith("fontStyle", "italic"))).endsWith("Second point"), "formatting a selected shape reaches all of its text");
await pen.key("z", "KeyZ", 90, { modifiers: 4 });
await pen.until("the undone italic", `${pressed("italic")} === "false"`);
check(true, "one undo takes it back");

await pen.click(`.deckify-drawing [data-shape="${words}"] [data-paragraph]`, 2);
await pen.until("editing", "!!document.querySelector('.deckify-drawing [contenteditable=true]')");
await selectText(1, 0, 6);
await pen.until("plain text", `${pressed("bold")} === "false"`);
await pen.click('[data-deckify="bold"]');
await pen.until("bold text", `${pressed("bold")} === "true"`);
check((await pen.run(boldText)).split("|").includes("Second"), "the toolbar formats part of a paragraph");
check((await pen.run(selectedText)) === "Second", "the text stays selected");
await pen.key("b", "KeyB", 66, { modifiers: 4 });
await pen.until("plain text again", `${pressed("bold")} === "false"`);
check(!(await pen.run(boldText)).includes("Second"), "Command-B takes it off again");
for (const [key, name, property, value] of [["i", "italic", "fontStyle", "italic"], ["u", "underline", "textDecorationLine", "underline"]]) {
  await pen.key(key, `Key${key.toUpperCase()}`, key.toUpperCase().charCodeAt(0), { modifiers: 4 });
  await pen.until(name, `${pressed(name)} === "true"`);
  check((await pen.run(drawnWith(property, value))).split("|").includes("Second"), `Command-${key.toUpperCase()} sets ${name}`);
}

// Size: typed, and chosen from the list.
const sizeShown = `${control("size")}.value`;
const before18 = await pen.run(sizeShown);
await pen.click('[data-deckify="size"]');
await pen.until("the sizes", "!!document.querySelector('.deckify-sizes')");
await pen.type("33");
await pen.key("Enter", "Enter", 13, { text: "\r" });
await pen.until("a typed size", `${sizeShown} === "33" && document.activeElement.isContentEditable`);
check((await pen.run(selectedText)) === "Second", `a typed size is set, and the text stays selected (${before18} to 33)`);
await pen.click('[data-deckify="size"]');
await pen.until("the sizes", "!!document.querySelector('.deckify-sizes .deckify-menu-item')");
await pen.click(".deckify-sizes .deckify-menu-item:nth-child(3)");
await pen.until("a chosen size", `${sizeShown} === "14" && document.activeElement.isContentEditable && !document.querySelector('.deckify-sizes')`);
check((await pen.run(selectedText)) === "Second", "a size chosen from the list is set");
await pen.click('[data-deckify="size"]');
await pen.type("5000");
await pen.key("Enter", "Enter", 13, { text: "\r" });
await pen.until("a refusal", "!!document.querySelector('.deckify-toast')");
check((await pen.run(sizeShown)) === "14", "a size the engine refuses is said in a toast, and the size stays");

await selectText(1, 0, 6);
await pen.click('[data-deckify="size"]');
await pen.type("21");
await pen.key("Tab", "Tab", 9);
await pen.until("a size set by Tab", `${sizeShown} === "21" && document.activeElement.isContentEditable`);
check((await pen.run(selectedText)) === "Second", "Tab sets a typed size");

// Colour: the theme's, and any other.
await pen.click('[data-deckify="color"]');
await pen.until("the colours", "document.querySelectorAll('.deckify-swatch').length === 10");
const accent = await pen.run("getComputedStyle(document.querySelector('[data-theme-color=accent2]')).backgroundColor");
await pen.click("[data-theme-color=accent2]");
await pen.until("the theme's colour", `(${drawnWith("color", accent)}).split("|").includes("Second") && document.activeElement.isContentEditable`);
check((await pen.run(selectedText)) === "Second", "a theme colour is set, and the text stays selected");
await pen.click('[data-deckify="color"]');
await pen.until("the colour in use", "document.querySelector('[data-theme-color=accent2]')?.getAttribute('aria-pressed') === 'true'");
check(true, "the theme colour in use is marked");
await pen.run(`(() => {
  const input = document.querySelector(".deckify-custom-color input");
  input.value = "#12ab34";
  input.dispatchEvent(new Event("change", { bubbles: true }));
})()`);
await pen.until("another colour", `(${drawnWith("color", "rgb(18, 171, 52)")}).split("|").includes("Second") && document.activeElement.isContentEditable`);
check(true, "any other colour can be set");

// At a caret, formatting waits for what is typed.
await selectText(1, 12, 12);
const drawnBefore = await pen.run(boldText);
await pen.key("b", "KeyB", 66, { modifiers: 4 });
await pen.until("bold for typing", `${pressed("bold")} === "true"`);
check((await pen.run(boldText)) === drawnBefore, "formatting at a caret changes no text");
await pen.type("s");
await pen.type("!");
await pen.until("typed text", `(${boldText}).split("|").includes("s!")`);
check(true, "text typed there takes it");
await pen.key("b", "KeyB", 66, { modifiers: 4 });
await pen.until("plain typing", `${pressed("bold")} === "false"`);
await selectText(1, 3, 3);
await selectText(1, 14, 14);
await pen.until("the caret's own look", `${pressed("bold")} === "true"`);
check(true, "moving the caret forgets formatting that nothing was typed with");
await pen.click('[data-deckify="size"]');
await pen.type("5000");
await pen.key("Enter", "Enter", 13, { text: "\r" });
await pen.until("a refusal", "!!document.querySelector('.deckify-toast')");
await selectText(1, 14, 14);
await pen.type("?");
await pen.until("typed text", `(${boldText}).split("|").includes("s!?")`);
check(true, "a size that is refused at a caret does not stop typing");
await pen.key("z", "KeyZ", 90, { modifiers: 4 });
await pen.key("z", "KeyZ", 90, { modifiers: 4 });
await pen.key("z", "KeyZ", 90, { modifiers: 4 });
check((await pen.run(boldText)) === drawnBefore, "undo takes back typed text and its formatting together");
await selectText(0, 0, 6);
await pen.until("mixed text", `${pressed("bold")} === "mixed"`);
await pen.click('[data-deckify="bold"]');
await pen.until("bold text", `${pressed("bold")} === "true"`);
check((await pen.run(boldText)).replaceAll("|", "").startsWith("Bold p"), "bold on mixed text makes all of it bold");
pen.close();

const link = await tab(`${base}?fixture=generated/links.pptx`);
const linked = '.deckify-drawing [data-shape="slide:256/shape:2"] [data-start]';
await link.until("a link", `!!document.querySelector('${linked}')`);
await link.click(linked);
await link.until("the link's formatting", `!${control("bold")}.hasAttribute("data-disabled")`);
check(await link.run(`["underline", "color"].every((name) => document.querySelector('[data-deckify="' + name + '"]').hasAttribute("data-disabled"))`), "a link's underline and colour cannot be set");
link.close();

// Fonts. This deck's text is in Calibri, which the demo's Carlito stands in for.
const calibri = `${base}?fixture=real-world/zenodo-6746-charts-and-tables.pptx`;
const fetched = "performance.getEntriesByType('resource').map((r) => r.name.split('/').pop()).filter((name) => name.endsWith('.woff2'))";
/** The lines a paragraph is laid out on, in the slide being edited or in the list. */
const lines = (root, start) => `(() => {
  const paragraph = [...(${root}).querySelectorAll("[data-paragraph]")].find((p) => p.textContent.startsWith(${JSON.stringify(start)}));
  const walker = document.createTreeWalker(paragraph, NodeFilter.SHOW_TEXT);
  const found = [];
  let bottom = -Infinity;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    for (let i = 0; i < node.length; i++) {
      const range = document.createRange();
      range.setStart(node, i);
      range.setEnd(node, i + 1);
      const rect = range.getBoundingClientRect();
      if (rect.width && rect.bottom > bottom + rect.height / 2) {
        found.push("");
        bottom = rect.bottom;
      }
      found[found.length - 1] += node.data[i];
    }
  }
  return found.map((line) => line.trim());
})()`;
const third = "document.querySelector('.deckify-slide:nth-child(3) .deckify-slide-picture').shadowRoot";
const aim = "To see impact";
// PowerPoint's own lines, with Calibri.
const inPowerPoint = ["To see impact of hypofractionated radiotherapy in", "breast cancer patients."].join("|");
const open = async (before) => {
  const page = await tab(calibri, before);
  await page.until("the Calibri deck", "document.querySelectorAll('.deckify-slide').length === 19");
  await page.click(".deckify-slide:nth-child(3)");
  await page.until("slide 3", `document.querySelector('.deckify-drawing')?.textContent.includes(${JSON.stringify(aim)})`);
  await page.run("document.fonts.ready.then(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true)))))");
  return page;
};

// A page's font hides the computer's font of that name. This one holds none of the deck's characters, so Calibri is missing on any computer.
const lacking = await open(`document.fonts.add(new FontFace("Calibri", "local(Georgia)", { unicodeRange: "U+E000" }))`);
check((await lacking.run(lines("document.querySelector('.deckify-drawing')", aim))).join("|") === inPowerPoint, "a missing font's alternative breaks lines as PowerPoint does");
check((await lacking.run(lines(third, aim))).join("|") === inPowerPoint, "the slide list breaks them the same");
const files = (await lacking.run(fetched)).sort().join(" ");
check(files === "carlito-latin-400-normal.woff2 carlito-latin-700-normal.woff2", `only the files the text needs are fetched (${files})`);
check(await lacking.run(`(() => {
  const width = (font) => {
    const text = Object.assign(document.createElement("span"), { textContent: "To see impact of radiotherapy" });
    text.style.cssText = "position:absolute;font:40px " + font;
    document.body.append(text);
    const { width } = text.getBoundingClientRect();
    text.remove();
    return width;
  };
  return width("Calibri, monospace") === width("monospace");
})()`), "the page's own text in that font is drawn as before");
await lacking.run(`document.documentElement.dir = "rtl"`);
for (const [root, which] of [[third, "a slide in the list"], ["document.querySelector('.deckify-drawing')", "the slide being edited"]]) {
  check(await lacking.run(`(() => {
    const bullet = ${root}.querySelector("span.bullet");
    const text = bullet.parentElement.querySelector("[data-start]");
    return bullet.getBoundingClientRect().left < text.getBoundingClientRect().left;
  })()`), `${which} keeps its direction in a right-to-left page`);
}
lacking.close();

const having = await open(`document.fonts.add(new FontFace("Calibri", "local(Georgia)"))`);
check((await having.run(fetched)).length === 0, "nothing is fetched where the browser has the font");
having.close();

// Together.
const ada = await tab(`${base}?fixture=generated/basic.pptx`);
await ada.until("the deck", "document.querySelectorAll('.deckify-slide').length === 3");
await ada.click("#share");
await ada.until("a room", "location.search.includes('room=')");
const shared = await ada.run("location.href");
const bob = await tab(shared);
await bob.until("the shared deck", "document.querySelectorAll('.deckify-slide').length === 3");
check(true, "a second tab opens the shared deck");
await ada.click('[data-deckify="delete-slide"]');
await bob.until("the deletion", "document.querySelectorAll('.deckify-slide').length === 2", 10000);
check(true, "a slide one person deletes goes for the other");
await bob.click('[data-deckify="undo"]');
await delay(500);
check((await ada.run("document.querySelectorAll('.deckify-slide').length")) === 2, "undo takes back only one's own changes");
await ada.click('[data-deckify="undo"]');
await bob.until("the slide back", "document.querySelectorAll('.deckify-slide').length === 3", 10000);
check(true, "the other's undo reaches both");
for (const tab of [ada, bob]) {
  await tab.send("Page.bringToFront");
  await tab.click(".deckify-slide:nth-child(2)");
  await tab.until("slide 2", `!!document.querySelector('.deckify-drawing [data-shape="${title}"]')`);
}
await ada.send("Page.bringToFront");
await ada.click(`.deckify-drawing [data-shape="${title}"] [data-paragraph]`, 2);
await ada.key("End", "End", 35, { commands: ["moveToEndOfLine"] });
await ada.type("!");
await bob.send("Page.bringToFront");
await bob.until("Ada's edit", `${deckText(title)}[0] === "Second slide!"`);
await ada.send("Page.bringToFront");
for (let i = 0; i < 6; i++) await ada.key("ArrowLeft", "ArrowLeft", 37);
const left = (await ada.run(frame(box)))[0];
await bob.send("Page.bringToFront");
await bob.click(`.deckify-drawing [data-shape="${box}"] [data-paragraph]`);
await bob.drag(".deckify-move", 40, 0);
await ada.send("Page.bringToFront");
await ada.until("Bob's move", `(${frame(box)})[0] !== ${left}`);
await ada.type("@");
check(await ada.run(`${deckText(title)}[0] === "Second @slide!"`), "a collaborator moving another shape preserves the live caret");

// Bob types before a word while Ada chooses its colour.
const wordIn = (page, from, to) => page.run(`(() => {
  const run = document.querySelector('.deckify-drawing [data-shape="${title}"] [data-start]').firstChild;
  getSelection().setBaseAndExtent(run, ${from}, run, ${to});
  return new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))));
})()`);
await wordIn(ada, 0, 6);
await ada.click('[data-deckify="color"]');
await ada.until("the colours", "document.querySelectorAll('.deckify-swatch').length === 10");
await bob.send("Page.bringToFront");
await bob.click(`.deckify-drawing [data-shape="${title}"] [data-paragraph]`, 2);
await bob.until("editing", "!!document.querySelector('.deckify-drawing [contenteditable=true]')");
await wordIn(bob, 0, 0);
await bob.type("New ");
await ada.send("Page.bringToFront");
await ada.until("Bob's word", `${deckText(title)}[0] === "New Second @slide!"`);
await ada.click("[data-theme-color=accent2]");
const coloured = `[...document.querySelectorAll('.deckify-drawing [data-shape="${title}"] [data-start]')].map((run) => getComputedStyle(run).color === "rgb(237, 125, 49)" ? "[" + run.textContent + "]" : run.textContent).join("")`;
await ada.until("a coloured word", `(${coloured}).includes("[")`);
check((await ada.run(coloured)) === "New [Second] @slide!", "a colour goes on the selected word when someone types before it");
await wordIn(ada, 2, 2);
await bob.send("Page.bringToFront");
await wordIn(bob, 0, 0);
await bob.type("A ");
await ada.send("Page.bringToFront");
await ada.until("Bob's word", `${deckText(title)}[0] === "A New Second @slide!"`);
await ada.type("w");
check((await ada.run(`${deckText(title)}[0]`)) === "A Neww Second @slide!", "a caret stays in its place when someone types before it");

await wordIn(ada, 0, 1);
await ada.click('[data-deckify="color"]');
await ada.until("the colours", "document.querySelectorAll('.deckify-swatch').length === 10");
await bob.send("Page.bringToFront");
await wordIn(bob, 0, 1);
await bob.key("Backspace", "Backspace", 8);
await ada.send("Page.bringToFront");
await ada.until("no colours to choose", "!document.querySelector('.deckify-swatch') && document.querySelector('[data-deckify=color]').hasAttribute('data-disabled')");
check(true, "the colours close when someone deletes the selected text");
await ada.click(`.deckify-drawing [data-shape="${title}"] [data-paragraph]`);
await ada.until("a caret", "!document.querySelector('[data-deckify=color]').hasAttribute('data-disabled')");
await delay(200);
check(await ada.run("!document.querySelector('.deckify-swatch') && document.activeElement.isContentEditable"), "they stay closed when the text is clicked again");

// Both format the same word at about the same time, each a different way.
await bob.send("Page.bringToFront");
await bob.click(`.deckify-drawing [data-shape="${box}"] [data-paragraph]`);
await bob.click(`.deckify-drawing [data-shape="${title}"] [data-paragraph]`);
await bob.click('[data-deckify="underline"]');
await ada.send("Page.bringToFront");
await ada.key("a", "KeyA", 65, { modifiers: 4, commands: ["selectAll"] });
await ada.key("i", "KeyI", 73, { modifiers: 4 });
const both = `[...document.querySelectorAll('.deckify-drawing [data-shape="${title}"] [data-start]')].every((run) => getComputedStyle(run).fontStyle === "italic" && getComputedStyle(run).textDecorationLine === "underline")`;
await ada.until("both formats", both);
await bob.send("Page.bringToFront");
await bob.until("both formats", both);
check(true, "two people's formatting of the same text is kept for both");
const viewer = await tab(shared.replace(/&key=[0-9a-f]+/, ""));
await viewer.until("the viewer", "document.querySelector('.deckify-editor')?.dataset.mode === 'view'");
check(true, "a link without the key opens the deck view-only");

console.log(`\n${failures ? `${failures} failed` : "all passed"}`);
process.exit(failures ? 1 : 0);
