# Test recording on a Mac and a Windows laptop

Use this sheet for [step 1](roadmap.md#step-1-record-a-real-visit-without-losing-it).
Start with a Windows laptop that supports Modern Standby if available.
Run the same checks on a physical Mac.

## Before you start

- Install a release build with library setup.
  Record the build commit or CI run. Save this sheet locally before going
  offline for the checks.
- Use a private room, a fresh test account, and only fictional speech.
- Under **Your recordings**, enter a disposable passphrase of at least 12
  characters twice. Select **Continue**. Write the recovery code on paper.
  Select **I wrote it down**, enter the code, and select **Finish setup**.
  Keep both secrets until you finish every check. Do not share them.
- On Windows, run `powercfg /a` before testing. Note whether the available
  sleep states include **Standby (S0 Low Power Idle)**.
- Before **each** recording, ask everyone present out loud for permission.
  If anyone declines, select **Do not record**. Otherwise, confirm consent
  and select **Start recording**. Wait for **Recording** before speaking.

To listen after recording, enter the passphrase under **Your recordings**
and select **Unlock library**. Select **Open** beside the test recording,
then **Play**. Starting another recording locks the library again.

## Read aloud

Read the fictional exchange in either language. One person can read both
parts. Say the elapsed minute before each exchange.

| Speaker | English | Español |
| --- | --- | --- |
| Dr. Example | How are the imaginary hiccups? | ¿Cómo sigue del hipo imaginario? |
| Pat | Twice this week. None at night. | Me dio dos veces esta semana. En la noche no me dio. |

## Short checks

Use a fresh recording for each interruption. Speak for at least 15 seconds
before interrupting so you can check that earlier audio survived.

1. **Decline in the app.** Open **Record a visit…**. Check the microphone
   name against the system input. If you have a second microphone, switch
   inputs in system settings with the prompt still open. Check that the name
   updates. Close system settings. Check that the system does not list
   Patient Side Scribe as using the microphone before consent.
   Select **Do not record**. Check that the list has no new recording.
   Restore the original input.
2. **Deny system access.** After consent, deny microphone access when asked.
   If there is no prompt, deny access in system settings before the attempt.
   Check for an explanation and no saved recording. Restore access. If the
   system asks, quit and reopen the app. Confirm that capture requires
   fresh consent.
3. **Switch apps.** Open Terminal on a Mac, or a terminal as administrator
   on Windows. Start a new recording. Read the exchange before and after
   switching to the terminal. Check the request to stay awake. Ignore other
   entries, such as audio drivers.
   - On a Mac, run `pmset -g assertions`. Look for **Working on a recording**.
   - On Windows, run `powercfg /requests`. Look for `patient-side-scribe.exe`.

   Stop from the Mac menu bar or Windows system tray. Check that the
   indicator clears. Run the command again and check that the entry is gone.
   Return to the app and listen for both exchanges.
4. **Disconnect.** Select an external microphone in system settings. Verify
   its name in the prompt. Start recording, then disconnect it after the
   exchange. Check for an interruption, playable earlier speech and no
   automatic restart.
5. **Force sleep.** Choose Sleep during recording. Wake the computer after
   a minute. Repeat by closing the lid. For each run, note whether the
   computer actually slept. After sleep, expect the same three results as
   for disconnection. Screen lock alone should leave recording active.
6. **Lock the library.** Play a test recording and select **Lock library**.
   Check that playback stops, the recording closes, and you must unlock
   the library to open it again.
7. **Check the idle lock.** Unlock the library, open the recording, and
   leave it stopped for five minutes without touching any controls. Check
   that the library locks. Unlock and open it again. Put the computer to
   sleep for at least five minutes. Check that the library locks on wake.
8. **Delete one recording.** Unlock the library and open the test recording.
   Select **Delete recording…** and confirm with **Delete recording**.
   Quit and reopen the app. Check that only the chosen recording disappeared.

## Two one-hour checks per computer

Run once plugged in and once on battery. Keep the lid open. Use an external
timer so you can leave the computer untouched.

1. Start recording, lock the screen and move across the room. Speak at a
   normal volume. Read the exchange at the start, every five minutes and
   at minute 59. Keep the same distance for both runs.
2. After 60 minutes, unlock the screen and stop. If recording ended early,
   note the last audible minute and any warning. Keep that result even if
   a retry succeeds on wall power.
3. Unlock the library and open the recording to check its saved duration.
   Listen for each time marker and both lines. Note any missing or unclear
   speech, gaps or unexpected stops.
   Duration alone cannot show whether speech was audible.

## Copy this report for each computer

Share only the fields below. Leave out audio, names, file paths and secrets.
Mark skipped checks as **untested** and say why.

- Computer model, OS version, build commit or CI run, microphone, language:
- Modern Standby availability on Windows:
- Library setup and recovery code confirmation (result only):
- Microphone name matches before and after switching inputs, indicator before consent:
- App refusal and system permission denial:
- App switching, indicator and menu bar or tray Stop:
- Request to stay awake, while recording and after Stop:
- Disconnect, Sleep and lid closure, including audio recovered and restart behavior:
- List, unlock, playback, manual lock, idle lock, time asleep and deletion:

| Power | Saved duration | Clear markers | Missing or unclear minutes | Warnings or early ending |
| --- | --- | --- | --- | --- |
| Plugged in | | | | |
| Battery | | | | |
