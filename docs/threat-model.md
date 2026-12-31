# Threat model

This page covers the library key. The rest of the threat model is part of
[step 5 of the roadmap](../roadmap.md#step-5-release).

## What the library key protects

Someone who copies the `Patient Side Scribe` folder, for example from a stolen disk or a
synced folder, cannot read recordings or transcripts without the passphrase or
the recovery code. They can see how many recordings there are, when they were made,
and about how long they are.

They can also try to guess the passphrase on their own computers. The app uses scrypt with
256 MiB of memory for each guess, which makes guessing slow. It does not make a weak
passphrase strong. The recovery code is random and has 140 bits, so guessing it is not
practical.

Changing the passphrase does not change the library's private key. Someone who has an old copy
of the files and the old passphrase can still open recordings, including new ones they
copy later.

## What it does not protect

- **A swapped public key.** Recording needs no secret, so the app cannot prove that the public
  key is yours at that moment. It checks that the key matches the ID in the names of all three
  files. Someone who can write to the folder can replace the key and rename the files to
  match. New recordings would then open for that person and not for you. The app detects
  the swap the next time you unlock the library or use the recovery code, and refuses to continue.
  Recordings made before the swap stay safe. Recordings made during it cannot be recovered
  without the other person's key.
- **Software that runs as you.** It can read the screen, the passphrase as you type it, and the
  app's memory while the library is unlocked. It can also delete recordings.
- **Deletion.** Anyone who can use your computer account can delete recordings, in the app
  or in the file manager. The app asks for confirmation but not for the passphrase.
- **Lost secrets.** Without the passphrase and the recovery code, nobody can open the
  recordings. We cannot help.
- **Old copies.** Backups and synced copies keep deleted recordings and earlier key files.

## While the app runs

- Recording uses only the public key. The app drops the private key before the microphone opens.
- The private key stays in the Rust side of the app. It is dropped after five idle minutes, and
  when you lock the library, start a recording, reload the window, or quit.
- A transcription holds the key of one recording and never the library's key.
- The recovery code reaches the interface once, during setup. It is not written to a file or a
  log. It stays in memory until setup ends.
- Dropping a key releases its memory. We have not checked that every copy is overwritten. Copies
  in swap files, crash reports, or the interface's memory can last longer.
