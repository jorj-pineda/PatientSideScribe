// Unlocks a synthetic recording in the installed app, closes the app, and looks
// for readable visit data in the library, the webview's data, the other folders
// that apps write to, and the system log.
//
// It never records or plays. Files that come and go while the app runs, memory,
// swap, and compressed copies are out of its reach.
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

if (process.env.GITHUB_ACTIONS !== "true" || process.env.RUNNER_ENVIRONMENT !== "github-hosted") {
  throw new Error("Run this script only on a GitHub-hosted Actions runner.");
}

const executable = process.argv[2];
const windows = process.platform === "win32";
const repo = fileURLToPath(new URL("../..", import.meta.url));
const identifier = "io.github.jorj-pineda.patientsidescribe";
const visitId = "9a6cc69d83fb2c276aa5a073c2a8f860";
const passphrase = "pretend hiccup diary";
const labels = {
  choose: "Unlock…",
  passphrase: "Passphrase for this recording",
  unlock: "Unlock",
  unlocked: "You stopped this recording.",
};

const library = path.join(os.homedir(), "Patient Side Scribe");
const temp = fs.realpathSync.native(os.tmpdir());
const roots = windows
  ? [library, process.env.LOCALAPPDATA, process.env.APPDATA, temp]
  : [library, path.join(os.homedir(), "Library"), path.dirname(temp), "/private/tmp"];

const texts = {
  passphrase,
  "private key": "AGE-SECRET-KEY",
  "visit record": "patient-side-scribe-visit",
  "end record": "patient-side-scribe-recording-end",
  "visit ID": visitId,
};
/** The first samples of the recording, which count up from -1000. */
const samples = Buffer.from(Int16Array.from({ length: 16 }, (_, n) => n - 1000).buffer);
const needles = [
  ...Object.entries(texts).flatMap(([name, text]) => [
    [name, Buffer.from(text, "utf8")],
    [name, Buffer.from(text, "utf16le")],
  ]),
  ["audio samples", samples],
  ["WAV format", Buffer.from("WAVEfmt ")],
];

function readableIn(bytes) {
  return new Set(needles.filter(([, needle]) => bytes.includes(needle)).map(([name]) => name));
}

/** Everything in the app's own folders, and whatever changed elsewhere. */
function scan(since) {
  const result = { found: [], webviewFiles: 0, files: 0, unreadable: [] };
  const seen = new Set();
  const visit = file => {
    if (seen.has(file)) return;
    seen.add(file);
    const own = file.includes(identifier) || file.startsWith(library);
    try {
      const stat = fs.lstatSync(file);
      if (stat.isDirectory()) {
        for (const name of fs.readdirSync(file)) visit(path.join(file, name));
        return;
      }
      if (!stat.isFile() || (!own && Math.max(stat.mtimeMs, stat.ctimeMs) < since)) return;
      const names = readableIn(fs.readFileSync(file));
      if (!file.startsWith(library)) {
        for (const name of readableIn(Buffer.from(file))) names.add(`${name} in its name`);
      }
      result.files += 1;
      if (file.includes(identifier)) result.webviewFiles += 1;
      if (names.size > 0) result.found.push(`${file}: ${[...names].join(", ")}`);
    } catch (error) {
      if (error.code === "ENOENT") return;
      if (own) throw error;
      result.unreadable.push(`${file} (${error.code})`);
    }
  };
  roots.forEach(visit);
  return result;
}

