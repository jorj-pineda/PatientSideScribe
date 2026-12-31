# Patient Side Scribe verification map

Read this index before driving the app, then follow the file for your feature.
Update that file in the same pull request when the feature changes.

## Baseline preconditions

- `control` means `.agents/skills/verify-patient-side-scribe/scripts/control`,
  run from the repository root.
- `control doctor` passes.
- The interface is in English. The app follows the computer's language on first
  launch, so run `control press RadioButton "English"` first.
- Each file names the launch command it needs.

## Driving conventions

- Names come from `src/i18n.ts`. Copy them exactly, including `…` and `’`.
- Each recipe runs from top to bottom.

## Proof and skip reporting

- Name the feature, the sub-features you drove, and the entry point.
- Report anything you skipped and why. One entry point does not prove another.

## Features

- [Recording consent](recording-consent.md): open the prompt and refuse.
- [Your recordings](saved-recordings.md): unlock, move, lock, and delete.
- [Encrypted copy](encrypted-copy.md): save, reopen, close, and delete.
- [Language](language.md): switch between English and Spanish.

Recording from the microphone has no recipe. This skill cannot prove it safely,
because the app has no synthetic microphone outside its Rust tests.
