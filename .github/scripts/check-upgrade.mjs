// Installs the app that an earlier push to main built, sets up a library in it,
// and adds a synthetic recording. Then installs the new app over it. Fails if
// that changes any file in the library, or if the new app cannot unlock the
// library or the recording. Afterward, removing the app must leave the library
// alone. On macOS that only deletes the app, as a patient would.
//
// It never records, so it does not show whether the microphone permission
// survives an upgrade. Both builds can have the same version number. Setup runs
// without its window on Windows.
//
// The older app uses the same steps, so renaming a control in them fails this
// check on the pull request and on the first push to main. The next push passes,
// because CI uploads the installers before this check and a failed run counts.
// That can hide a real failure too, so explain a failure on main before the next
// merge. Pull requests run this only with "[installers]" in the title.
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
const token = process.env.GITHUB_TOKEN;
// The apps and installers started below would inherit it.
delete process.env.GITHUB_TOKEN;
const folder = windows
  ? path.join(process.env.LOCALAPPDATA, "Patient Side Scribe")
  : "/Applications/Patient Side Scribe.app";
const executable = path.join(folder, windows ? "patient-side-scribe.exe" : "Contents/MacOS/patient-side-scribe");

async function github(where) {
  const headers = { authorization: `Bearer ${token}` };
  const url = `${process.env.GITHUB_API_URL}/repos/${process.env.GITHUB_REPOSITORY}/actions/${where}`;
  const response = await fetch(url, { headers });
  if (!response.ok) throw new Error(`GitHub answered ${response.status} for ${where}.`);
  return response;
}

/** Only pushes to this repository count, so a fork cannot supply the app. */
async function downloadOldInstaller() {
  const query = "branch=main&event=push&status=completed&per_page=20";
  const { workflow_runs: runs } = await (await github(`workflows/ci.yml/runs?${query}`)).json();
  // Running an old build again must not test a downgrade.
  const earlier = runs.filter(run => run.run_number < Number(process.env.GITHUB_RUN_NUMBER));
  for (const run of earlier) {
    const { artifacts } = await (await github(`runs/${run.id}/artifacts`)).json();
    const artifact = artifacts.find(
      ({ name, expired }) => !expired && name.endsWith(windows ? "-setup.exe" : ".dmg"),
    );
    if (!artifact) continue;
    const file = path.join(temp, `old-${artifact.name}`);
    fs.writeFileSync(file, Buffer.from(await (await github(`artifacts/${artifact.id}/zip`)).arrayBuffer()));
    console.log(`Upgrading from ${run.head_sha}.`);
    return file;
  }
  // GitHub deletes installers after 90 days. This run uploaded new ones.
  throw new Error("No earlier push to main has an installer. The next push to main will have one.");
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
    if (fs.existsSync(folder)) throw new Error(`Still installed: ${fs.readdirSync(folder).join(", ")}`);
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
expectSame("The new app", before);
console.log("After the upgrade, the library and the recording unlocked.");

await uninstall();
expectSame("Removing the app", before);
console.log(`Removing the app kept ${before.split("\n").length} library files.`);
if (!fs.existsSync(visitFolder)) throw new Error("The recording is gone.");
// The next check adds its own.
fs.rmSync(library, { recursive: true });
process.exit();
