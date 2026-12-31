---
name: verify-patient-side-scribe
description: Launch the real Patient Side Scribe desktop app on macOS in a disposable home folder, drive it through the accessibility API, and save screenshots and file evidence. Use to prove a change to the interface, consent prompt, recordings library, playback controls, encrypted copy, or language switch.
---

# Verify Patient Side Scribe

`scripts/control` builds the Tauri app, starts it with an empty home folder, and
drives its window by process ID. It works on macOS only. For the interface in
Chromium with fake Rust commands, use `npm run test:playback` instead.

Run every command from the repository root:

```bash
control=.agents/skills/verify-patient-side-scribe/scripts/control
$control help
```

## Safety

- Never start a recording. It opens the real microphone and captures whoever is
  nearby. `press` refuses both start buttons. Do not work around it.
- Use only the synthetic passphrases and fixtures named in the feature map.
- Play makes sound on the computer's speakers. Ask before you use it.
- Jorge may have the installed app or a `tauri dev` session open under the same
  name. Never find or stop the app by name.

## Launch

```bash
npm ci   # only when node_modules is missing
$control launch                    # empty library
$control launch --seed-recording   # adds the synthetic 7-second recording
```

A first build takes about a minute. `ready: process …` means that the interface
has loaded and read the home folder. The app window comes to the front.

The binary embeds the interface, so it does not use port 1420. Each checkout
allows one run at a time. Separate checkouts can run at the same time.

The terminal or agent app that runs this needs Accessibility and Screen
Recording permission in System Settings. If either is missing, stop and ask Jorge.

## Doctor

```bash
$control doctor
```

Run it after launch and whenever something looks wrong. It changes nothing. It
checks that the process belongs to this run and uses the disposable home, the
source has not changed since the build, and the window is readable.

## Drive

Start with the [feature map](features/README.md) and follow the file for your feature.

```bash
$control tree                                   # find roles and names
$control press Button "Record a visit…"         # exact name
$control press Button "Unlock…*"                # any ending
$control fill "New passphrase" "synthetic visit only"
$control wait "Encrypted copy saved."           # up to 10 seconds
$control gone "Encrypting and saving…"
$control restart                                # same home folder, new process
```

`press` and `fill` fail unless exactly one enabled element matches. They do not
wait, so use `wait` after each action that changes the screen.

## Evidence

```bash
$control capture before-delete
```

This saves `before-delete.png`, `before-delete.tree.txt`, and
`before-delete.files.txt` in `.audit/verify/<run>/evidence/`. Git ignores
`.audit/`. The same folder holds `actions.log`, `app.log`, and `source.txt`, which
records the commit and a hash of uncommitted source edits.

A proof needs all of these:

- A capture before the action and another after it.
- The file list, for anything that saves or deletes. Use `restart` to show that
  saved data survives.
- A look at each screenshot. A capture can succeed and show the wrong part of the page.
- The real interface. Do not call Tauri commands or edit the home folder to
  reach a state.

## Cleanup

```bash
$control cleanup
```

Run it after every attempt, including failed ones. It stops the process that the
run started, deletes the disposable home, and keeps the evidence. Check that
the evidence folder it prints still has your captures.
