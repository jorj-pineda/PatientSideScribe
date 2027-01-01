import assert from "node:assert/strict";

const cases = [
  {
    language: "English",
    open: "Record a visit…",
    retry: "Record another visit…",
    nothingRecorded: "Nothing was recorded",
    denied: "The app does not have permission to use the microphone.",
    askAgain: "To record again, ask everyone again first.",
    title: "Before you record",
    microphone: "The recording will use this microphone: ",
    microphoneMissing: "The app could not find a microphone.",
    ask: "Ask each person out loud",
    acknowledge: "I asked everyone, and each person said yes.",
    decline: "Do not record",
    declined: "You chose not to record. Nothing was recorded or saved.",
    start: "Start recording",
    starting: "Starting…",
    recording: "Recording",
    lid: "So does closing the lid or choosing Sleep.",
    maySleep: "The app could not keep the computer awake.",
    panels: ["Record a visit", "Your recordings", "Transcription model", "Overlapping voices model (optional)"],
  },
  {
    language: "Español",
    open: "Grabar una consulta…",
    retry: "Grabar otra consulta…",
    nothingRecorded: "No se grabó nada",
    denied: "La aplicación no tiene permiso para usar el micrófono.",
    askAgain: "Para grabar otra vez, primero vuelva a preguntarles a todos.",
    title: "Antes de grabar",
    microphone: "La grabación usará este micrófono: ",
    microphoneMissing: "La aplicación no encontró ningún micrófono.",
    ask: "Pregúntele en voz alta a cada persona",
    acknowledge: "Les pregunté a todos y cada persona dijo que sí.",
    decline: "No grabar",
    declined: "Eligió no grabar. No se grabó ni se guardó nada.",
    start: "Iniciar grabación",
    starting: "Iniciando…",
    recording: "Grabando",
    lid: "Si cierra la tapa o elige “Reposo” o “Suspender”, también termina.",
    maySleep: "La aplicación no pudo mantener activa la computadora.",
    panels: ["Grabar una consulta", "Sus grabaciones", "Modelo de transcripción", "Modelo para detectar voces simultáneas (opcional)"],
  },
];

