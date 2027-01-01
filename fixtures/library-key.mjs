import assert from "node:assert/strict";

const cases = [
  {
    language: "English",
    record: "Record a visit…",
    blocked: "Before you can record, finish the step under “Your recordings” below.",
    locale: "en",
    onePassword: "Choose one passphrase to open all your new recordings.",
    setup: "Set up your library",
    newPassphrase: "New passphrase",
    repeat: "Repeat the passphrase",
    continue: "Continue",
    mismatch: "The passphrases do not match.",
    tooShort: "Use at least 12 characters. Type both",
    writeDown: "Write down your recovery code",
    loss: "If you lose both your passphrase and this code, nobody can open your recordings, ever.",
    written: "I wrote it down",
    code: "Recovery code",
    finish: "Finish setup",
    showAgain: "Show the code again",
    wrongCode: "That is not the code the app showed.",
    noSetup: "The setup ended, so that code does not work.",
    cancelSetup: "Cancel setup",
    canceled: "Setup canceled.",
    created: "Your library is ready.",
    passphrase: "Library passphrase",
    unlock: "Unlock library",
    unlocked: "Library unlocked.",
    cannotUnlock: "The library did not unlock.",
    lock: "Lock library",
    locked: "Library locked.",
    lockedItself: "The library locked itself.",
    forgot: "I forgot my passphrase…",
    reset: "Save new passphrase",
    cancel: "Cancel",
    resetDone: "New passphrase saved.",
    notConfirmed: "Try the new one first.",
    open: "Open",
    older: "Unlock…",
    olderPassphrase: "Passphrase for this recording",
    olderSubmit: "Unlock",
    ownPassphrase: "This older recording has its own passphrase.",
    refresh: "Refresh list",
    unknown: "The app cannot open this recording.",
    close: "Close recording",
    play: "Play",
    delete: "Delete recording…",
    openDeleteTitle: "Delete this recording?",
    deleteLocked: "Delete without opening…",
    deleteTitle: "Delete without opening?",
    keep: "Keep recording",
    confirmDelete: "Delete recording",
    deleted: "Recording deleted.",
    inUse: "This recording is in use.",
    states: {
      visitsNeedKey: "Some recordings need library key files that are missing",
      repairable: "A library key file is missing. Use your recovery code",
      readOnly: "The recovery file is missing.",
      incomplete: "Library key files are missing.",
      mismatched: "The library key files are damaged or do not belong together.",
    },
    unsafeLocation: "The app found a link or an unexpected item where the library belongs",
  },
  {
    language: "Español",
    record: "Grabar una consulta…",
    blocked: "Para poder grabar, primero complete el paso en “Sus grabaciones”, más abajo.",
    locale: "es-MX",
    onePassword: "Elija una sola contraseña para abrir todas sus grabaciones nuevas.",
    setup: "Configure su biblioteca",
    newPassphrase: "Nueva contraseña",
    repeat: "Repita la contraseña",
    continue: "Continuar",
    mismatch: "Las contraseñas no coinciden.",
    tooShort: "Use al menos 12 caracteres. Escriba ambas",
    writeDown: "Anote su código de recuperación",
    loss: "Si pierde la contraseña y también este código, nadie podrá abrir sus grabaciones nunca más.",
    written: "Ya lo anoté",
    code: "Código de recuperación",
    finish: "Terminar configuración",
    showAgain: "Mostrar el código otra vez",
    wrongCode: "No es el código que mostró la aplicación.",
    noSetup: "La configuración terminó, así que ese código no sirve.",
    cancelSetup: "Cancelar configuración",
    canceled: "Configuración cancelada.",
    created: "Su biblioteca está lista.",
    passphrase: "Contraseña de la biblioteca",
    unlock: "Desbloquear biblioteca",
    unlocked: "Biblioteca desbloqueada.",
    cannotUnlock: "La biblioteca no se desbloqueó.",
    lock: "Bloquear biblioteca",
    locked: "Biblioteca bloqueada.",
    lockedItself: "La biblioteca se bloqueó sola.",
    forgot: "Olvidé mi contraseña…",
    reset: "Guardar nueva contraseña",
    cancel: "Cancelar",
    resetDone: "Nueva contraseña guardada.",
    notConfirmed: "Pruebe primero la nueva.",
    open: "Abrir",
    older: "Desbloquear…",
    olderPassphrase: "Contraseña de esta grabación",
    olderSubmit: "Desbloquear",
    ownPassphrase: "Esta grabación anterior tiene su propia contraseña.",
    refresh: "Actualizar la lista",
    unknown: "No se puede abrir esta grabación.",
    close: "Cerrar la grabación",
    play: "Reproducir",
    delete: "Eliminar la grabación…",
    openDeleteTitle: "¿Eliminar esta grabación?",
    deleteLocked: "Eliminar sin abrir…",
    deleteTitle: "¿Eliminar sin abrir?",
    keep: "Conservar la grabación",
    confirmDelete: "Eliminar la grabación",
    deleted: "Grabación eliminada.",
    inUse: "La grabación está en uso.",
    states: {
      visitsNeedKey: "Algunas grabaciones necesitan archivos de clave que faltan",
      repairable: "Falta un archivo de clave de la biblioteca. Para reemplazarlo",
      readOnly: "Falta el archivo de recuperación.",
      incomplete: "Faltan archivos de clave de la biblioteca.",
      mismatched: "Los archivos de clave de la biblioteca están dañados",
    },
    unsafeLocation: "Hay un enlace o un elemento inesperado en el lugar de la biblioteca",
  },
];

