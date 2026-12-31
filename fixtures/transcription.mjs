import assert from "node:assert/strict";

const cases = [
  {
    language: "English",
    unlock: "Unlock library",
    openVisit: "Open",
    close: "Close recording",
    region: "Transcript of this recording",
    about: "The app encrypts the transcript and saves it with this recording.",
    playLine: "Play 1:02:03–1:02:05",
    playFirst: "Play 0:00–0:04",
    chosen: "Language chosen for this transcript: Detect English or Spanish",
    earlier: "This is the saved transcript.",
    unreadable: "The app cannot read the saved transcript.",
    notSaved: "The app could not confirm that the transcript was saved.",
    notPlayable: "This recording has no audio that the app can read.",
    auto: "Detect English or Spanish",
    wrongLanguage: "If you choose the wrong language, the text can come out translated.",
    other: "Spanish",
    start: "Transcribe",
    again: "Transcribe again",
    cancel: "Cancel transcription",
    loading: "Checking and loading the model…",
    transcribing: "Transcribing. This can take a while.",
    progress: "Progress",
    done: "Transcript saved.",
    noSpeech: "The model found no speech",
    canceled: "Transcription canceled.",
    notInstalled: "Import the model under",
    failed: "Transcription failed.",
    locked: "The library locked itself.",
    gap: "The audio from 0:05 to 0:10 is missing or damaged",
    warning:
      "This transcript was created by a local AI model. It can miss words, get them wrong, or include words nobody said. Play the recording to check anything important, such as medicines, doses, and instructions.",
  },
  {
    language: "Español",
    unlock: "Desbloquear biblioteca",
    openVisit: "Abrir",
    close: "Cerrar la grabación",
    region: "Transcripción de la grabación",
    about: "La transcripción se guarda cifrada junto con la grabación.",
    playLine: "Reproducir 1:02:03–1:02:05",
    playFirst: "Reproducir 0:00–0:04",
    chosen: "Idioma elegido para esta transcripción: Detectar inglés o español",
    earlier: "Esta es la transcripción guardada.",
    unreadable: "No se puede leer la transcripción guardada.",
    notSaved: "No se pudo confirmar que se guardó la transcripción.",
    notPlayable: "Esta grabación no tiene audio que la aplicación pueda leer.",
    auto: "Detectar inglés o español",
    wrongLanguage: "Si elige el idioma equivocado, el texto puede salir traducido.",
    other: "Español",
    start: "Transcribir",
    again: "Transcribir de nuevo",
    cancel: "Cancelar transcripción",
    loading: "Comprobando y cargando el modelo…",
    transcribing: "Transcribiendo. Puede tardar.",
    progress: "Avance",
    done: "Transcripción guardada.",
    noSpeech: "El modelo no encontró voz",
    canceled: "Transcripción cancelada.",
    notInstalled: "Primero importe el modelo",
    failed: "La transcripción falló.",
    locked: "La biblioteca se bloqueó sola.",
    gap: "El audio de 0:05 a 0:10 falta o está dañado",
    warning:
      "Un modelo de IA local creó esta transcripción. Puede omitir palabras, equivocarse o incluir palabras que nadie dijo. Escuche la grabación para comprobar todo lo importante, como medicinas, dosis e indicaciones.",
  },
];

const visitId = "0123456789abcdef0123456789abcdef";
const entries = [
  { kind: "speech", startMs: 0, endMs: 4200, text: " Take 50 mg, <b>not</b> 15 mg." },
  { kind: "gap", startMs: 5000, endMs: 10_000 },
  { kind: "speech", startMs: 3_723_000, endMs: 3_725_900, text: " No deje de tomarla." },
  // In the padding after the last audio, where there is nothing to play.
  { kind: "speech", startMs: 3_730_000, endMs: 3_730_000, text: " Gracias." },
];

