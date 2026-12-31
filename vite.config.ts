import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import lock from "./package-lock.json" with { type: "json" };

// CI reviews these lockfile entries. A devDependency can still ship if imported.
const production = new Set(
  Object.entries(lock.packages)
    .filter(([path, entry]) => path && !("dev" in entry && entry.dev))
    .map(([path]) => path),
);

function checkBundledPackages(): Plugin {
  return {
    name: "check-bundled-packages",
    apply: "build",
    generateBundle(_, bundle) {
      for (const chunk of Object.values(bundle)) {
        if (chunk.type !== "chunk") continue;
        for (const id of Object.keys(chunk.modules)) {
          const path = id.replaceAll("\\", "/");
          // Keep nested and scoped package paths in npm lockfile format.
          const key = path.match(/node_modules\/(?:.*\/node_modules\/)?(?:@[^/]+\/)?[^/]+/)?.[0];
          if (key && !production.has(key)) this.error(`Unreviewed package in app bundle: ${key}`);
        }
      }
    },
  };
}

export default defineConfig({
  plugins: [react(), checkBundledPackages()],
  worker: { plugins: () => [checkBundledPackages()] },
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
