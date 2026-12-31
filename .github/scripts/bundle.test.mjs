import assert from "node:assert/strict";
import { test } from "node:test";
import { build } from "vite";

test("rejects a lazy import of a development package in the app", async () => {
  const client = "/node_modules/tool/node_modules/@example/client/index.js";
  await assert.rejects(
    build({
      logLevel: "silent",
      build: { write: false },
      plugins: [{
        name: "simulate-bundled-client",
        enforce: "pre",
        transform(code, id) {
          if (id.endsWith("/src/main.tsx")) return code + '\nimport("test-client");';
        },
        resolveId(id) {
          if (id === "test-client") return client;
        },
        load(id) {
          if (id === client) return "console.log('synthetic client');";
        },
      }],
    }),
    /Unreviewed package in app bundle: node_modules\/tool\/node_modules\/@example\/client/,
  );
});

test("rejects a development package bundled as a web worker", async () => {
  await assert.rejects(
    build({
      logLevel: "silent",
      build: { write: false },
      plugins: [{
        name: "simulate-worker",
        enforce: "pre",
        transform(code, id) {
          if (id.endsWith("/src/main.tsx")) {
            return code + '\nimport Worker from "../.github/scripts/test-worker.mjs?worker"; new Worker();';
          }
        },
      }],
    }),
    /Unreviewed package in app bundle: node_modules\/vite/,
  );
});
