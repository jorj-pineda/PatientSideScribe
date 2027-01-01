// Opens the installed app three times and unlocks a synthetic recording each
// time. It closes the app, then kills it, then deletes the recording. After each
// run it looks for readable visit data in the library, the webview's data, the
// other folders that apps write to, and the system log.
//
// It never records or plays. Files that come and go while the app runs, memory,
// swap, and compressed copies are out of its reach. On Windows it reads only the
// Application event log. macOS closes the app with SIGTERM, Windows by closing
// its window. Paths outside the app's known folders that stay unreadable are
// listed and do not fail the check.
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
// What to do in the app, with the names from src/i18n.ts.
const unlock = [
  ["press", "Unlock…*"],
  ["fill", "Passphrase for this recording", passphrase],
  ["press", "Unlock"],
  ["see", "You stopped this recording."],
];
const unlockAndDelete = [
  ...unlock,
  ["press", "Delete recording…"],
  ["press", "Delete recording"],
  ["see", "Recording deleted."],
];

// Windows can shorten these paths, and the scan compares them.
const real = folder => fs.realpathSync.native(folder);
const library = path.join(real(os.homedir()), "Patient Side Scribe");
const visitFolder = path.join(library, "visits", visitId);
const temp = real(os.tmpdir());
const appData = windows
  ? [process.env.LOCALAPPDATA, process.env.APPDATA].map(real)
  : [path.join(real(os.homedir()), "Library")];
const roots = [library, ...appData, windows ? temp : path.dirname(temp)];
if (!windows) roots.push("/private/tmp");
/** What the app prints goes here. */
const printed = path.join(temp, "patient-side-scribe-output");
const webviewData = windows
  ? path.join(appData[0], identifier, "EBWebView")
  : path.join(appData[0], "WebKit", identifier);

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
];

function readableIn(bytes) {
  const names = new Set(needles.filter(([, needle]) => bytes.includes(needle)).map(([name]) => name));
  for (let at = bytes.indexOf("RIFF"); at >= 0; at = bytes.indexOf("RIFF", at + 1)) {
    if (bytes.toString("latin1", at + 8, at + 12) === "WAVE") names.add("WAV audio");
  }
  return [...names];
}

function isInside(folder, file) {
  return file === folder || file.startsWith(folder + path.sep);
}

/** Everything in the app's own folders, and whatever changed elsewhere. */
function scanOnce(since) {
  const result = { read: [], found: [], fromWebview: 0, unreadable: [], ownUnreadable: [] };
  const seen = new Set();
  const visit = file => {
    if (seen.has(file)) return;
    seen.add(file);
    const own = isInside(library, file) || file === printed || file.includes(identifier);
    // The library names the visit's folder after the visit.
    const name = isInside(visitFolder, file) ? file.slice(visitFolder.length) : file;
    const report = names => {
      if (names.length > 0) result.found.push(`${file}: ${names.join(", ")}`);
    };
    try {
      const stat = fs.lstatSync(file);
      report(readableIn(Buffer.from(name)).map(what => `${what} in its name`));
      if (stat.isDirectory()) {
        for (const entry of fs.readdirSync(file)) visit(path.join(file, entry));
        return;
      }
      const changed = Math.max(stat.mtimeMs, stat.ctimeMs) >= since;
      if (!stat.isFile() || (!own && !changed)) return;
      report(readableIn(fs.readFileSync(file)));
      result.read.push(file);
      if (changed && isInside(webviewData, file)) result.fromWebview += 1;
    } catch (error) {
      if (error.code === "ENOENT" && !roots.includes(file)) return;
      (own || roots.includes(file) ? result.ownUnreadable : result.unreadable).push(`${file} (${error.code})`);
    }
  };
  roots.forEach(visit);
  return result;
}

/** Tries again while another process holds a file, but never drops a finding. */
async function scan(since) {
  let result = scanOnce(since);
  for (let retry = 0; retry < 3; retry += 1) {
    if (result.found.length > 0) return result;
    if (result.unreadable.length + result.ownUnreadable.length === 0) break;
    await sleep(5000);
    result = scanOnce(since);
  }
  if (result.found.length > 0) return result;
  if (result.ownUnreadable.length > 0) throw new Error(`Could not read:\n${result.ownUnreadable.join("\n")}`);
  return result;
}

