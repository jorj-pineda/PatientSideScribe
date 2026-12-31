import assert from "node:assert/strict";

const cases = [
  {
    language: "English",
    unlock: "Unlock…",
    submit: "Unlock",
    lock: "Lock recording",
    region: "Transcript of this recording",
    temporary: "The app cannot save transcripts yet.",
    auto: "Detect English or Spanish",
    wrongLanguage: "If you choose the wrong language, the text can come out translated.",
    other: "Spanish",
    start: "Transcribe",
    again: "Transcribe again",
    cancel: "Cancel transcription",
    loading: "Checking and loading the model…",
    transcribing: "Transcribing. This can take a while.",
    progress: "Progress",
    done: "Transcript ready.",
    noSpeech: "The model found no speech",
    canceled: "Transcription canceled.",
    notInstalled: "Import the model under",
    failed: "Transcription failed.",
    locked: "The recording was locked.",
    gap: "The audio from 0:05 to 0:10 is missing or damaged",
    warning:
      "This transcript was created by a local AI model. It can miss words, get them wrong, or include words nobody said. Play the recording to check anything important, such as medicines, doses, and instructions.",
  },
  {
    language: "Español",
    unlock: "Desbloquear…",
    submit: "Desbloquear",
    lock: "Bloquear la grabación",
    region: "Transcripción de la grabación",
    temporary: "La aplicación todavía no guarda transcripciones.",
    auto: "Detectar inglés o español",
    wrongLanguage: "Si elige el idioma equivocado, el texto puede salir traducido.",
    other: "Español",
    start: "Transcribir",
    again: "Transcribir de nuevo",
    cancel: "Cancelar transcripción",
    loading: "Comprobando y cargando el modelo…",
    transcribing: "Transcribiendo. Puede tardar.",
    progress: "Avance",
    done: "La transcripción está lista.",
    noSpeech: "El modelo no encontró voz",
    canceled: "Transcripción cancelada.",
    notInstalled: "Primero importe el modelo",
    failed: "La transcripción falló.",
    locked: "La grabación se bloqueó.",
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
];

/** Set TRANSCRIPT_SCREENSHOTS to a folder to keep pictures of the panel. */
const screenshots = process.env.TRANSCRIPT_SCREENSHOTS;

export async function checkTranscription(page) {
  await page.addInitScript(id => {
    window.open = false;
    window.job = null;
    window.startError = null;
    window.transcriptCalls = [];
    const visit = { id, fileDateUnixMs: 1_900_000_000_000, audioFiles: 3 };
    window.__TAURI_INTERNALS__ = {
      async invoke(command, args) {
        if (command === "recording_status") return { phase: "idle" };
        if (command === "has_sample_copy" || command === "has_model") return false;
        if (command === "list_visits") {
          return { visits: [{ ...visit, maxDurationMs: 15_000, hasEndFile: true }], skipped: 0 };
        }
        if (command === "unlock_visit") {
          window.open = true;
          return {
            id,
            confirmedAtUnixMs: 1_900_000_000_000,
            promptVersion: "recording-1",
            ending: { kind: "stopped" },
            durationMs: 3_730_000,
            possibleGaps: 0,
            playable: true,
            missingParts: 0,
            mismatched: false,
          };
        }
        if (command === "lock_visit") {
          window.open = false;
          window.job = null;
          return;
        }
        if (!window.open) throw "locked";
        if (command === "playback_status") return { state: "paused", positionMs: 0 };
        if (command === "transcription_status") return window.job;
        window.transcriptCalls.push([command, args]);
        if (command === "start_transcription") {
          if (window.startError) throw window.startError;
          window.job = { state: "loading" };
          return;
        }
        if (command === "cancel_transcription") {
          window.job = null;
          return;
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
    const calls = () => page.evaluate(() => window.transcriptCalls);
    const picture = name =>
      screenshots && panel.screenshot({ path: `${screenshots}/${name}-${labels.language}.png` });
    async function unlock() {
      await page.getByRole("button", { name: labels.unlock }).click();
      await page.locator('.visits input[name="passphrase"]').fill("synthetic visit only");
      await page.getByRole("button", { name: labels.submit, exact: true }).click();
      await panel.getByText(labels.temporary).waitFor();
    }

    await unlock();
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
    await report({ state: "done", entries });
    await seesStatus(labels.done);
    await panel.getByText(labels.warning, { exact: true }).waitFor();
    const rows = panel.getByRole("listitem");
    assert.equal(await rows.count(), 3);
    const row = index => rows.nth(index).innerText();
    assert.match(await row(0), /0:00–0:04\s+Take 50 mg, <b>not<\/b> 15 mg\./);
    assert.match(await row(1), /0:05–0:10/);
    assert.ok((await row(1)).includes(labels.gap));
    assert.match(await row(2), /1:02:03–1:02:05\s+No deje de tomarla\./);
    await picture("done");

    await button("again").click();
    await report({ state: "done", entries: [entries[1]] });
    await seesStatus(labels.noSpeech);
    await panel.getByText(labels.gap).waitFor();

    // Rust can lock by itself, and then no text may stay on the page.
    await button("again").click();
    await report({ state: "done", entries });
    await seesStatus(labels.done);
    await page.evaluate(() => (window.open = false));
    await page.getByText(labels.locked).waitFor();
    assert.equal(await page.getByText("Take 50 mg").count(), 0);

    await page.evaluate(() => (window.job = null));
    await unlock();
    await button("start").waitFor();
    assert.equal(await page.getByText("Take 50 mg").count(), 0);
    await page.getByRole("button", { name: labels.lock }).click();
    await panel.waitFor({ state: "detached" });
    await page.evaluate(() => (window.transcriptCalls = []));
    console.log(`Transcription passed (${labels.language})`);
  }
}
