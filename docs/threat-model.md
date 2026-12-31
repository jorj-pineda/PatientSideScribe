# Threat model

Patient Side Scribe 0.1 relies on a trusted app and operating system on macOS
and Windows. It encrypts saved visits in your home folder.

## Stolen files

A copy of the `Patient Side Scribe` folder reveals visit counts, approximate
dates and lengths, and which visits have transcripts. File names, sizes, and
timestamps remain visible. Audio, transcripts, and visit details are encrypted.

Each new visit has a key locked with the library's public key. The app keeps
two encrypted copies of the corresponding private key. Your passphrase opens
one. The random 140-bit recovery code opens the other. Anyone with a copy of the
folder and either secret can read your visits. Resetting the passphrase does not
change the recovery code. Visits in formats 1 and 2 still need their own
passphrases.

A thief can guess passphrases offline. Each scrypt guess uses 256 MiB of memory,
but a weak passphrase is still vulnerable.

## Backups and synced copies

A sync service can copy visits and key files to other devices or cloud storage.
It may spread deletions or keep earlier versions. Deleting a visit locally
cannot erase every copy. Backups may also include unencrypted audio you
extracted outside the app.

Resetting your passphrase keeps the same private key. Someone with an old
backup and its passphrase can open newer visits from that library if they
copy them later.

[Back up the whole folder](../README.md#back-up-your-library). Keep the recovery
code separately on paper. The app shows it during setup and never saves or
logs it. Losing both secrets locks you out. Neither replaces a missing visit key.

## File changes and malware

Anyone using your account can delete locked visits. Recording requires only
the public key. The app checks its ID against the three library file names.
Someone who swaps the key and renames the files to match can decrypt new
recordings they copy. Only their private key opens those recordings. The next
unlock or recovery attempt detects a swap that is still in place.

Earlier visits stay unreadable to them. Someone who can change the folder can
also add or replace whole visits, and the app cannot tell.

Malware running as you can capture keystrokes, read the screen, or copy
decrypted audio and keys from memory. The Rust backend drops the private key
after five idle minutes, before recording, and when you lock, reload, or quit.
Transcription can continue through idle lock with one visit key. The transcript
stays hidden until unlock. Copies may persist in memory, swap, or crash reports.

## Model files and native code

On import and before use, the app checks each model's size and SHA-256 digest
against its built-in catalog. It rejects mismatches. A compromised app could
change both the catalog and the check.

The app passes verified bytes to whisper.cpp for transcription and to tract
for optional overlap detection. Both run inside the app. A matching file can
still produce an inaccurate transcript or trigger a parser bug.
A native code flaw could expose decrypted visits or let an attacker run
code with your permissions.

[Dependency checks](../README.md#check-dependencies) flag known network clients.
Native code can still call system network functions directly. Testing the app
and its webview for connections remains a [release requirement](../roadmap.md#step-5-release).
