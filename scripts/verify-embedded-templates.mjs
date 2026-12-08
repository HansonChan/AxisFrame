import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { brotliDecompressSync } from "node:zlib";

const [executable, cargoBuildDir] = process.argv.slice(2);
assert(executable && cargoBuildDir, "Pass the installed executable and its Cargo release build directory");
const source = readFileSync("sample/projects/AxisFrame_projects_20260724.json");
const assetNames = readdirSync("dist/assets").filter((name) => /^AxisFrame_projects_.*\.json$/.test(name));
assert.equal(assetNames.length, 1, "Expected exactly one generated template JSON");
const [assetName] = assetNames;
assert(readFileSync(join("dist/assets", assetName)).equals(source), "Vite asset does not match the source");

const generatedEntries = readdirSync(cargoBuildDir, { recursive: true, withFileTypes: true });
const generatedTemplate = generatedEntries
  .filter((entry) => entry.isFile() && entry.name.endsWith(".json")
    && entry.parentPath.split(/[\\/]/).at(-1) === "tauri-codegen-assets")
  .map((entry) => readFileSync(join(entry.parentPath, entry.name)))
  .find((bytes) => {
    if (bytes.equals(source)) return true;
    try { return brotliDecompressSync(bytes).equals(source); }
    catch { return false; }
  });
assert(generatedTemplate, "Tauri generated assets do not contain the original template JSON");
const installedBinary = readFileSync(executable);
assert(installedBinary.includes(generatedTemplate), "Installed executable is missing the template payload");
assert(installedBinary.includes(Buffer.from(`/assets/${assetName}`)), "Installed executable is missing the template asset path");
assert.equal(JSON.parse(source).projects.length, 4);
console.log(`Installed executable contains all four templates at /assets/${assetName} (${source.length} source bytes)`);
