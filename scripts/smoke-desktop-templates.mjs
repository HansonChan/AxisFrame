import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";

// The Windows CI runner enables its private WebView2 loopback debugger
// for the installed app only; the release itself has no debugging flag.
const targetList = "http://127.0.0.1:9222/json/list";
let page;
for (let i = 0; i < 80 && !page; i++) {
  try {
    const targets = await (await fetch(targetList, { signal: AbortSignal.timeout(1000) })).json();
    page = targets.find(({ type, url }) => type === "page" && /^https?:\/\/tauri\.localhost\//.test(url));
  } catch {
    // The process may still be starting.
  }
  if (!page) await delay(250);
}
assert(page?.webSocketDebuggerUrl, "Installed AxisFrame WebView2 page not found");

async function checkTemplatesInPage() {
  async function until(description, read) {
    for (let i = 0; i < 50; i++) {
      const result = read();
      if (result) return result;
      await new Promise((resolve) => setTimeout(resolve, 200));
    }
    throw new Error(description);
  }
  const openCreate = () => [...document.querySelectorAll(".app-nav button")]
    .find((button) => /^(创建|CREATE)$/.test(button.textContent.trim()));
  (await until("Create button did not load", openCreate)).click();
  const cards = await until("Four built-in cards did not load", () => {
    const entries = [...document.querySelectorAll("[data-template-id^='builtin-']")];
    return entries.length === 4 && entries.map((element) => element.dataset.templateId).sort();
  });
  const sourceUrl = await until("Template JSON resource was not requested", () =>
    performance.getEntriesByType("resource").find(({ name }) => /\/AxisFrame_projects_.*\.json$/.test(name))?.name);
  if (new URL(sourceUrl).origin !== location.origin) throw new Error("Templates are not bundled with the app");
  const response = await fetch(sourceUrl);
  const backup = await response.json();
  if (!response.ok || backup.schemaVersion !== 2 || backup.projects.length !== 4) {
    throw new Error("Invalid embedded template backup");
  }
  const scenarios = [
    ["single-shelf", "project-1784709260529"],
    ["double-shelf", "project-1784879755949"],
    ["pegboard", "project-1784776783692"],
    ["display-shelf", "project-1784804315711"],
  ];
  for (const [template, projectId] of scenarios) {
    const source = backup.projects.find((project) => project.id === projectId);
    const selector = `[data-template-id="builtin-${template}"] button.primary-button`;
    (await until(`Could not use ${template}`, () => document.querySelector(selector))).click();
    await until(`${template} did not create the expected editable project`, () => {
      const draft = JSON.parse(localStorage.getItem("axisframe-project-v1") ?? "null");
      const currentId = localStorage.getItem("axisframe-current-project-id");
      return draft && currentId && currentId !== projectId
        && JSON.stringify(draft.dimensions) === JSON.stringify(source.snapshot.dimensions)
        && draft.addedParts.length === source.snapshot.addedParts.length
        && draft.deletedIds.length === source.snapshot.deletedIds.length
        && !document.querySelector(".template-picker-dialog");
    });
    if (template !== "display-shelf") openCreate().click();
  }
  return { cards, source: new URL(sourceUrl).pathname, created: scenarios.length };
}

const ws = new WebSocket(page.webSocketDebuggerUrl);
const outcome = await new Promise((resolve, reject) => {
  const timeout = setTimeout(() => reject(new Error("WebView2 template smoke check timed out")), 75000);
  const finish = (callback, value) => { clearTimeout(timeout); callback(value); };
  ws.addEventListener("error", () => finish(reject, new Error("Could not connect to the local WebView2 debugger")), { once: true });
  ws.addEventListener("open", () => ws.send(JSON.stringify({
    id: 1,
    method: "Runtime.evaluate",
    params: { expression: `(${checkTemplatesInPage.toString()})()`, awaitPromise: true, returnByValue: true },
  })), { once: true });
  ws.addEventListener("message", ({ data }) => {
    const { id, result, error } = JSON.parse(data);
    if (id !== 1) return;
    if (error || result.exceptionDetails) finish(reject, new Error(JSON.stringify(error ?? result.exceptionDetails)));
    else finish(resolve, result.result.value);
  });
}).finally(() => ws.close());
assert.equal(outcome.created, 4);
console.log("Installed desktop smoke check:", outcome);
