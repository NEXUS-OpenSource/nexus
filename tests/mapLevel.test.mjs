import test from "node:test";
import assert from "node:assert/strict";

import {
  readSavedMapMode,
  saveMapMode,
  shouldApplyAutoMapMode,
} from "../src/lib/mapLevel.js";

function createStorage(initial = {}) {
  const values = new Map(Object.entries(initial));

  return {
    getItem(key) {
      return values.get(key) ?? null;
    },
    setItem(key, value) {
      values.set(key, value);
    },
  };
}

test("restores a valid saved map level", () => {
  const storage = createStorage({
    "nexus.map.level.project-1": "module-3",
  });

  assert.equal(readSavedMapMode("project-1", storage), "module-3");
});

test("ignores an invalid saved map level", () => {
  const storage = createStorage({
    "nexus.map.level.project-1": "invalid",
  });

  assert.equal(readSavedMapMode("project-1", storage), null);
});

test("saves the selected map level for its project", () => {
  const storage = createStorage();

  saveMapMode("project-1", "file", storage);

  assert.equal(readSavedMapMode("project-1", storage), "file");
});

test("automatic depth does not override a manual selection", () => {
  assert.equal(shouldApplyAutoMapMode(true, true), false);
  assert.equal(shouldApplyAutoMapMode(true, false), true);
  assert.equal(shouldApplyAutoMapMode(false, false), false);
});
