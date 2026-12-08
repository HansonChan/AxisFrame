import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { builtInTemplateDefinitions } from "./projectTemplates.ts";

const source = JSON.parse(readFileSync(new URL("../../../sample/projects/AxisFrame_projects_20260724.json", import.meta.url), "utf8"));

test("the four shipped samples are offline structure templates, not personal projects", () => {
  const templates = builtInTemplateDefinitions(source.projects);
  assert.deepEqual(templates.map((item) => item.id), [
    "builtin-single-shelf", "builtin-double-shelf", "builtin-pegboard", "builtin-display-shelf",
  ]);
  assert.deepEqual(templates.map((item) => item.name.zh), ["单层置物架", "双层置物架", "洞洞板支架", "手办架"]);
  for (const template of templates) {
    assert(!template.custom);
    assert(template.snapshot.addedParts.length > 0);
    assert(template.dimensions.width > 0);
  }
});

test("a missing or malformed public sample fails visibly instead of becoming an empty template", () => {
  assert.throws(() => builtInTemplateDefinitions(source.projects.slice(1)), /builtin template|built-in template/);
  const broken = structuredClone(source.projects);
  delete broken[0].snapshot.addedParts;
  assert.throws(() => builtInTemplateDefinitions(broken), /single-shelf/);
});