export async function checkRecordingConsent(page) {
  await page.addInitScript(() => {
    window.microphone = "Synthetic Microphone";
    let attempt = 0;
    let phase = "idle";
    window.calls = [];
    window.maySleep = false;
    window.denyPermission = () => (phase = "interrupted");
    window.beginCapture = () => (phase = "recording");
    window.__TAURI_INTERNALS__ = {
      async invoke(command, args) {
        if (command === "recording_status") {
          if (phase === "interrupted") return { phase, reason: "permissionDenied", saved: null };
          return { phase, elapsedMs: 0, level: 0, quiet: false, possibleGaps: 0, maySleep: window.maySleep };
        }
        if (command === "library_status") {
          return { keyState: "ready", unlocked: false, transcription: null };
        }
        if (command === "list_visits") return { visits: [], skipped: 0 };
        if (command === "has_model") return false;
        if (command === "begin_recording_consent") {
          window.calls.push(command);
          return { attemptId: String(++attempt), promptVersion: "recording-2" };
        }
        if (command === "microphone_name") return window.microphone;
        window.calls.push([command, args]);
        if (command === "start_recording") phase = "starting";
      },
    };
  });

  /**
   * The color drawn just inside the left edge in high contrast mode. Computed
   * styles still give the color that the mode replaced.
   */
  async function highContrastFill(locator, inset) {
    await page.emulateMedia({ forcedColors: "active" });
    const { x, y, height } = await locator.boundingBox();
    const clip = { x: Math.round(x + inset), y: Math.round(y + height / 2), width: 1, height: 1 };
    const pixel = await page.screenshot({ clip });
    await page.emulateMedia({ forcedColors: null });
    return pixel.toString("base64");
  }

  for (const labels of cases) {
    await page.goto("/");
    const language = page.getByRole("radio", { name: labels.language });
    await language.waitFor();
    await page.keyboard.press("Tab");
    if (!(await language.isChecked())) await page.keyboard.press("ArrowRight");
    assert.ok(await language.evaluate(input => input.checked && input === document.activeElement));
    const picker = page.locator(".language-picker");
    assert.notEqual(
      await highContrastFill(picker.locator("input:checked + span"), 6),
      await highContrastFill(picker.locator("input:not(:checked) + span"), 6),
    );
    await page.emulateMedia({ forcedColors: "active" });
    const ring = picker.locator("input:focus + span");
    assert.ok(await ring.evaluate(span => {
      const style = getComputedStyle(span);
      return style.outlineStyle !== "none" &&
        style.outlineColor === getComputedStyle(document.body).color;
    }), "The language focus ring should use the system text color");
    await page.emulateMedia({ forcedColors: null });

    // Tab to the last model panel, then check that the sticky header never
    // hides the focused control on the way back to Record.
    await page.locator("main section:last-child button").waitFor();
    const originalSize = page.viewportSize();
    for (const [width, height] of [[960, 760], [360, 480]]) {
      await page.setViewportSize({ width, height });
      const controls = page.locator("main :is(button, input):enabled:visible");
      const count = await controls.count();
      for (let i = 0; i < count; i++) await page.keyboard.press("Tab");
      assert.ok(await controls.last().evaluate(control => control === document.activeElement));
      const headerBottom = await page.locator("header").evaluate(header =>
        header.getBoundingClientRect().bottom
      );
      for (let i = count - 2; i >= 0; i--) {
        await page.keyboard.press("Shift+Tab");
        const control = controls.nth(i);
        assert.ok(await control.evaluate(el => el === document.activeElement));
        const { y, height: controlHeight } = await control.boundingBox();
        assert.ok(y >= headerBottom + 5, `Header covers focus on control ${i + 1} at ${width}px`);
        assert.ok(y + controlHeight + 5 <= height, `Focus extends below the window at ${width}px`);
      }
      await page.keyboard.press("Shift+Tab");
    }
    await page.setViewportSize(originalSize);
    const light = page.locator(".light");
    const dialog = page.getByRole("dialog", { name: labels.title });
    const consent = dialog.getByRole("checkbox", { name: labels.acknowledge });
    const start = dialog.getByRole("button", { name: labels.start });
    const expected = [];

    // Everything on the page belongs to the patient. There is no sample visit.
    await page.getByRole("heading", { level: 1, name: "Patient Side Scribe" }).waitFor();
    assert.deepEqual(await page.locator("main h2:visible").allInnerTexts(), labels.panels);

    async function openAndConfirm(name = labels.open) {
      await page.getByRole("button", { name }).click();
      await dialog.getByText(labels.ask).waitFor();
      expected.push("begin_recording_consent");
      assert.equal(await consent.isChecked(), false);
      // The patient types nothing secret at the appointment.
      assert.equal(await dialog.locator("input:not([type=checkbox])").count(), 0);
      assert.equal(await start.isDisabled(), true);
      await consent.press("Enter");
      assert.deepEqual(await page.evaluate(() => window.calls), expected);

      await consent.check();
    }

    async function expectRefusal(attemptId) {
      await dialog.waitFor({ state: "hidden" });
      await page.getByText(labels.declined).waitFor();
      expected.push(["cancel_recording_consent", { attemptId }]);
      assert.deepEqual(await page.evaluate(() => window.calls), expected);
    }

    await openAndConfirm();
    await dialog.getByText(`${labels.microphone}Synthetic Microphone`).waitFor();
    await page.evaluate(() => (window.microphone = "Synthetic Headset"));
    await dialog.getByText(`${labels.microphone}Synthetic Headset`).waitFor();
    await page.evaluate(() => (window.microphone = null));
    await dialog.getByText(labels.microphoneMissing).waitFor();
    assert.equal(await consent.isChecked(), true);
    await page.keyboard.press("Escape");
    await expectRefusal("1");

    await openAndConfirm();
    await dialog.getByRole("button", { name: labels.decline }).click();
    await expectRefusal("2");

    async function submitConsent(attemptId) {
      await start.click();
      await page.getByRole("heading", { name: labels.starting }).waitFor();
      expected.push(["start_recording", {
        confirmation: { attemptId, promptVersion: "recording-2", acknowledged: true },
      }]);
      assert.deepEqual(await page.evaluate(() => window.calls), expected);
    }

    await page.evaluate(() => (window.microphone = "Synthetic Microphone"));
    await openAndConfirm();
    await submitConsent("3");
    await page.evaluate(() => window.denyPermission());
    await page.getByRole("heading", { name: labels.nothingRecorded }).waitFor();
    await page.getByText(labels.denied).waitFor();
    await page.getByText(labels.askAgain).waitFor();
    assert.deepEqual(await page.evaluate(() => window.calls), expected);

    await openAndConfirm(labels.retry);
    await submitConsent("4");
    const startingFill = await highContrastFill(light, 11);
    await page.evaluate(() => window.beginCapture());
    await page.getByRole("heading", { name: labels.recording, exact: true }).waitFor();
    assert.notEqual(await highContrastFill(light, 11), startingFill);
    await page.getByText(labels.lid).waitFor();
    assert.equal(await page.getByText(labels.maySleep).count(), 0);
    await page.evaluate(() => (window.maySleep = true));
    await page.getByText(labels.maySleep).waitFor();
    console.log(`Recording consent passed (${labels.language})`);
  }
}
