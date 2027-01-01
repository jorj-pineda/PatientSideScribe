import assert from "node:assert/strict";

const cases = [
  {
    language: "English",
    region: "Transcription model",
    missing: "No model has been added.",
    present: "A model file is saved.",
    import: "Import model…",
    importing: "Importing and checking the model.",
    imported: "Model imported.",
    replace: "Replace model…",
    verify: "Check model",
    verified: "The model is complete and unchanged.",
    cancel: "Cancel",
    retry: "Try again",
    canceled: "Canceled. Nothing was changed.",
    errors: {
      incomplete: "That file is incomplete.",
      wrongFile: "That is not the right file",
      busy: "The app is still working on the model.",
      diskFull: "There is not enough free disk space.",
      changed: "The saved model is damaged or was changed.",
    },
    notInstalled: "The model file is no longer there.",
    unsafeLocation: "The app found a link or an unexpected item",
    stoppedByRecording: "Recording comes first",
    otherField: "Library passphrase",
    overlapRegion: "Overlapping voices model (optional)",
    overlapWrongFile: "Choose the model.onnx file",
  },
  {
    language: "Español",
    region: "Modelo de transcripción",
    missing: "No hay ningún modelo.",
    present: "Hay un modelo guardado.",
    import: "Importar modelo…",
    importing: "Importando y verificando el modelo.",
    imported: "Modelo importado.",
    replace: "Reemplazar modelo…",
    verify: "Verificar modelo",
    verified: "El modelo está completo y sin cambios.",
    cancel: "Cancelar",
    retry: "Intentar de nuevo",
    canceled: "Cancelado. No se modificó nada.",
    errors: {
      incomplete: "El archivo está incompleto.",
      wrongFile: "No es el archivo correcto",
      busy: "La aplicación todavía está trabajando con el modelo.",
      diskFull: "No hay suficiente espacio en el disco.",
      changed: "El modelo guardado está dañado o cambió.",
    },
    notInstalled: "El modelo ya no está en la computadora.",
    unsafeLocation: "Hay un enlace o un elemento inesperado",
    stoppedByRecording: "La grabación tiene prioridad",
    otherField: "Contraseña de la biblioteca",
    overlapRegion: "Modelo para detectar voces simultáneas (opcional)",
    overlapWrongFile: "Elija el archivo model.onnx",
  },
];

/** Set MODEL_SCREENSHOTS to a folder to keep pictures of the panel. */
const screenshots = process.env.MODEL_SCREENSHOTS;

