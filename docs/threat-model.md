# Threat model

Patient Side Scribe 0.1 assumes you trust the installed app, your computer, and
your operating system. On macOS and Windows, the main protection is encryption
of saved visits in the `Patient Side Scribe` folder in your home folder.

## If someone copies your files

Each new visit has its own key. The library's public key locks that key.
The app keeps two encrypted copies of the library's private key. Your passphrase
opens one copy. The recovery code opens the other during a passphrase reset. Visits in formats 1 and 2 still need their own passphrases.

A thief with only the folder cannot read the audio, transcript, or encrypted
visit details. File names, dates, and sizes reveal how many visits you recorded,
roughly when and for how long, and which have transcripts. A thief can guess
passphrases offline. Each scrypt guess uses 256 MiB of memory. A weak passphrase
can still be guessed. The random recovery code has 140 bits.

## Backups and synced copies

A backup or sync service with access to the folder can copy the encrypted visits
and key files to other devices or cloud storage. Deleting a visit in the app
cannot erase every copy. A service may keep earlier versions or propagate a
deletion to other devices. Audio you decrypt outside the app can also end up
in a backup in plain text.

Resetting your passphrase keeps the same private key. Someone with an old backup
and its passphrase can still unlock newer visits from that library if they copy
them later. [Back up the whole folder](../README.md#back-up-your-library).
Keep the recovery code separately on paper. The app shows it only during
setup and never saves or logs it. If you lose both secrets, we cannot recover
your library. Neither secret can replace a missing visit key.

## If someone can change your files

Anyone with access to your account can delete recordings while the library is
locked. Recording needs only the public key. The app checks its ID against the
three library file names. Someone who replaces that key and renames the files
to match can open visits recorded during the swap if they obtain those files.
You cannot open those visits without their private key. The swap leaves earlier
visits encrypted under your original key. The next unlock or
recovery attempt detects the mismatch and stops.

## Malware and an open visit

Malware running as you can capture your passphrase or recovery code, read the
screen, or copy decrypted audio and keys from memory. Rust keeps the private key out of the interface.
It drops the key after five idle minutes, before the microphone opens, and
when you lock the library, reload the window, or quit.
An active transcription can continue past the idle lock with one visit key.
The transcript stays hidden until you unlock. Dropping a key does not guarantee
that every copy disappears from memory, swap files, or crash reports.