/** Proves that the scan finds each kind of data in a folder that it covers. */
function checkScan(since) {
  const folder = fs.mkdtempSync(path.join(temp, "planted-"));
  needles.forEach(([, needle], index) => {
    fs.writeFileSync(path.join(folder, `${index}.log`), Buffer.concat([Buffer.from("log: "), needle]));
  });
  const { found } = scan(since);
  needles.forEach(([name], index) => {
    const expected = path.join(path.basename(folder), `${index}.log: ${name}`);
    if (!found.some(line => line.endsWith(expected))) throw new Error(`The scan missed: ${name}`);
  });
  fs.rmSync(folder, { recursive: true });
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

async function unlockOnWindows() {
  const { chromium } = await import("playwright");
  const page = await until("connect to WebView2", async () => {
    const browser = await chromium.connectOverCDP(`http://127.0.0.1:${debuggingPort}`);
    const [found] = browser.contexts()[0].pages();
    if (!found) throw new Error("no page yet");
    return found;
  });
  await page.getByRole("button", { name: labels.choose }).click();
  await page.getByLabel(labels.passphrase, { exact: true }).fill(passphrase);
  await page.getByRole("button", { name: labels.unlock, exact: true }).click();
  await page.getByText(labels.unlocked, { exact: true }).waitFor();
}

async function unlockOnMac(pid) {
  const driver = path.join(temp, "ax");
  const source = path.join(repo, ".agents/skills/verify-patient-side-scribe/scripts/ax.swift");
  execFileSync("swiftc", [source, "-o", driver]);
  const ax = (...args) => execFileSync(driver, [String(pid), ...args], { encoding: "utf8" });
  await until("choose the recording", () => ax("press", "Button", `${labels.choose}*`));
  await until("type the passphrase", () => ax("fill", labels.passphrase, passphrase));
  await until("unlock", () => ax("press", "Button", labels.unlock));
  await until("see the unlocked recording", () => {
    if (!ax("tree").includes(labels.unlocked)) throw new Error("still locked");
  });
}

function systemLog() {
  const options = { maxBuffer: 1024 ** 3 };
  if (windows) {
    const recent = "/q:*[System[TimeCreated[timediff(@SystemTime) <= 1200000]]]";
    return execFileSync("wevtutil", ["qe", "Application", recent, "/f:text"], options);
  }
  const ours = 'process == "patient-side-scribe" OR process BEGINSWITH "com.apple.WebKit"';
  const args = ["show", "--last", "20m", "--info", "--debug", "--predicate", ours];
  const log = execFileSync("/usr/bin/log", args, options);
  if (!log.includes("patient-side-scribe")) throw new Error("The system log has no app entries.");
  return log;
}

const debuggingPort = 9222;
const since = Date.now() - 2000;
if (fs.existsSync(library)) throw new Error("This runner already has a library.");
checkScan(since);
fs.cpSync(path.join(repo, "fixtures/synthetic-recording", visitId), path.join(library, "visits", visitId), {
  recursive: true,
});

const printed = path.join(temp, "patient-side-scribe-output");
const output = fs.openSync(printed, "w");
const app = spawn(executable, {
  stdio: ["ignore", output, output],
  env: {
    ...process.env,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${debuggingPort}`,
  },
});
const closed = new Promise((resolve, reject) => app.once("error", reject).once("exit", resolve));
try {
  await Promise.race([
    windows ? unlockOnWindows() : unlockOnMac(app.pid),
    closed.then(code => {
      throw new Error(`The app exited with ${code}.`);
    }),
  ]);
  console.log("The installed app unlocked the synthetic recording.");
  // Lets the webview save what it wants to keep.
  await sleep(5000);
  // Without /F, this closes the window as a patient would.
  if (windows) execFileSync("taskkill", ["/PID", String(app.pid)]);
  else app.kill();
  await Promise.race([
    closed,
    sleep(30_000, undefined, { ref: false }).then(() => {
      throw new Error("The app did not close.");
    }),
  ]);
} finally {
  app.kill("SIGKILL");
}
// Helper processes write their last files after the app is gone.
await sleep(5000);

const { found, files, webviewFiles, unreadable } = scan(since);
for (const name of readableIn(systemLog())) found.push(`system log: ${name}`);
console.log(`Scanned the system log and ${files} files, ${webviewFiles} of them in the app's own data folders.`);
if (unreadable.length > 0) {
  console.log(`Could not read ${unreadable.length} paths outside the app's folders:\n${unreadable.join("\n")}`);
}
if (webviewFiles === 0) throw new Error("The webview left no data, so its folder may have moved.");
if (found.length > 0) throw new Error(`Readable visit data:\n${found.join("\n")}`);
console.log("No readable visit data found.");
process.exit();
