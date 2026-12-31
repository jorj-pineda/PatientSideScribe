// Fails if package-lock.json gains a production package that nobody has reviewed.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

// Before you add a package, check that it opens no network connections.
const reviewed = new Set(["@tauri-apps/api", "react", "react-dom", "scheduler"]);

function findUnreviewed(lock) {
  if (!lock.packages?.[""]) throw new Error("package-lock.json has no package list.");
  const root = lock.packages[""];
  const direct = { ...root.dependencies, ...root.optionalDependencies };
  for (const name of Object.keys(direct)) {
    const entry = lock.packages[`node_modules/${name}`];
    if (!entry || entry.dev) throw new Error(`Missing production entry for ${name}`);
  }
  return Object.entries(lock.packages)
    .filter(([path, entry]) => path !== "" && !entry.dev)
    .filter(([path, entry]) => {
      // npm records the real name when a package is installed under an alias.
      const name = entry.name ?? path.split("node_modules/").at(-1);
      // The address catches a git, file, or other source that uses a reviewed name.
      const registry = `https://registry.npmjs.org/${name}/-/`;
      return !reviewed.has(name) || !entry.resolved?.startsWith(registry);
    })
    .map(([path, entry]) => `${path} (${entry.resolved ?? "no address"})`);
}

const lock = JSON.parse(readFileSync(new URL("../../package-lock.json", import.meta.url), "utf8"));
const url = (name) => `https://registry.npmjs.org/${name}/-/${name}-1.0.0.tgz`;
const withPackage = (path, entry) => ({ packages: { ...lock.packages, [path]: entry } });

const rejected = {
  "a transitive package": ["node_modules/axios", { resolved: url("axios") }],
  "a nested package": ["node_modules/react-dom/node_modules/ws", { resolved: url("ws") }],
  "an alias with a reviewed name": ["node_modules/react", { name: "axios", resolved: url("axios") }],
  "a git source with a reviewed name": ["node_modules/react", { resolved: "git+ssh://git@example.com/react.git#1" }],
  "a local package": ["packages/client", { name: "react" }],
  "an optional package": ["node_modules/ws", { optional: true, resolved: url("ws") }],
  "a package shared with development tools": ["node_modules/ws", { devOptional: true, resolved: url("ws") }],
};

for (const [name, [path, entry]] of Object.entries(rejected)) {
  test(`rejects ${name}`, () => {
    const found = findUnreviewed(withPackage(path, entry));
    assert.equal(found.length, 1);
    assert.ok(found[0].startsWith(`${path} (`));
  });
}

test("every production package in package-lock.json is reviewed", () => {
  assert.deepEqual(findUnreviewed(lock), []);
});

test("ignores development tools", () => {
  assert.deepEqual(findUnreviewed(withPackage("node_modules/ws", { dev: true, resolved: url("ws") })), []);
});

test("refuses a lockfile without a package list", () => {
  assert.throws(() => findUnreviewed({ lockfileVersion: 1, dependencies: {} }));
});

test("refuses a production dependency marked as development only", () => {
  const react = lock.packages["node_modules/react"];
  assert.throws(() => findUnreviewed(withPackage("node_modules/react", { ...react, dev: true })),
    /Missing production entry for react/);
});
