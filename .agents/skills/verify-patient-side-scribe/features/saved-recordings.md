# Your recordings

The library lists encrypted recordings. The patient unlocks one with its
passphrase, moves through it, locks it, or deletes it.

## Sub-features

- `library-list` shows each locked recording with an estimated date and length.
- `library-wrong-passphrase` explains the failure and stays locked.
- `library-unlock` shows the consent record and the player.
- `library-jump` moves to a typed time and rejects one past the end.
- `library-play` plays the audio.
- `library-lock` returns the recording to the locked list.
- `library-delete` removes its files after a second confirmation.

## How to get to it (user POV)

- Scroll to **Your recordings**, below **Record a visit**.

## Driving it with control

Preconditions: `control launch --seed-recording`. The recording's passphrase is `pretend hiccup diary`.

- **List.** `control tree` shows `Up to 0:10 of audio` and one button that starts with `Unlock…`. Run `control capture library-locked`. The file list has five files.
- **Wrong passphrase.** Run `control press Button "Unlock…*"`, `control wait "Passphrase for this recording"`, `control fill "Passphrase for this recording" "wrong pretend words"`, and `control press Button "Unlock"`. Then `control wait "The recording did not unlock."`.
- **Unlock.** Run `control fill "Passphrase for this recording" "pretend hiccup diary"` and `control press Button "Unlock"`. Then `control wait 'Button "Lock recording"'`. The tree shows `You stopped this recording.`
- **Jump.** Run `control fill "Time (m:ss or h:mm:ss)" "0:06"` and `control press Button "Go"`. Then `control wait 'Slider "Position" = 6000'`.
- **Jump past the end.** Run `control fill "Time (m:ss or h:mm:ss)" "0:30"` and `control press Button "Go"`. Then `control wait "Enter a time from 0:00 to 0:07"`. The slider stays at `6000`. Run `control capture library-unlocked`.
- **Lock.** Run `control press Button "Lock recording"`, then `control wait "Recording locked."` and `control gone 'Button "Play"'`.
- **Delete.** Unlock it again. Run `control press Button "Delete recording…"`, `control wait "Delete this recording?"`, and `control press Button "Delete recording"`. Then `control wait "There are no recordings in the visits folder."`.
- **Proof.** Run `control capture library-deleted`. The file list reads `no visit files`.

## Gotchas

- The locked list says `Up to 0:10` for a 7-second recording. It is an estimate from the number of files.
- The recording locks after 5 minutes without playback or use of its controls. Unlock it again if a control disappears.
- The slider's value is in milliseconds.
- `library-play` makes sound. Its recipe has not been run. With permission, press `Button "Play"` and check that `Slider "Position"` advances.
- The fixture uses recording format 1. New recordings use format 2, which only the Rust tests cover.
