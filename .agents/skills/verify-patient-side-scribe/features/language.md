# Language

The patient switches the whole interface between English and Spanish. The app
remembers the choice.

## Sub-features

- `language-switch` changes the interface at once.
- `language-persist` keeps the choice after a restart.

## How to get to it (user POV)

- Select **English** or **Español** at the top right of the window.

## Driving it with control

Preconditions: `control launch`.

- **Start in English.** Run `control press RadioButton "English"`, then `control wait 'Heading "Your recordings"'`. Run `control capture language-english`.
- **Switch.** Run `control press RadioButton "Español"`, then `control wait 'Heading "Sus grabaciones"'`. `control tree` has no English headings.
- **Restart.** Run `control restart`. The tree shows `RadioButton "Español" = 1` and `Heading "Sus grabaciones"`.
- **Proof.** Run `control capture language-spanish`.

## Gotchas

- The language names stay the same in both languages.
- The other recipes use English names. Switch back before you follow one.
