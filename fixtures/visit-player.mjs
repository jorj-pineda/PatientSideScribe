import assert from "node:assert/strict";
import { chromium } from "playwright";
import { createServer } from "vite";
import { checkModelSetup } from "./model-setup.mjs";
import { checkRecordingConsent } from "./recording-consent.mjs";
import { checkTranscription } from "./transcription.mjs";

const server = await createServer({ server: { port: 0, hmr: false } });
let browser;
try {
  await server.listen();
  browser = await chromium.launch();
  const page = await browser.newPage({ baseURL: server.resolvedUrls.local[0] });
  page.setDefaultTimeout(15_000);
  const errors = [];
  page.on("pageerror", error => {
    console.error(error);
    errors.push(error);
  });

  await page.goto("/fixtures/visit-player.html");
  await page.waitForFunction(() => {
    const output = document.querySelector("output");
    return output && output.textContent !== "Running";
  });
  assert.equal(await page.locator("output").textContent(), "Passed");
  assert.equal(errors.length, 0);
  console.log("Visit player seek regression passed");
  await checkRecordingConsent(page);
  const modelPage = await browser.newPage({ baseURL: server.resolvedUrls.local[0] });
  modelPage.setDefaultTimeout(15_000);
  modelPage.on("pageerror", error => errors.push(error));
  await checkModelSetup(modelPage);
  const transcriptPage = await browser.newPage({ baseURL: server.resolvedUrls.local[0] });
  transcriptPage.setDefaultTimeout(15_000);
  transcriptPage.on("pageerror", error => errors.push(error));
  await checkTranscription(transcriptPage);
  assert.equal(errors.length, 0);
} finally {
  await Promise.all([browser?.close(), server.close()]);
}