/** Set TRANSCRIPT_SCREENSHOTS to a folder to keep pictures of the panel. */
const screenshots = process.env.TRANSCRIPT_SCREENSHOTS;

export async function checkTranscription(page) {
  await page.addInitScript(id => {
    window.unlocked = false;
    window.open = false;
    window.job = null;
    window.startError = null;
    window.saved = { state: "none" };
    window.playable = true;
    window.lateCancel = false;
    window.transcriptCalls = [];
    window.playback = { state: "paused", positionMs: 0 };
    window.moves = [];
    const visit = { id, key: "library", fileDateUnixMs: 1_900_000_000_000, audioFiles: 3 };
    window.__TAURI_INTERNALS__ = {
      async invoke(command, args) {
        if (command === "recording_status") return { phase: "idle" };
        if (command === "has_sample_copy" || command === "has_model") return false;
        if (command === "list_visits") {
          return { visits: [{ ...visit, maxDurationMs: 15_000, hasEndFile: true }], skipped: 0 };
        }
        if (command === "library_status") {
          const transcription = window.job && { visitId: id, status: window.job };
          return { keyState: "ready", unlocked: window.unlocked, transcription };
        }
        if (command === "unlock_library") {
          window.unlocked = true;
          return;
        }
        if (command === "open_visit") {
          if (!window.unlocked || args.passphrase !== null) throw "locked";
          window.open = true;
          return {
            id,
            key: "library",
            confirmedAtUnixMs: 1_900_000_000_000,
            promptVersion: "recording-1",
            ending: { kind: "stopped" },
            durationMs: 3_730_000,
            possibleGaps: 0,
            playable: window.playable,
            missingParts: 0,
            mismatched: false,
          };
        }
        if (command === "close_visit") {
          window.open = false;
          return;
        }
        if (!window.open && command !== "cancel_transcription") throw "locked";
        if (command === "playback_status") return window.playback;
        if (command === "seek_visit") {
          window.moves.push(args.positionMs);
          return (window.playback = { ...window.playback, positionMs: args.positionMs });
        }
        if (command === "play_visit") {
          window.moves.push("play");
          return (window.playback = { ...window.playback, state: "playing" });
        }
        if (command === "transcription_status") return window.job;
        if (command === "saved_transcript") {
          // Holds the answer until the test lets it go.
          if (window.holdSaved) await window.holdSaved;
          return structuredClone(window.saved);
        }
        window.transcriptCalls.push([command, args]);
        if (command === "start_transcription") {
          if (window.startError) throw window.startError;
          window.job = { state: "loading" };
          return;
        }
        if (command === "cancel_transcription") {
          const ended = window.lateCancel ? { state: "done" } : null;
          window.job = null;
          return ended;
        }
        throw new Error(command);
      },
    };
  }, visitId);

  for (const labels of cases) {
    await page.goto("/");
    await page.getByRole("radio", { name: labels.language }).first().check();
    const panel = page.getByRole("region", { name: labels.region, exact: true });
    const button = name => panel.getByRole("button", { name: labels[name], exact: true });
    const seesStatus = text => panel.getByRole("status").getByText(text).waitFor();
    const report = job => page.evaluate(next => (window.job = next), job);
    const save = saved => page.evaluate(next => (window.saved = next), saved);
    const ready = list => ({ state: "ready", language: "auto", entries: list });
    async function finish(list) {
      await save(ready(list));
      await report({ state: "done" });
    }
    const calls = () => page.evaluate(() => window.transcriptCalls);
    const picture = name =>
      screenshots && panel.screenshot({ path: `${screenshots}/${name}-${labels.language}.png` });
    const opener = page.locator(".visits").getByRole("button", { name: new RegExp(`^${labels.openVisit}`) });
    const close = () => page.getByRole("button", { name: labels.close }).click();
    async function unlock() {
      await page.locator('.library-key input[name="passphrase"]').fill("synthetic visit only");
      await page.getByRole("button", { name: labels.unlock, exact: true }).click();
      await opener.click();
    }

    await unlock();
    await panel.getByText(labels.about).waitFor();
    assert.ok(await panel.getByRole("radio", { name: labels.auto }).isChecked());
    const choices = panel.getByRole("group", { description: labels.wrongLanguage });
    assert.equal(await choices.getByRole("radio").count(), 3);
    await picture("idle");

    // From the keyboard, in a language other than the interface's or the default.
    await panel.getByRole("radio", { name: labels.other, exact: true }).check();
    await button("start").focus();
    await page.keyboard.press("Enter");
    await seesStatus(labels.loading);
    assert.deepEqual(await calls(), [["start_transcription", { visitId, language: "es" }]]);
    await page.waitForFunction(() => document.activeElement?.closest('[role="status"]'));
    assert.ok(await panel.getByRole("radio", { name: labels.auto }).isDisabled());

    await report({ state: "transcribing", percent: 40 });
    await seesStatus(labels.transcribing);
    const progress = panel.getByRole("progressbar", { name: labels.progress });
    assert.equal(await progress.getAttribute("value"), "40");
    await picture("working");
    await button("cancel").click();
    await seesStatus(labels.canceled);
    assert.equal((await calls()).at(-1)[0], "cancel_transcription");

    await page.evaluate(() => (window.startError = "notInstalled"));
    await button("start").click();
    await seesStatus(labels.notInstalled);
    await page.evaluate(() => (window.startError = null));
    await button("start").click();
    await report({ state: "failed", error: "failed" });
    await seesStatus(labels.failed);
    assert.equal(await panel.getByRole("listitem").count(), 0);
    assert.equal(await panel.getByText(labels.warning).count(), 0);

    await button("start").click();
    await finish(entries);
    await seesStatus(labels.done);
    await panel.getByText(labels.warning, { exact: true }).waitFor();
    await panel.getByText(labels.chosen).waitFor();
    const rows = panel.getByRole("listitem");
    assert.equal(await rows.count(), entries.length);
    const row = index => rows.nth(index).innerText();
    assert.match(await row(0), /0:00–0:04\s+Take 50 mg, <b>not<\/b> 15 mg\./);
    assert.match(await row(1), /0:05–0:10/);
    assert.ok((await row(1)).includes(labels.gap));
    assert.match(await row(2), /1:02:03–1:02:05\s+No deje de tomarla\./);

    // Only lines with audio can be selected. They seek first and then play.
    const moves = count =>
      page
        .waitForFunction(n => window.moves.length >= n, count)
        .then(() => page.evaluate(() => window.moves.splice(0)));
    assert.equal(await rows.getByRole("button").count(), 2);
    for (const index of [1, 3]) await rows.nth(index).getByRole("paragraph").click();
    await panel.getByRole("button", { name: labels.playLine, exact: true }).focus();
    await page.keyboard.press("Enter");
    assert.deepEqual(await moves(2), [3_723_000, "play"]);
    await rows.nth(0).getByRole("paragraph").click();
    assert.deepEqual(await moves(2), [0, "play"]);
    await panel.getByRole("button", { name: labels.playFirst, exact: true }).click();
    assert.deepEqual(await moves(2), [0, "play"]);
    // Selecting text to copy it does not play.
    const words = await rows.nth(2).getByRole("paragraph").boundingBox();
    await page.mouse.move(words.x + 2, words.y + words.height / 2);
    await page.mouse.down();
    await page.mouse.move(words.x + 90, words.y + words.height / 2, { steps: 4 });
    await page.mouse.up();
    assert.ok(await page.evaluate(() => String(getSelection()).length > 0));
    await page.evaluate(() => getSelection().removeAllRanges());
    assert.deepEqual(await moves(0), []);
    await picture("done");

    // The saved text stays, with its warning, until a new one replaces it.
    await button("again").click();
    await seesStatus(labels.loading);
    await panel.getByText(labels.earlier).waitFor();
    assert.equal(await rows.count(), entries.length);
    await panel.getByText(labels.warning, { exact: true }).waitFor();
    await report({ state: "failed", error: "notSaved" });
    await seesStatus(labels.notSaved);
    assert.equal(await rows.count(), entries.length);
    await button("again").click();
    await button("cancel").click();
    await seesStatus(labels.canceled);
    assert.equal(await rows.count(), entries.length);

    // Rust had already saved it when the patient canceled.
    await button("again").click();
    await save(ready([entries[1]]));
    await page.evaluate(() => (window.lateCancel = true));
    await button("cancel").click();
    await seesStatus(labels.done);
    await panel.getByText(labels.noSpeech).waitFor();
    await panel.getByText(labels.gap).waitFor();
    assert.equal(await rows.count(), 1);
    await page.evaluate(() => (window.lateCancel = false));

    // Closing the recording does not stop the work, and it can be followed or
    // canceled from the list.
    await button("again").click();
    await report({ state: "transcribing", percent: 25 });
    await close();
    await panel.waitFor({ state: "detached" });
    const closedRow = page.locator(".visits > li");
    await closedRow.getByRole("status").getByText(labels.transcribing).waitFor();
    if (screenshots) {
      await closedRow.screenshot({ path: `${screenshots}/closed-${labels.language}.png` });
    }
    await opener.click();
    await seesStatus(labels.transcribing);
    assert.ok(await panel.getByRole("radio", { name: labels.auto }).isDisabled());
    await close();
    await closedRow.getByRole("button", { name: labels.cancel }).click();
    await closedRow.getByRole("status").waitFor({ state: "detached" });
    assert.equal((await calls()).at(-1)[0], "cancel_transcription");
    await opener.click();

    // Rust can lock by itself, and then no text may stay on the page.
    await save(ready(entries));
    const line = page.getByText("Take 50 mg");
    await line.waitFor({ state: "detached" });
    await close();
    await opener.click();
    await line.waitFor();
    await page.evaluate(() => (window.unlocked = window.open = false));
    await page.getByText(labels.locked).waitFor();
    await panel.waitFor({ state: "detached" });
    assert.equal(await line.count(), 0);

    // It opens again by itself, and locking takes it away again.
    await unlock();
    await line.waitFor();
    await panel.getByText(labels.warning, { exact: true }).waitFor();
    await picture("reopened");
    await close();
    await panel.waitFor({ state: "detached" });
    assert.equal(await line.count(), 0);

    // An answer that arrives after locking shows nothing.
    await page.evaluate(() => {
      window.holdSaved = new Promise(resolve => (window.releaseSaved = resolve));
    });
    await opener.click();
    await button("start").waitFor();
    assert.ok(await button("start").isDisabled());
    await close();
    await panel.waitFor({ state: "detached" });
    await page.evaluate(async () => {
      window.releaseSaved();
      window.holdSaved = null;
      await new Promise(resolve => setTimeout(resolve, 50));
    });
    assert.equal(await line.count(), 0);

    await save({ state: "unreadable" });
    await opener.click();
    await seesStatus(labels.unreadable);
    assert.equal(await panel.getByRole("listitem").count(), 0);
    assert.ok(await button("again").isEnabled());
    await picture("unreadable");
    await close();

    // Without audio the text can still be read, but not made again.
    await save(ready(entries));
    await page.evaluate(() => (window.playable = false));
    await opener.click();
    await page.getByText(labels.notPlayable).waitFor();
    await line.waitFor();
    assert.equal(await panel.getByRole("button").count(), 0);
    await page.evaluate(() => (window.playable = true));
    await close();
    await panel.waitFor({ state: "detached" });
    await page.evaluate(() => (window.transcriptCalls = []));
    console.log(`Transcription passed (${labels.language})`);
  }
}
