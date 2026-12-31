# Encrypted copy

The patient can save one encrypted copy of the fictional sample visit, reopen it
after a restart, and delete it.

## Sub-features

- `copy-mismatch` rejects two different passphrases and saves nothing.
- `copy-save` writes one private, encrypted file.
- `copy-reopen` opens the file after a restart.
- `copy-close` returns to the bundled sample.
- `copy-delete` removes the file after a second confirmation.

## How to get to it (user POV)

- Scroll to **Encrypted copy**, below the sample visit's title.

## Driving it with control

Preconditions: `control launch`.

- **Mismatch.** Run `control fill "New passphrase" "synthetic visit only"`, `control fill "Repeat the passphrase" "synthetic visit typo"`, and `control press Button "Save encrypted copy"`. Then `control wait "The passphrases do not match."`. `control files` prints `no visit files`. Run `control capture copy-before`.
- **Save.** Fill both fields with `synthetic visit only` and run `control press Button "Save encrypted copy"`. Then `control wait "Encrypted copy saved."`. Run `control capture copy-saved`. The file list has one `visit.age` with mode `-rw-------`.
- **Reopen after a restart.** Run `control restart`, `control fill "Passphrase" "synthetic visit only"`, and `control press Button "Reopen copy"`. Then `control wait "You’re viewing the encrypted copy you reopened."`. Run `control capture copy-reopened`.
- **Close.** Run `control press Button "Close copy"`, then `control wait "You’re viewing the sample that comes with the app."`.
- **Delete.** Run `control press Button "Delete copy…"`, `control wait "Delete the encrypted copy?"`, and `control press Button "Delete copy"`. Then `control wait "Encrypted copy deleted."`.
- **Proof.** Run `control capture copy-deleted`. The file list reads `no visit files`.

## Gotchas

- The copy and the bundled sample show the same visit. Only the notice under the title tells them apart.
- `Delete copy…` opens the confirmation. `Delete copy` deletes.
