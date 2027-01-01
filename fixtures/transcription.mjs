import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const cases = [
  {
    language: "English",
    unlock: "Unlock library",
    openVisit: "Open",
    close: "Close recording",
    skip: "Skip transcript",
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
    canceled: "Transcription canceled. The recording was not changed. You can transcribe it again",
    stopped: "When you finish recording, open this one and transcribe it again.",
    lockedOut: "To try again, open it and transcribe it.",
    notInstalled: "Import the model under",
    failed: "Transcription failed.",
    locked: "The library locked itself.",
    gap: "The audio from 0:05 to 0:10 is missing or damaged",
    overlapModel: "Overlapping voices model (optional)",
    importModel: "Import model…",
    overlapCheck: "Check for overlapping voices",
    overlapNeedsModel: "Optional. To use it, import the model",
    overlapAbout: "It does not change the text.",
    overlapWarning: "Voices may overlap",
    review: time => `Review from ${time}`,
    overlapSkipped: "This transcript was not checked for overlapping voices.",
    overlapUnavailable: "The app could not check for overlapping voices",
    overlapMarked: "can miss voices or mark background noise. Unmarked lines can also contain errors.",
    overlapUnmarked: "marked nothing. It can miss voices, and unmarked lines can also contain errors.",
    warning:
      "This transcript was created by a local AI model. It can miss words, get them wrong, or include words nobody said. Play the recording to check anything important, such as medicines, doses, and instructions.",
  },
  {
    language: "Español",
    unlock: "Desbloquear biblioteca",
    openVisit: "Abrir",
    close: "Cerrar la grabación",
    skip: "Saltar la transcripción",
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
    loading: "Verificando y cargando el modelo…",
    transcribing: "Transcribiendo. Puede tardar.",
    progress: "Avance",
    done: "Transcripción guardada.",
    noSpeech: "El modelo no encontró voz",
    canceled: "Transcripción cancelada. La grabación no cambió. Puede transcribirla de nuevo",
    stopped: "Cuando termine de grabar, abra esta y transcríbala de nuevo.",
    lockedOut: "Para intentarlo de nuevo, ábrala y transcríbala.",
    notInstalled: "Primero importe el modelo",
    failed: "La transcripción falló.",
    locked: "La biblioteca se bloqueó sola.",
    gap: "El audio de 0:05 a 0:10 falta o está dañado",
    overlapModel: "Modelo para detectar voces simultáneas (opcional)",
    importModel: "Importar modelo…",
    overlapCheck: "Detectar voces simultáneas",
    overlapNeedsModel: "Opcional. Para usarlo, primero importe el modelo",
    overlapAbout: "No cambia el texto.",
    overlapWarning: "Puede que se escuchen varias voces a la vez",
    review: time => `Escuchar desde ${time}`,
    overlapSkipped: "En esta transcripción no se buscaron voces simultáneas.",
    overlapUnavailable: "No se pudieron buscar voces simultáneas",
    overlapMarked: "o marcar ruido de fondo. Las líneas sin marca también pueden tener errores.",
    overlapUnmarked: "Puede pasarlas por alto, y las líneas sin marca también pueden tener errores.",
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

/** One page per language, because following the clock takes a while. */
export const transcriptionChecks = cases.flatMap(labels => [
  page => checkTranscription(page, labels),
  page => checkOverlap(page, labels),
]);

function mockVisit(page) {
  return page.addInitScript(id => {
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
    window.reads = 0;
    const visit = { id, key: "library", fileDateUnixMs: 1_900_000_000_000, audioFiles: 3 };
    window.__TAURI_INTERNALS__ = {
      async invoke(command, args) {
        if (command === "recording_status") return { phase: "idle" };
        if (command === "has_model") return false;
        if (command === "import_model") return;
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
        if (command === "transcript_used") {
          window.reads += 1;
          return;
        }
        if (command === "transcription_status") {
          if (window.finishOnStatus) {
            window.saved = window.finishOnStatus;
            window.finishOnStatus = null;
            window.job = { state: "done" };
          }
          return window.job;
        }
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
}

async function checkTranscription(page, labels) {
  const rules = await readFile(new URL("../AGENTS.md", import.meta.url), "utf8");
  const quoted = rules.replace(/\r?\n\s*> ?/g, " ");
  assert.ok(quoted.includes(labels.warning), "not the agreed warning");

  await mockVisit(page);

  await page.goto("/");
  await page.getByRole("radio", { name: labels.language }).first().check();
  const panel = page.getByRole("region", { name: labels.region, exact: true });
  const button = name => panel.getByRole("button", { name: labels[name], exact: true });
  const seesStatus = text => panel.getByRole("status").getByText(text).waitFor();
  const report = job => page.evaluate(next => (window.job = next), job);
  const save = saved => page.evaluate(next => (window.saved = next), saved);
  const ready = (list, overlap = { state: "skipped" }) => ({
    state: "ready",
    language: "auto",
    entries: list,
    overlap,
  });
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
  assert.deepEqual(await calls(), [["start_transcription", { visitId, language: "es", checkOverlap: false }]]);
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
  await checkReading(page, rows, button);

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

  // A recording or a lock leaves its reason in the list. Trying again works.
  await button("again").click();
  for (const [error, message] of [["recording", labels.stopped], ["locked", labels.lockedOut]]) {
    await page.evaluate(() => (window.unlocked = window.open = false));
    await panel.waitFor({ state: "detached" });
    await report({ state: "failed", error });
    await closedRow.getByRole("status").getByText(message).waitFor();
    assert.equal(await closedRow.getByRole("button", { name: labels.cancel }).count(), 0);
    await unlock();
    await seesStatus(message);
    await button("again").click();
    await seesStatus(labels.loading);
    assert.equal(await panel.getByText(message).count(), 0);
  }
  await button("cancel").click();
  await seesStatus(labels.canceled);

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

  // The worker publishes its replacement just as the patient reopens.
  await save({ state: "none" });
  await page.evaluate(next => (window.finishOnStatus = next), ready(entries));
  await opener.click();
  await line.waitFor();
  await close();
  await panel.waitFor({ state: "detached" });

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
  const longTranscript = Array.from({ length: 100 }, (_, index) => ({
    kind: "speech",
    startMs: index * 4000,
    endMs: (index + 1) * 4000,
    text: `Synthetic line ${index + 1}`,
  }));
  await save(ready(longTranscript));
  await opener.click();
  await panel.getByText(labels.warning, { exact: true }).waitFor();
  assert.equal(await rows.getByRole("button").count(), 100);
  const focused = locator => locator.evaluate(element => element === document.activeElement);
  await button("again").focus();
  await page.keyboard.press("Tab");
  assert.ok(await focused(button("skip")));
  assert.ok(await button("skip").evaluate(element => element.clientWidth >= element.scrollWidth));
  await page.keyboard.press("Tab");
  assert.ok(await focused(button("playFirst")));
  await page.keyboard.press("Shift+Tab");
  assert.ok(await focused(button("skip")));
  const beforeSkip = await calls();
  await page.keyboard.press("Enter");
  assert.ok(await focused(page.getByRole("button", { name: labels.close, exact: true })));
  assert.equal(await page.evaluate(() => window.open), true);
  assert.deepEqual(await page.evaluate(() => window.moves), []);
  assert.equal(await page.getByRole("dialog").count(), 0);
  assert.deepEqual(await calls(), beforeSkip);
  console.log(`Transcript keyboard skip passed (${labels.language})`);
  console.log(`Transcription passed (${labels.language})`);
}

/** Only what the patient does in the transcript may keep the library open. */
async function checkReading(page, rows, button) {
  const reads = () => page.evaluate(() => window.reads);
  /** Longer than the app waits between two reports. */
  const settle = () => page.waitForTimeout(1100);
  async function counts(name, act) {
    await settle();
    const before = await reads();
    await act();
    await page.waitForFunction(n => window.reads > n, before).catch(() => {
      throw new Error(`${name} did not count as reading`);
    });
  }
  async function doesNotCount(name, act) {
    await settle();
    const before = await reads();
    await act();
    await settle();
    assert.equal(await reads(), before, name);
  }
  const words = rows.nth(2).getByRole("paragraph");
  const scrollBy = steps =>
    page.evaluate(async list => {
      for (const top of list) {
        scrollBy({ top, behavior: "instant" });
        await new Promise(requestAnimationFrame);
        await new Promise(requestAnimationFrame);
      }
    }, steps);

  await words.scrollIntoViewIfNeeded();
  await counts("the wheel", async () => {
    await words.hover();
    await page.mouse.wheel(0, 10);
  });
  await counts("the scroll bar", () => scrollBy([-6, -6, 6, 6]));
  await counts("a key on a line", async () => {
    await rows.getByRole("button").first().focus();
    await page.keyboard.press("Shift");
  });
  await counts("a key with nothing focused", async () => {
    await page.evaluate(() => document.activeElement.blur());
    await page.keyboard.press("ArrowDown");
  });
  await counts("selecting", () => words.evaluate(line => getSelection().selectAllChildren(line)));
  await page.evaluate(() => getSelection().removeAllRanges());

  await doesNotCount("a key elsewhere", async () => {
    await page.getByRole("slider").focus();
    await page.keyboard.press("Shift");
  });
  await doesNotCount("selecting elsewhere", () =>
    page.evaluate(() => getSelection().selectAllChildren(document.querySelector("h2"))),
  );
  await doesNotCount("one jump by the app", () => scrollBy([-6]));
  // Following a job asks Rust again and again, moves the focus, and adds text.
  await button("again").focus();
  await doesNotCount("a job that runs and ends", async () => {
    await page.evaluate(async () => {
      const wait = () => new Promise(resolve => setTimeout(resolve, 600));
      document.activeElement.click();
      for (const percent of [10, 20]) {
        await wait();
        window.job = { state: "transcribing", percent };
      }
      await wait();
      window.job = { state: "done" };
      await wait();
    });
  });
}

const overlapEntries = [
  { kind: "speech", startMs: 0, endMs: 1700, text: " The card says that you're seen." },
  { kind: "speech", startMs: 1700, endMs: 2920, text: " 20 milligrams." },
  { kind: "speech", startMs: 2920, endMs: 4640, text: " 15 million ramos." },
  { kind: "gap", startMs: 5000, endMs: 10_000 },
  { kind: "speech", startMs: 12_000, endMs: 13_000, text: " Gracias." },
];
const overlapIntervals = [
  { startMs: 400, endMs: 900 },
  // Across two lines.
  { startMs: 1887, endMs: 3473 },
  // Right after the gap, where the model wrote nothing.
  { startMs: 10_200, endMs: 11_000 },
  { startMs: 12_500, endMs: 12_900 },
  // Past the last audio that is left.
  { startMs: 3_731_000, endMs: 3_732_000 },
];

async function checkOverlap(page, labels) {
  await mockVisit(page);
  await page.goto("/");
  await page.getByRole("radio", { name: labels.language }).first().check();
  const panel = page.getByRole("region", { name: labels.region, exact: true });
  const opener = page.locator(".visits").getByRole("button", { name: new RegExp(`^${labels.openVisit}`) });
  const close = async () => {
    await page.getByRole("button", { name: labels.close }).click();
    await panel.waitFor({ state: "detached" });
  };
  const check = panel.getByRole("checkbox", { name: labels.overlapCheck, exact: true });
  const reviews = panel.getByRole("button", { name: new RegExp(`^${labels.review("")}`) });
  const rows = panel.getByRole("listitem");
  const save = (entries, overlap) =>
    page.evaluate(next => (window.saved = next), {
      state: "ready",
      language: "auto",
      entries,
      overlap,
    });
  const completed = intervals => ({ state: "completed", intervals });
  async function reopen(entries, overlap) {
    await close();
    await save(entries, overlap);
    await opener.click();
    await panel.getByText(labels.warning, { exact: true }).waitFor();
  }
  async function plays(control, positionMs) {
    await control();
    await page.waitForFunction(() => window.moves.length >= 2);
    assert.deepEqual(await page.evaluate(() => window.moves.splice(0)), [positionMs, "play"]);
  }
  const picture = name =>
    screenshots && panel.screenshot({ path: `${screenshots}/${name}-${labels.language}.png` });

  await page.locator('.library-key input[name="passphrase"]').fill("synthetic visit only");
  await page.getByRole("button", { name: labels.unlock, exact: true }).click();
  await opener.click();

  // Off by default, and out of reach until the optional model is there.
  await check.waitFor();
  assert.ok(await check.isDisabled());
  await panel.getByText(labels.overlapNeedsModel).waitFor();
  const optional = page.getByRole("region", { name: labels.overlapModel });
  await optional.getByRole("button", { name: labels.importModel }).click();
  await panel.getByText(labels.overlapAbout).waitFor();
  assert.ok(await check.isEnabled());
  assert.equal(await check.isChecked(), false);

  // The patient's choice is what Rust gets, each time.
  const start = panel.getByRole("button", { name: labels.start, exact: true });
  const cancel = panel.getByRole("button", { name: labels.cancel, exact: true });
  for (const checkOverlap of [false, true]) {
    await check.setChecked(checkOverlap);
    await start.click();
    await cancel.waitFor();
    assert.ok(await check.isDisabled());
    const last = await page.evaluate(() => window.transcriptCalls.at(-1));
    assert.deepEqual(last, ["start_transcription", { visitId, language: "auto", checkOverlap }]);
    if (!checkOverlap) await cancel.click();
  }
  await save(overlapEntries, completed(overlapIntervals));
  await page.evaluate(() => (window.job = { state: "done" }));
  await panel.getByText(labels.overlapMarked).waitFor();
  await panel.getByText(labels.warning, { exact: true }).waitFor();

  const checkMarks = async () => {
    // Two intervals meet no line, so they stand between the lines in order.
    const texts = await rows.allInnerTexts();
    assert.equal(texts.length, overlapEntries.length + 2);
    const marked = texts.map(text => text.includes(labels.overlapWarning));
    assert.deepEqual(marked, [true, true, true, false, true, true, true]);
    assert.ok(texts[3].includes(labels.gap));
    assert.ok(texts[4].includes("0:10.2–0:11.0"));
    assert.ok(texts[5].includes("Gracias."));
    assert.ok(texts[6].includes("1:02:11.0–1:02:12.0"));
  };
  await checkMarks();

  await page.emulateMedia({ forcedColors: "active" });
  try {
    for (const [selector, label] of [
      [".notice", "Transcript warning"],
      [".transcript.timed .overlap", "Overlap warning"],
    ]) {
      assert.ok(
        await panel.locator(selector).first().evaluate(element => {
          const style = getComputedStyle(element);
          const textColor = getComputedStyle(document.body).color;
          return ["Top", "Right", "Bottom", "Left"].every(
            side => style[`border${side}Style`] !== "none" && style[`border${side}Color`] === textColor,
          );
        }),
        `${label} should have a visible border using the system text color in forced-colors mode`,
      );
    }
  } finally {
    await page.emulateMedia({ forcedColors: null });
  }

  const viewport = page.viewportSize();
  await page.setViewportSize({ width: 360, height: 480 });
  const largeText = await page.addStyleTag({ content: ":root { font-size: 225% }" });
  await rows.getByRole("button").last().press("Tab");
  const closeButton = page.getByRole("button", { name: labels.close, exact: true });
  assert.ok(await closeButton.evaluate(button => {
    const { top, bottom, left, right } = button.getBoundingClientRect();
    const x = (left + right) / 2;
    return document.activeElement === button &&
      [top + 1, bottom - 1].every(y => button.contains(document.elementFromPoint(x, y)));
  }), "Close recording should be fully visible after tabbing through the transcript");
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await largeText.evaluate(style => style.remove());
  await page.setViewportSize(viewport);

  // One button for each interval that still has audio.
  assert.deepEqual(
    (await reviews.allInnerTexts()).map(name => name.replace("▶", "").trim()),
    ["0:00.0", "0:00.8", "0:10.0", "0:11.5"].map(labels.review),
  );
  assert.equal(await rows.nth(2).getByRole("button").count(), 1);
  assert.equal(await rows.nth(6).getByRole("button").count(), 0);
  for (const [index, positionMs] of [0, 887, 10_000, 11_500].entries()) {
    await plays(() => reviews.nth(index).click(), positionMs);
  }
  await plays(async () => {
    await reviews.nth(1).focus();
    await page.keyboard.press("Enter");
  }, 887);
  // Lines play from their own start, as they do without any marks.
  await plays(() => rows.nth(1).getByText("20 milligrams.").click(), 1700);
  await plays(() => rows.nth(2).getByRole("button").click(), 2920);
  // The warning itself is not a line to play.
  await rows.nth(2).getByText(labels.overlapWarning).click();
  await page.waitForTimeout(100);
  assert.deepEqual(await page.evaluate(() => window.moves), []);
  if (screenshots) {
    // Tall enough that the header does not cover any of it.
    await page.setViewportSize({ width: 960, height: 4000 });
    await picture("overlap");
    await page.emulateMedia({ colorScheme: "dark" });
    await page.setViewportSize({ width: 390, height: 5000 });
    await picture("overlap-dark-narrow");
    await page.emulateMedia({ colorScheme: "light" });
    await page.setViewportSize({ width: 1280, height: 720 });
  }
  const overflows = await page.evaluate(
    () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
  );
  assert.equal(overflows, false);

  await reopen(overlapEntries, completed(overlapIntervals));
  await checkMarks();
  assert.equal(await check.isChecked(), false, "each recording starts with the check off");

  // No text at all.
  await reopen([], completed([{ startMs: 1937, endMs: 3405 }]));
  await panel.getByText(labels.noSpeech).waitFor();
  assert.equal(await rows.count(), 1);
  await plays(() => reviews.click(), 937);

  // Nothing marked, not checked, and failed are three different messages.
  const results = [
    [completed([]), labels.overlapUnmarked],
    [{ state: "skipped" }, labels.overlapSkipped],
    [{ state: "unavailable" }, labels.overlapUnavailable],
  ];
  for (const [overlap, message] of results) {
    await reopen(overlapEntries, overlap);
    for (const [, other] of results) {
      assert.equal(await panel.getByText(other).count(), other === message ? 1 : 0);
    }
    assert.equal(await rows.count(), overlapEntries.length);
    assert.equal(await panel.getByText(labels.overlapWarning).count(), 0);
  }
  await picture("overlap-unavailable");

  // Without audio, the warnings stay but nothing can be played.
  await page.evaluate(() => (window.playable = false));
  await reopen(overlapEntries, completed(overlapIntervals));
  await checkMarks();
  assert.equal(await panel.getByRole("button").count(), 0);
  await page.evaluate(() => (window.playable = true));

  await reopen(overlapEntries, completed(overlapIntervals));
  await page.evaluate(() => (window.unlocked = window.open = false));
  await panel.waitFor({ state: "detached" });
  assert.equal(await page.locator(".overlap").count(), 0);
  console.log(`Overlapping voices passed (${labels.language})`);
}
