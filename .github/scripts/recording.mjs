// Lets the network and offline checks use a synthetic recording in the installed app:
//   node recording.mjs add            before the app starts
//   node recording.mjs delete <pid>   unlocks and deletes it in the running app
//   node recording.mjs remove         removes the library that "add" made
import fs from "node:fs";
import { addRecording, drive, library, macDriver, unlockAndDelete, visitFolder, windows } from "./drive-app.mjs";

const [action, pid] = process.argv.slice(2);
if (action === "add") {
  // Compiling takes a while, so it must not use up the time on watch.
  if (!windows) macDriver();
  addRecording();
} else if (action === "delete" && Number(pid) > 0) {
  await drive(Number(pid), unlockAndDelete);
  if (fs.existsSync(visitFolder)) throw new Error("The app did not delete the recording's folder.");
  console.log("The app unlocked and deleted the recording.");
} else if (action === "remove") {
  fs.rmSync(library, { recursive: true });
} else {
  throw new Error("Use add, delete <pid>, or remove.");
}
