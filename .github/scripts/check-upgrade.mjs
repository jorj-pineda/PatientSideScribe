// Installs the app that the last successful push to main built, sets up a
// library in it, and adds a synthetic recording. Then installs the new app over
// it. Fails if that changes any file in the library, or if the new app cannot
// unlock the library or the recording. Afterward, removing the app must leave
// the library alone.
//
// It never records, so it does not show whether the microphone permission
// survives an upgrade. Both builds can have the same version number.
//
// The older app uses the same steps, so renaming a control in them fails this
// check until main has the new name.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import {
  addRecording,
  library,
  runApp,
  setUpLibrary,
  temp,
  unlock,
  unlockLibrary,
  until,
  visitFolder,
  windows,
} from "./drive-app.mjs";

const newInstaller = process.argv[2];
const folder = windows
  ? path.join(process.env.LOCALAPPDATA, "Patient Side Scribe")
  : "/Applications/Patient Side Scribe.app";
const executable = path.join(folder, windows ? "patient-side-scribe.exe" : "Contents/MacOS/patient-side-scribe");

async function github(where) {
  const headers = { authorization: `Bearer ${process.env.GITHUB_TOKEN}` };
  const url = `${process.env.GITHUB_API_URL}/repos/${process.env.GITHUB_REPOSITORY}/actions/${where}`;
  const response = await fetch(url, { headers });
  if (!response.ok) throw new Error(`GitHub answered ${response.status} for ${where}.`);
  return response;
}

/** Only pushes to this repository count, so a fork cannot supply the app. */
async function downloadOldInstaller() {
  const query = "branch=main&event=push&status=success&per_page=1";
  const { workflow_runs: [run] } = await (await github(`workflows/ci.yml/runs?${query}`)).json();
  const { artifacts } = await (await github(`runs/${run.id}/artifacts`)).json();
  const [artifact] = artifacts.filter(({ name }) => name.endsWith(windows ? "-setup.exe" : ".dmg"));
  if (!artifact) throw new Error(`Run ${run.id} has no installer for this system.`);
  const file = path.join(temp, `old-${artifact.name}`);
  fs.writeFileSync(file, Buffer.from(await (await github(`artifacts/${artifact.id}/zip`)).arrayBuffer()));
  console.log(`Upgrading from ${run.head_sha}.`);
  return file;
}

function install(installer) {
  if (windows) {
    execFileSync(installer, ["/S"]);
    return;
  }
  const image = fs.mkdtempSync(path.join(temp, "image-"));
  execFileSync("hdiutil", ["attach", installer, "-nobrowse", "-readonly", "-mountpoint", image, "-quiet"]);
  // Finder replaces the whole app too.
  fs.rmSync(folder, { recursive: true, force: true });
  execFileSync("ditto", [path.join(image, "Patient Side Scribe.app"), folder]);
  execFileSync("hdiutil", ["detach", image, "-quiet"]);
}

async function uninstall() {
  if (!windows) {
    fs.rmSync(folder, { recursive: true });
    return;
  }
  // The uninstaller moves itself elsewhere and finishes in the background.
  execFileSync(path.join(folder, "uninstall.exe"), ["/S"]);
  await until("uninstall", () => {
    if (fs.existsSync(executable)) throw new Error("The app is still installed.");
  });
  await sleep(5000);
}

const hash = file => createHash("sha256").update(fs.readFileSync(file)).digest("hex");

/** Every file in the library and its contents, one per line. */
function snapshot() {
  return fs
    .readdirSync(library, { recursive: true, withFileTypes: true })
    .filter(entry => entry.isFile())
    .map(entry => path.join(entry.parentPath, entry.name))
    .sort()
    .map(file => `${path.relative(library, file)} ${hash(file)}`)
    .join("\n");
}

function expectSame(what, before) {
  const after = snapshot();
  if (after !== before) throw new Error(`${what} changed the library.\nBefore:\n${before}\nAfter:\n${after}`);
}

if (fs.existsSync(folder)) throw new Error("This runner already has the app.");
install(await downloadOldInstaller());
addRecording();
await runApp(executable, [...setUpLibrary, ...unlock]);
const before = snapshot();
const keyFiles = fs.readdirSync(library).filter(name => name.startsWith("library-"));
if (keyFiles.length === 0) throw new Error("The older app saved no library key files.");

// Both builds can hold the same file, so mark the old one to see it replaced.
if (windows) fs.appendFileSync(executable, "old");
const old = hash(executable);
install(newInstaller);
if (windows && hash(executable) === old) throw new Error("Setup did not replace the older app.");
expectSame("The upgrade", before);

await runApp(executable, [...unlockLibrary, ...unlock]);
console.log("After the upgrade, the library and the recording unlocked.");

const used = snapshot();
await uninstall();
expectSame("Removing the app", used);
console.log(`Removing the app kept ${used.split("\n").length} library files.`);
if (!fs.existsSync(visitFolder)) throw new Error("The recording is gone.");
// The next check adds its own.
fs.rmSync(library, { recursive: true });
process.exit();