/** Proves that the scan finds each kind of data under every root. */
function checkScan(since) {
  const wav = Buffer.concat([Buffer.from("RIFF"), Buffer.alloc(4), Buffer.from("WAVE")]);
  const planted = [...needles, ["WAV audio", wav]];
  const folders = roots.map(root => fs.mkdtempSync(path.join(root, "planted-")));
  const expected = folders.flatMap(folder => {
    const named = path.join(folder, passphrase);
    fs.mkdirSync(named);
    const contents = planted.map(([name, bytes], index) => {
      const file = path.join(folder, `${index}.log`);
      fs.writeFileSync(file, Buffer.concat([Buffer.from("log: "), bytes]));
      return `${file}: ${name}`;
    });
    return [`${named}: passphrase in its name`, ...contents];
  });
  const { found } = scanOnce(since);
  const missed = expected.filter(line => !found.includes(line));
  if (missed.length > 0) throw new Error(`The scan missed:\n${missed.join("\n")}`);
  for (const folder of folders) fs.rmSync(folder, { recursive: true });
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

function driveOnWindows(pid, steps) {
  const driver = path.join(repo, ".github/scripts/drive-app.ps1");
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", driver, String(pid)];
  const env = { ...process.env, APP_STEPS: JSON.stringify(steps) };
  execFileSync("powershell.exe", args, { stdio: "inherit", env });
}

async function driveOnMac(pid, steps) {
  const driver = path.join(temp, "ax");
  const source = path.join(repo, ".agents/skills/verify-patient-side-scribe/scripts/ax.swift");
  if (!fs.existsSync(driver)) execFileSync("swiftc", [source, "-o", driver]);
  const ax = (...args) => execFileSync(driver, [String(pid), ...args], { encoding: "utf8" });
  for (const [action, name, value] of steps) {
    await until(`${action} ${name}`, () => {
      if (action === "press") ax("press", "Button", name);
      else if (action === "fill") ax("fill", name, value);
      else if (!ax("tree").includes(name)) throw new Error("not there yet");
    });
  }
}

function systemLog(since) {
  const options = { maxBuffer: 1024 ** 3 };
  if (windows) {
    const recent = "/q:*[System[TimeCreated[timediff(@SystemTime) <= 1200000]]]";
    return execFileSync("wevtutil", ["qe", "Application", recent, "/f:text"], options);
  }
  const ours = 'process == "patient-side-scribe" OR process BEGINSWITH "com.apple.WebKit"';
  const start = `@${Math.floor(since / 1000)}`;
  const args = ["show", "--start", start, "--info", "--debug", "--predicate", ours];
  const log = execFileSync("/usr/bin/log", args, options);
  if (!log.includes("patient-side-scribe")) throw new Error("The system log has no app entries.");
  return log;
}

const since = Date.now() - 2000;
if (fs.existsSync(library)) throw new Error("This runner already has a library.");
const fixture = path.join(repo, "fixtures/synthetic-recording", visitId);
fs.cpSync(fixture, visitFolder, { recursive: true });
checkScan(since);

/** Without /F, this closes the window as a patient would. */
function close(app) {
  if (windows) execFileSync("taskkill", ["/PID", String(app.pid)]);
  else if (!app.kill()) throw new Error("The app was already gone.");
}

function forceQuit(app) {
  if (!app.kill("SIGKILL")) throw new Error("The app was already gone.");
}

/** Runs the app once. Returns when it started. */
async function use(steps, end) {
  const output = fs.openSync(printed, "w");
  const launched = Date.now();
  const app = spawn(executable, { stdio: ["ignore", output, output] });
  const closed = new Promise((resolve, reject) => app.once("error", reject).once("exit", resolve));
  try {
    await Promise.race([
      windows ? driveOnWindows(app.pid, steps) : driveOnMac(app.pid, steps),
      closed.then(code => {
        throw new Error(`The app exited with ${code}.`);
      }),
    ]);
    // Lets the webview save what it wants to keep.
    await sleep(5000);
    if (app.exitCode !== null || app.signalCode !== null) throw new Error("The app ended by itself.");
    end(app);
    await Promise.race([
      closed,
      sleep(30_000, undefined, { ref: false }).then(() => {
        throw new Error("The app did not close.");
      }),
    ]);
  } finally {
    app.kill("SIGKILL");
    fs.closeSync(output);
  }
  // Helper processes write their last files after the app is gone.
  await sleep(5000);
  return launched;
}

/** Fails on readable data, or if one of these files was not scanned. */
async function audit(what, launched, visitFiles) {
  const { read, found, fromWebview, unreadable } = await scan(launched);
  for (const name of readableIn(systemLog(launched))) found.push(`system log: ${name}`);
  const missing = [printed, ...visitFiles].filter(file => !read.includes(file));
  console.log(`${what}: scanned the system log and ${read.length} files, ${fromWebview} written by the webview in this run.`);
  if (found.length > 0) throw new Error(`Readable visit data:\n${found.join("\n")}`);
  if (missing.length > 0) throw new Error(`Not scanned:\n${missing.join("\n")}`);
  if (unreadable.length > 0) {
    console.log(`Incomplete: ${unreadable.length} paths outside the app's known folders stayed unreadable:`);
    console.log(unreadable.join("\n"));
  }
  console.log("No readable visit data in the files that were scanned.");
  return fromWebview;
}

const visitFiles = fs.readdirSync(fixture).map(name => path.join(visitFolder, name));
const fromWebview = await audit("Unlocked and closed", await use(unlock, close), visitFiles);
if (fromWebview === 0) throw new Error(`The webview wrote nothing in ${webviewData}.`);

await audit("Killed while unlocked", await use(unlock, forceQuit), visitFiles);

const launched = await use(unlockAndDelete, close);
if (fs.existsSync(visitFolder)) throw new Error("The app did not delete the recording's folder.");
await audit("Deleted", launched, []);
process.exit();
