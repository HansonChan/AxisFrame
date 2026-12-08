import assert from "node:assert/strict";
import { test } from "node:test";
import { downloadJsonFile, saveExport } from "./saveExport.ts";

test("desktop export writes bytes only to the path chosen in the save dialog", async () => {
  const paths = ["C:\\Users\\Test\\renamed.json", "/tmp/selected.png", null, "/tmp/blocked.glb"];
  const requests = [];
  globalThis.isTauri = true;
  globalThis.window = {
    __TAURI_INTERNALS__: {
      invoke(command, payload, options) {
        requests.push({ command, payload, options });
        if (command === "plugin:dialog|save") return paths.shift();
        if (decodeURIComponent(options.headers.path) === "/tmp/blocked.glb") {
          throw new Error("write denied");
        }
      },
    },
  };
  try {
    const value = { title: "置物架" };
    assert.equal(await downloadJsonFile("test.json", value), "renamed.json");
    assert.deepEqual(requests[0].payload.options.filters, [{ name: "JSON", extensions: ["json"] }]);
    assert.equal(decodeURIComponent(requests[1].options.headers.path), "C:\\Users\\Test\\renamed.json");
    assert.equal(new TextDecoder().decode(requests[1].payload), JSON.stringify(value, null, 2));
    assert.equal(await saveExport(new Blob([new Uint8Array([0, 255])]), "image.png"), "selected.png");
    assert.deepEqual(requests[3].payload, new Uint8Array([0, 255]));
    assert.equal(await saveExport(new Blob(["ignored"]), "cancel.xlsx"), null);
    assert.equal(requests.length, 5);
    await assert.rejects(saveExport(new Blob(["not saved"]), "model.glb"), /write denied/);
    assert.deepEqual(requests.map(({ command }) => command), [
      "plugin:dialog|save", "plugin:fs|write_file", "plugin:dialog|save", "plugin:fs|write_file",
      "plugin:dialog|save", "plugin:dialog|save", "plugin:fs|write_file",
    ]);
  } finally {
    delete globalThis.isTauri;
    delete globalThis.window;
  }
});

test("the web path generates a download link and releases its blob URL", async () => {
  const events = [];
  const anchor = {
    click() { events.push("click"); },
    remove() { events.push("remove"); },
  };
  globalThis.document = {
    createElement(tag) { assert.equal(tag, "a"); return anchor; },
    body: { appendChild(element) { assert.equal(element, anchor); events.push("append"); } },
  };
  let revoke;
  globalThis.window = { setTimeout(callback) { revoke = callback; } };
  try {
    assert.equal(await saveExport(new Blob(["contents"]), "web.json"), "web.json");
    assert.deepEqual(events, ["append", "click", "remove"]);
    assert.equal(anchor.download, "web.json");
    assert.equal(await (await fetch(anchor.href)).text(), "contents");
    revoke();
    await assert.rejects(fetch(anchor.href));
  } finally {
    delete globalThis.document;
    delete globalThis.window;
  }
});
