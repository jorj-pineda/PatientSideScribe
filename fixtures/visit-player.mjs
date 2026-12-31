import assert from "node:assert/strict";
import { chromium } from "playwright";
import { createServer } from "vite";
import { checkLibraryKey } from "./library-key.mjs";
import { checkModelSetup } from "./model-setup.mjs";
import { checkRecordingConsent } from "./recording-consent.mjs";
import { transcriptionChecks } from "./transcription.mjs";

const server = await createServer({ server: { port: 0, hmr: false } });
let browser;
try {
  await server.listen();
  browser = await chromium.launch();
  const errors = [];
  async function newPage() {
    const page = await browser.newPage({ baseURL: server.resolvedUrls.local[0] });
    page.setDefaultTimeout(15_000);
    page.on("pageerror", error => {
      console.error(error);
      errors.push(error);
    });
    return page;
  }

  const player = await newPage();
  await player.goto("/fixtures/visit-player.html");
  await player.waitForFunction(() => {
    const output = document.querySelector("output");
    return output && output.textContent !== "Running";
  });
  assert.equal(await player.locator("output").textContent(), "Passed");
  assert.equal(errors.length, 0);
  console.log("Visit player seek regression passed");
  const checks = [
    checkRecordingConsent,
    checkModelSetup,
    ...transcriptionChecks,
    checkLibraryKey,
  ];
  await Promise.all(checks.map(async check => check(await newPage())));
  assert.equal(errors.length, 0);
} finally {
  await Promise.all([browser?.close(), server.close()]);
}
