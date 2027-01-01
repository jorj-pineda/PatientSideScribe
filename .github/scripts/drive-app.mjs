// Adds a synthetic recording to this runner's library and uses it in the
// installed app, through each system's accessibility interface.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

// The app keeps its library in the real home folder.
if (process.env.GITHUB_ACTIONS !== "true" || process.env.RUNNER_ENVIRONMENT !== "github-hosted") {
  throw new Error("Run this script only on a GitHub-hosted Actions runner.");
}

export const windows = process.platform === "win32";
export const visitId = "9a6cc69d83fb2c276aa5a073c2a8f860";
export const passphrase = "pretend hiccup diary";

// What to do in the app, with the names from src/i18n.ts.
const submitPassphrase = [
  ["fill", "Passphrase for this recording", passphrase],
  ["press", "Unlock"],
  ["see", "You stopped this recording."],
];
export const unlock = [["press", "Unlock…*"], ...submitPassphrase];
export const closeAndReopen = [
  ...unlock,
  ["press", "Close recording"],
  ["see", "Recording closed."],
  ["press", "Unlock…*"],
  ["fill", "Passphrase for this recording", passphrase + " typo"],
  ["press", "Unlock"],
  ["see", "The recording did not unlock. Check the passphrase and try again. If you are sure it is right, the key file may be damaged."],
  ...submitPassphrase,
];
export const unlockAndDelete = [
  ...unlock,
  ["press", "Delete recording…"],
  ["press", "Delete recording"],
  ["see", "Recording deleted."],
];

const repo = fileURLToPath(new URL("../..", import.meta.url));
// Windows can shorten these paths, and callers compare them.
export const home = fs.realpathSync.native(os.homedir());
export const temp = fs.realpathSync.native(os.tmpdir());
export const library = path.join(home, "Patient Side Scribe");
export const visitFolder = path.join(library, "visits", visitId);

/** Returns the recording's files. */
export function addRecording() {
  if (fs.existsSync(library)) throw new Error("This runner already has a library.");
  const fixture = path.join(repo, "fixtures/synthetic-recording", visitId);
  fs.cpSync(fixture, visitFolder, { recursive: true });
  return fs.readdirSync(fixture).map(name => path.join(visitFolder, name));
}

export async function drive(pid, steps) {
  if (windows) driveOnWindows(pid, steps);
  else await driveOnMac(pid, steps);
}

function driveOnWindows(pid, steps) {
  const driver = path.join(repo, ".github/scripts/drive-app.ps1");
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", driver, String(pid)];
  const env = { ...process.env, APP_STEPS: JSON.stringify(steps) };
  execFileSync("powershell.exe", args, { stdio: "inherit", env });
}

/** Compiles the macOS driver once. */
export function macDriver() {
  const driver = path.join(temp, "ax");
  const source = path.join(repo, ".agents/skills/verify-patient-side-scribe/scripts/ax.swift");
  if (!fs.existsSync(driver)) execFileSync("swiftc", [source, "-o", driver]);
  return driver;
}

async function driveOnMac(pid, steps) {
  const driver = macDriver();
  const ax = (...args) => execFileSync(driver, [String(pid), ...args], { encoding: "utf8" });
  for (const [action, name, value] of steps) {
    await until(`${action} ${name}`, () => {
      if (action === "press") ax("press", "Button", name);
      else if (action === "fill") ax("fill", name, value);
      else if (!ax("tree").includes(name)) throw new Error("not there yet");
    });
  }
}

async function until(what, attempt) {
  const deadline = Date.now() + 60_000;
  for (;;) {
    try {
      return await attempt();
    } catch (error) {
      if (Date.now() > deadline) throw new Error(`Timed out: ${what}`, { cause: error });
      await sleep(500);
    }
  }
}
