# Recording consent

Before every recording, the app asks the patient to get everyone's permission.
Refusing keeps the microphone off and saves nothing.

## Sub-features

- `consent-open` shows the prompt with the box cleared.
- `consent-gate` keeps **Start recording** disabled until the box is checked.
- `consent-decline` closes the prompt and records nothing.
- `consent-fresh` clears the box and passphrases each time the prompt opens.
- `consent-escape` refuses with the Escape key.

## How to get to it (user POV)

- Select **Record a visit…** at the top of the window.
- After a recording ends, select **Record another visit…**.

## Driving it with control

Preconditions: `control launch`.

- **Open.** Run `control press Button "Record a visit…"`, then `control wait "Before you record"`. `control tree` shows `CheckBox "I asked everyone, and each person said yes." = 0` and `Button "Start recording" (disabled)`.
- **Fill in.** Run `control fill "New passphrase" "synthetic visit only"` and `control fill "Repeat the passphrase" "synthetic visit only"`. **Start recording** stays disabled.
- **Acknowledge.** Run `control press CheckBox "I asked everyone, and each person said yes."`. The box reads `= 1` and **Start recording** loses `(disabled)`. Run `control capture consent-acknowledged`.
- **Decline.** Run `control press Button "Do not record"`, then `control wait "Nothing was recorded or saved."`.
- **Open again.** Repeat **Open**. The box reads `= 0` and both passphrase fields are empty. Decline again.
- **Proof.** Run `control capture consent-declined`. The file list reads `no visit files`.

## Gotchas

- Do not select **Start recording**. `press` refuses it.
- `control` cannot press Escape. `npm run test:playback` covers `consent-escape` in Chromium with fake Rust commands. Report it as not driven in the real app.
