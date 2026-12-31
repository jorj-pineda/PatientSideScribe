import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { stat } from "node:fs/promises";
import overlap from "./overlap.json" with { type: "json" };
import whisper from "./whisper.json" with { type: "json" };

const catalogs = [whisper, overlap];

async function verify(model, path) {
  const file = await stat(path);
  if (!file.isFile() || file.size !== model.bytes) return false;

  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex") === model.sha256;
}

const [id, path] = process.argv.slice(2);
const catalog = catalogs.find(({ candidates }) => candidates.some(model => model.id === id));
const model = catalog?.candidates.find(candidate => candidate.id === id);
if (!model || !path || process.argv.length !== 4) {
  const ids = catalogs.flatMap(({ candidates }) => candidates.map(model => model.id)).join("|");
  console.error(`Usage: node models/verify.mjs <${ids}> <local-file>`);
  process.exitCode = 2;
} else {
  try {
    if (await verify(model, path)) {
      console.log(`Verified ${model.name} against revision ${catalog.revision}.`);
    } else {
      console.error(`File does not match ${model.name}. Check the size and SHA-256.`);
      process.exitCode = 1;
    }
  } catch {
    console.error("Could not read the local model file.");
    process.exitCode = 1;
  }
}
