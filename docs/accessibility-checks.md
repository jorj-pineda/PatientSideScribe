# Check keyboard and screen reader access

Use an [installed test build](../README.md#install-a-test-build) on a Mac and
a Windows PC. Run the checks in English and Español on each computer.
Use a fresh test account for each setup run. Keep real visits out of it.

Use a build with the transcript skip button and model-specific button names.
First use the keyboard alone. Then repeat with VoiceOver on macOS or Narrator
on Windows. Use the reader's own navigation commands to read instructions and
warnings between controls. Tab alone skips ordinary text.

Use a private room and fictional speech. Keep the test passphrase and recovery
code private, including when the reader speaks. Keep both until testing ends.

## Follow focus

Use Tab and Shift+Tab in both directions. If Tab skips buttons on the Mac,
try Option+Tab and Option+Shift+Tab. Use arrows in radio groups, Space for
checkboxes and Enter or Space for buttons.

1. **Change language.** Use the arrows to select English or Español. Check
   that you can tell which language is selected and which control has focus.
   Check that the reader announces the selected option.
2. **Set up the library.** Follow [library setup](../README.md#set-up-your-library).
   First enter two different passphrases of at least 12 characters each. Check that the error is announced
   and you can correct it. Confirm you can read the recovery code character
   by character and enter it from paper. Finish setup.
3. **Decline recording.** Open **Record a visit…** or **Grabar una consulta…**.
   Check the dialog title, microphone name or missing-input message, and
   permission instructions. Start must be disabled and consent unchecked.
   Tab must not reach controls behind the dialog. Press Escape. Check that focus returns
   to the recording button. Reopen and choose **Do not record** or **No grabar**.
   Neither refusal should add a visit.
4. **Record a fictional visit.** Follow the [consent steps and script](../recording-checks.md#before-you-start).
   Only start after everyone has agreed out loud. Check that you can distinguish
   starting, recording and saving without relying on color. Reach **Stop recording**
   or **Detener grabación** by keyboard and stop. Confirm the reader can reach
   the result and saved duration.
5. **Check recovery.** With the test library locked, follow the
   [passphrase reset steps](../README.md#if-you-forget-your-passphrase).
   Unlock with the new passphrase. Check that the visit remains listed.
6. **Identify the models.** Open the reader's button list if available. Check
   that each import action identifies its model. Open the file picker and
   cancel it. Check where focus returns. Follow the [model instructions](../README.md#add-the-transcription-model)
   with a verified local file. If it is unavailable, mark dependent checks untested.
7. **Transcribe.** Open the test visit. Choose the spoken language with the
   arrow keys. The interface language must stay the same. Start transcription,
   check progress, cancel if still running and retry. Read the warning before
   the transcript. Check that the reader announces timestamp buttons and
   any gaps. Use a transcript with playable lines for the next check.
   Tab to **Skip transcript** or **Saltar la transcripción**.
   Tab again to reach the first timestamp. Shift+Tab back and press Enter.
   Focus should move to **Close recording** or **Cerrar la grabación**.
   The visit should stay open.
8. **Cancel deletion.** Open the delete dialog for the test visit. Check that
   the reader identifies the visit and announces the consequences. Focus
   should start on **Keep recording** or **Conservar la grabación**.
   Escape should preserve the visit and return focus to the delete button.
9. **Lock the library.** Choose **Lock library** or **Bloquear biblioteca**.
   Confirm the open visit and transcript disappear from the window and the
   reader can no longer navigate to their contents.

## Repeat at larger sizes and in dark mode

Repeat the navigation at the default size and the smallest window the app
allows. Increase text size to twice normal where supported. Record the actual
setting and whether the app text grew. If it did not grow, mark that check
untested. Switch to dark mode. On Windows also try a contrast theme.

Check that labels wrap, focus stays inside the window,
and the header never hides a focused control. Check the consent dialog, the
recording light, the language choice and the last transcript control.
Use the same consent steps for every new recording.

## Report one result per setup

Record the build commit or CI run, computer model, OS version, interface
language, reader and version, keyboard settings, window size, text scale
and theme. For each step, mark **passed**, **failed** or **untested**.
For failures, include the keys pressed, expected focus and actual focus.
For skipped checks, say why. Omit secrets, paths, recordings, transcript text
and reader output that contains private information.