export async function checkModelSetup(page) {
  await page.addInitScript(() => {
    window.phase = "idle";
    window.hasModel = false;
    window.modelCalls = [];
    window.__TAURI_INTERNALS__ = {
      async invoke(command, args) {
        if (command === "recording_status") {
          return window.phase === "interrupted"
            ? { phase: window.phase, reason: "noMicrophone", saved: null }
            : { phase: window.phase };
        }
        if (command === "library_status") {
          return { keyState: "ready", unlocked: false, transcription: null };
        }
        if (command === "list_visits") return { visits: [], skipped: 0 };
        if (command === "has_model") {
          if (window.hasModel instanceof Error) throw window.hasModel.message;
          return window.hasModel;
        }
        if (command === "microphone_name") return "Synthetic Microphone";
        if (command === "begin_recording_consent") {
          return { attemptId: "1", promptVersion: "recording-2" };
        }
        if (command === "start_recording") {
          window.phase = "starting";
          return;
        }
        window.modelCalls.push([command, args]);
        if (command === "cancel_model_task") {
          window.finishTask("canceled");
          return;
        }
        // The test settles the task, as Rust does when its work ends.
        return new Promise((resolve, reject) => {
          window.finishTask = error => (error ? reject(error) : resolve());
        });
      },
    };
  });

  for (const labels of cases) {
    await page.goto("/");
    await page.getByRole("radio", { name: labels.language }).check();
    const panel = page.getByRole("region", { name: labels.region });
    const button = (action, heading = labels.region) =>
      page.getByRole("button", { name: `${labels[action]}, ${heading}`, exact: true });
    const optionalButton = action => button(action, labels.overlapRegion);
    const status = panel.getByRole("status");
    const finish = error => page.evaluate(result => window.finishTask(result), error);
    const seesStatus = text => status.getByText(text).waitFor();
    const statusHasFocus = () =>
      page.waitForFunction(() => document.activeElement?.closest('[role="status"]'));
    const picture = name =>
      screenshots && panel.screenshot({ path: `${screenshots}/${name}-${labels.language}.png` });

    // Nothing is claimed about a model that has not been added.
    await seesStatus(labels.missing);
    assert.equal(await button("verify").count(), 0);
    await optionalButton("import").waitFor();
    await picture("missing");

    // Works from the keyboard, and shows only Cancel while it runs.
    await button("import").focus();
    await page.keyboard.press("Enter");
    await seesStatus(labels.importing);
    await statusHasFocus();
    await page.keyboard.press("Tab");
    await picture("importing");
    assert.equal(await panel.getByRole("button").count(), 1);
    await page.keyboard.press("Enter");
    await seesStatus(labels.canceled);

    for (const error of ["incomplete", "wrongFile", "busy", "diskFull"]) {
      await button("import").click();
      await finish(error);
      await seesStatus(labels.errors[error]);
      assert.equal(await button("verify").count(), 0);
    }
    await picture("error");

    await button("import").click();
    await finish();
    await seesStatus(labels.imported);
    await statusHasFocus();
    await picture("imported");

    // The webview asks for the picker and never names a file.
    const calls = await page.evaluate(() => window.modelCalls);
    for (const [command, args] of calls) {
      assert.deepEqual(args ?? {}, command === "cancel_model_task" ? {} : { kind: "speech" });
    }

    // The optional model has its own panel, and neither changes the other.
    const optional = page.getByRole("region", { name: labels.overlapRegion });
    await optional.getByRole("status").getByText(labels.missing).waitFor();
    for (const [error, message] of [
      ["wrongFile", labels.overlapWrongFile],
      [undefined, labels.imported],
    ]) {
      await optionalButton("import").click();
      await optionalButton("cancel").waitFor();
      await finish(error);
      await optional.getByRole("status").getByText(message).waitFor();
    }
    const last = await page.evaluate(() => window.modelCalls.at(-1));
    assert.deepEqual(last, ["import_model", { kind: "overlap" }]);
    await seesStatus(labels.imported);

    // A file that is only present is not reported as checked.
    await page.addInitScript(() => (window.hasModel = true));
    await page.reload();
    await seesStatus(labels.present);
    await optionalButton("verify").waitFor();
    await optionalButton("replace").waitFor();
    await picture("present");
    await button("verify").click();
    await finish();
    await seesStatus(labels.verified);

    await button("verify").click();
    await finish("changed");
    await seesStatus(labels.errors.changed);
    await button("replace").click();
    await button("cancel").click();
    await seesStatus(labels.canceled);
    assert.equal(await button("verify").count(), 1);

    // Finishing does not take focus from another field.
    await button("replace").click();
    const elsewhere = page.getByLabel(labels.otherField);
    await elsewhere.focus();
    await finish();
    await seesStatus(labels.imported);
    assert.ok(await elsewhere.evaluate(field => field === document.activeElement));

    // A recording hides the panel and stops its task. The reason is there afterward.
    await button("verify").click();
    await startRecording(page);
    await panel.waitFor({ state: "detached" });
    await finish("recording");
    await page.evaluate(() => (window.phase = "interrupted"));
    await seesStatus(labels.stoppedByRecording);
    assert.equal(await statusFocused(page), false);

    await button("verify").click();
    await finish("notInstalled");
    await seesStatus(labels.notInstalled);
    await button("import").waitFor();
    assert.equal(await button("verify").count(), 0);

    await page.addInitScript(() => (window.hasModel = new Error("unsafeLocation")));
    await page.reload();
    await seesStatus(labels.unsafeLocation);
    await optionalButton("retry").waitFor();
    await page.evaluate(() => (window.hasModel = false));
    await button("retry").click();
    await seesStatus(labels.missing);
    await button("import").waitFor();
    await page.addInitScript(() => (window.hasModel = false));
    console.log(`Model setup passed (${labels.language})`);
  }
}

const statusFocused = page =>
  page.evaluate(() => Boolean(document.activeElement?.closest('[role="status"]')));

async function startRecording(page) {
  await page.locator("button.record").first().click();
  const dialog = page.locator("dialog[open]");
  await dialog.locator('input[type="checkbox"]').check();
  await dialog.locator("button[type=submit]").click();
}