const code = "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV";
const passphrase = "imaginary teapot parade";
const newPassphrase = "pretend umbrella orchestra";
const olderPassphrase = "pretend hiccup diary";
/** Newest first, as Rust lists them. */
const visits = [
  { id: "0".repeat(32), key: "library" },
  { id: "1".repeat(32), key: "library" },
  { id: "2".repeat(32), key: "passphrase" },
  { id: "3".repeat(32), key: "unknown" },
];

/** Set LIBRARY_SCREENSHOTS to a folder to keep pictures of the panel. */
const screenshots = process.env.LIBRARY_SCREENSHOTS;

export async function checkLibraryKey(page) {
  await page.addInitScript(
    ({ code, visits, olderPassphrase }) => {
      window.keyState = "none";
      window.statusError = null;
      window.unlocked = false;
      window.passphrase = null;
      window.setup = null;
      window.allVisits = visits.map((visit, index) => ({
        ...visit,
        fileDateUnixMs: 1_900_000_000_000 - index * 86_400_000,
        audioFiles: 3,
        maxDurationMs: 15_000,
        hasEndFile: true,
      }));
      // A library can be set up only while no visit needs another one.
      window.visits = window.allVisits.filter(visit => visit.key === "passphrase");
      window.openId = null;
      window.fail = {};
      window.calls = [];

      const commands = {
        recording_status: () => ({ phase: "idle" }),
        has_model: () => false,
        library_status() {
          if (window.statusError) throw window.statusError;
          return { keyState: window.keyState, unlocked: window.unlocked, transcription: null };
        },
        list_visits: () => ({ visits: structuredClone(window.visits), skipped: 0 }),
        begin_library_setup({ passphrase }) {
          if (passphrase.length < 12) throw "passphraseTooShort";
          window.setup = passphrase;
          return code;
        },
        finish_library_setup({ code: typed }) {
          if (!window.setup) throw "noSetup";
          if (typed !== code) throw "wrongCode";
          window.passphrase = window.setup;
          window.setup = null;
          window.keyState = "ready";
        },
        cancel_library_setup: () => void (window.setup = null),
        unlock_library({ passphrase }) {
          if (passphrase !== window.passphrase) throw "cannotUnlock";
          window.unlocked = true;
        },
        lock_library() {
          window.unlocked = false;
          window.openId = null;
        },
        reset_library_passphrase({ code: typed, passphrase }) {
          if (typed !== code) throw "cannotUnlock";
          window.passphrase = passphrase;
          window.keyState = "ready";
        },
        open_visit({ visitId, passphrase }) {
          const { key } = window.visits.find(visit => visit.id === visitId);
          if (key === "library" ? !window.unlocked : passphrase !== olderPassphrase) {
            throw key === "library" ? "locked" : "cannotUnlock";
          }
          window.openId = visitId;
          return {
            id: visitId,
            key,
            confirmedAtUnixMs: 1_900_000_000_000,
            promptVersion: "recording-1",
            ending: { kind: "stopped" },
            durationMs: 15_000,
            possibleGaps: 0,
            playable: true,
            missingParts: 0,
            mismatched: false,
          };
        },
        close_visit: () => void (window.openId = null),
        delete_locked_visit({ visitId }) {
          window.visits = window.visits.filter(visit => visit.id !== visitId);
        },
        playback_status({ visitId }) {
          if (window.openId !== visitId) throw "locked";
          return { state: "paused", positionMs: 0 };
        },
        transcript_used({ visitId }) {
          if (window.openId !== visitId) throw "locked";
        },
        transcription_status: () => null,
        saved_transcript: () => ({
          state: "ready",
          language: "en",
          entries: [{ kind: "speech", startMs: 0, endMs: 4000, text: " Imaginary words." }],
          overlap: { state: "skipped" },
        }),
      };
      const quiet = /status$|^has_|^list_|^saved_|^transcript_used$|_consent$/;
      window.__TAURI_INTERNALS__ = {
        async invoke(command, args) {
          if (!quiet.test(command)) window.calls.push([command, args]);
          if (window.fail[command]) throw window.fail[command];
          if (!commands[command]) throw new Error(command);
          return commands[command](args ?? {});
        },
      };
    },
    { code, visits, olderPassphrase },
  );

  for (const labels of cases) {
    await page.goto("/");
    await page.getByRole("radio", { name: labels.language }).first().check();
    const panel = page.locator(".library");
    const part = page.locator(".library-key");
    const button = name => part.getByRole("button", { name: labels[name], exact: true });
    const field = name => part.getByLabel(labels[name], { exact: true });
    const record = page.getByRole("button", { name: labels.record });
    const sees = text => part.getByRole("status").getByText(text).waitFor();
    const set = values => page.evaluate(next => Object.assign(window, next), values);
    const takeCalls = () => page.evaluate(() => window.calls.splice(0));
    const statusHasFocus = () =>
      page.waitForFunction(() => document.activeElement?.closest('[role="status"]'));
    const hasFocus = locator => locator.evaluate(element => element === document.activeElement);
    const picture = name =>
      screenshots && panel.screenshot({ path: `${screenshots}/${name}-${labels.language}.png` });
    const pageHas = text => page.evaluate(t => document.body.innerText.includes(t), text);
    const startsWithOpen = new RegExp(`^${labels.open}`);
    const rows = page.locator(".visits > li");
    async function fillNew(first, second = first) {
      await field("newPassphrase").fill(first);
      await field("repeat").fill(second);
      await field("repeat").press("Enter");
    }

    // Recording waits for the setup, and the setup says why it matters.
    await part.getByRole("heading", { name: labels.setup }).waitFor();
    await part.getByText(labels.onePassword).waitFor();
    assert.equal(await page.locator("html").getAttribute("lang"), labels.locale);
    await page.getByText(labels.blocked).waitFor();
    assert.ok(await record.isDisabled());
    await picture("setup");
    await fillNew(passphrase, newPassphrase);
    await sees(labels.mismatch);
    await fillNew("short");
    await sees(labels.tooShort);
    await fillNew(passphrase);
    await part.getByRole("heading", { name: labels.writeDown }).waitFor();
    assert.ok(
      await page.evaluate(() => document.activeElement.closest(".write-down") !== null),
    );
    await part.getByText(labels.loss, { exact: true }).waitFor();
    assert.equal(await part.getByRole("status", { name: labels.code }).innerText(), code);
    assert.ok(await record.isDisabled());
    await picture("write-down");
    const { width, height } = page.viewportSize();
    await page.setViewportSize({ width: 320, height });
    await picture("write-down-narrow");
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await page.setViewportSize({ width, height });

    // The code is off the page while the patient types it from paper.
    await button("written").click();
    assert.equal(await pageHas(code), false);
    assert.ok(await field("code").evaluate(input => input === document.activeElement));
    await field("code").fill("0000-0000");
    await page.keyboard.press("Enter");
    await sees(labels.wrongCode);
    assert.equal(await field("code").inputValue(), "0000-0000");
    await picture("type-back");
    await button("showAgain").click();
    await part.getByText(labels.loss, { exact: true }).waitFor();
    await button("cancelSetup").click();
    await sees(labels.canceled);
    assert.equal(await pageHas(code), false);

    // Rust forgot the setup, for example because the library was locked.
    await fillNew(passphrase);
    await button("written").click();
    await set({ setup: null });
    await field("code").fill(code);
    await button("finish").click();
    await sees(labels.noSetup);

    await fillNew(passphrase);
    await button("written").click();
    await field("code").fill(code);
    await takeCalls();
    await button("finish").click();
    await sees(labels.created);
    await statusHasFocus();
    assert.deepEqual(await takeCalls(), [["finish_library_setup", { code }]]);
    assert.ok(await record.isEnabled());
    assert.equal(await page.getByText(labels.blocked).count(), 0);

    await page.evaluate(() => (window.visits = window.allVisits));
    await panel.getByRole("button", { name: labels.refresh }).click();
    await rows.nth(3).waitFor();

    // Locked, only the older recording can be opened, and all can be deleted.
    const openers = page.locator(".visits").getByRole("button", { name: startsWithOpen });
    assert.equal(await openers.count(), 0);
    assert.equal(await rows.getByRole("button", { name: labels.deleteLocked }).count(), 4);
    await rows.nth(2).getByText(labels.ownPassphrase).waitFor();
    await rows.nth(3).getByText(labels.unknown).waitFor();
    assert.equal(await rows.nth(3).getByRole("button").count(), 1);
    await picture("locked");

    await field("passphrase").fill("synthetic wrong guess");
    await field("passphrase").press("Enter");
    await sees(labels.cannotUnlock);
    assert.equal(await field("passphrase").inputValue(), "");
    await field("passphrase").fill(passphrase);
    await field("passphrase").press("Enter");
    await sees(labels.unlocked);
    assert.equal(await openers.count(), 2);

    // One unlock opens every new recording without asking again.
    const line = page.getByText("Imaginary words.");
    await takeCalls();
    for (const index of [0, 1]) {
      await rows.nth(index).getByRole("button", { name: startsWithOpen }).click();
      await line.waitFor();
      await line.dispatchEvent("wheel", { deltaY: 12, bubbles: true });
      await rows.nth(index).getByRole("button", { name: labels.play, exact: true }).waitFor();
    }
    await picture("open");
    const opened = visits.slice(0, 2).map(({ id }) => ["open_visit", { visitId: id, passphrase: null }]);
    assert.deepEqual(await takeCalls(), opened);

    // Closing the open-visit delete dialog returns focus to Delete recording….
    const openDelete = rows.nth(1).getByRole("button", { name: labels.delete });
    const openDialog = page.getByRole("dialog", { name: labels.openDeleteTitle });
    await openDelete.focus();
    await page.keyboard.press("Enter");
    await openDialog.waitFor();
    await page.keyboard.press("Escape");
    await openDialog.waitFor({ state: "hidden" });
    assert.ok(await hasFocus(openDelete));
    await openDelete.click();
    await openDialog.waitFor();
    await openDialog.getByRole("button", { name: labels.keep }).click();
    await openDialog.waitFor({ state: "hidden" });
    assert.ok(await hasFocus(openDelete));

    await button("lock").click();
    await sees(labels.locked);
    assert.equal(await line.count(), 0);

    // Going idle takes the text off the page without anyone asking for it.
    await field("passphrase").fill(passphrase);
    await button("unlock").click();
    await rows.nth(0).getByRole("button", { name: startsWithOpen }).click();
    await line.waitFor();
    await set({ unlocked: false, openId: null });
    await sees(labels.lockedItself);
    assert.equal(await line.count(), 0);
    await statusHasFocus();

    // An older recording opens with its own passphrase while the library is locked.
    const olderTrigger = rows.nth(2).getByRole("button", { name: labels.older });
    await olderTrigger.click();
    await rows.nth(2).getByRole("button", { name: labels.cancel, exact: true }).click();
    assert.ok(await hasFocus(olderTrigger));
    await olderTrigger.click();
    const older = rows.nth(2).getByLabel(labels.olderPassphrase);
    await older.fill(olderPassphrase);
    await rows.nth(2).getByRole("button", { name: labels.olderSubmit, exact: true }).click();
    await line.waitFor();
    await page.getByRole("button", { name: labels.close }).click();
    await line.waitFor({ state: "detached" });

    // A forgotten passphrase, with a typing mistake first.
    await button("forgot").click();
    await button("cancel").click();
    assert.ok(await hasFocus(button("forgot")));
    await button("forgot").click();
    await field("code").fill("0000-0000");
    await fillNew(newPassphrase);
    await sees(labels.cannotUnlock);
    assert.equal(await field("code").inputValue(), "0000-0000");
    await picture("reset");
    await field("code").fill(code);
    await fillNew(newPassphrase, passphrase);
    await sees(labels.mismatch);
    await takeCalls();
    await page.evaluate(() => (window.fail.reset_library_passphrase = "notConfirmed"));
    await fillNew(newPassphrase);
    await sees(labels.notConfirmed);
    await page.evaluate(() => (window.fail = {}));
    await fillNew(newPassphrase);
    await sees(labels.resetDone);
    const reset = ["reset_library_passphrase", { code, passphrase: newPassphrase }];
    assert.deepEqual(await takeCalls(), [reset, reset]);
    assert.equal(await pageHas(code), false);
    await field("passphrase").fill(newPassphrase);
    await button("unlock").click();
    await sees(labels.unlocked);

    // Deleting without opening needs its own confirmation.
    const dialog = page.getByRole("dialog", { name: labels.deleteTitle });
    const remove = rows.nth(3).getByRole("button", { name: labels.deleteLocked });
    await takeCalls();
    await remove.focus();
    await page.keyboard.press("Enter");
    await dialog.waitFor();
    assert.ok(
      await dialog
        .getByRole("button", { name: labels.keep })
        .evaluate(keep => keep === document.activeElement),
    );
    if (screenshots) {
      await page.screenshot({ path: `${screenshots}/delete-${labels.language}.png` });
    }
    await page.keyboard.press("Escape");
    await dialog.waitFor({ state: "hidden" });
    assert.ok(await hasFocus(remove));
    await remove.click();
    await dialog.waitFor();
    await dialog.getByRole("button", { name: labels.keep }).click();
    await dialog.waitFor({ state: "hidden" });
    assert.ok(await hasFocus(remove));
    assert.deepEqual(await takeCalls(), []);
    await page.evaluate(() => (window.fail.delete_locked_visit = "inUse"));
    await remove.click();
    await dialog.getByRole("button", { name: labels.confirmDelete }).click();
    await page.getByText(labels.inUse).waitFor();
    await statusHasFocus();
    assert.equal(await rows.count(), 4);
    await page.evaluate(() => (window.fail = {}));
    await remove.click();
    await dialog.getByRole("button", { name: labels.confirmDelete }).click();
    await page.getByText(labels.deleted).waitFor();
    await statusHasFocus();
    assert.equal(await rows.count(), 3);
    const deletion = ["delete_locked_visit", { visitId: visits[3].id }];
    assert.deepEqual(await takeCalls(), [deletion, deletion]);

    // Each problem with the key files stops recording and never offers a setup.
    await set({ unlocked: false });
    for (const [keyState, message] of Object.entries(labels.states)) {
      await set({ keyState });
      await part.getByText(message).waitFor();
      assert.ok(await record.isDisabled());
      assert.equal(await part.getByRole("heading", { name: labels.setup }).count(), 0);
      const expected = { readOnly: ["unlock"], repairable: ["reset"] }[keyState] ?? [];
      assert.equal(await part.getByRole("button").count(), expected.length);
      for (const name of expected) await button(name).waitFor();
      await picture(keyState);
    }
    await set({ statusError: "unsafeLocation" });
    await part.getByText(labels.unsafeLocation).waitFor();
    assert.ok(await record.isDisabled());

    // The recovery code repairs a set with a missing file.
    await set({ statusError: null, keyState: "repairable" });
    await field("code").fill(code);
    await fillNew(passphrase);
    await sees(labels.resetDone);
    assert.ok(await record.isEnabled());
    console.log(`Library key passed (${labels.language})`);
  }
}
