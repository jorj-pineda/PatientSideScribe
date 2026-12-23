import { useEffect, useId, useState } from "react";
import { type Language, messages } from "./i18n";
import {
  pauseVisit,
  type Playback,
  playbackStatus,
  playVisit,
  seekVisit,
  type VisitDetails,
} from "./library";
import { clockMs } from "./visit";

const jumpMs = 10_000;
/** Long enough that dragging the slider seeks once, not at every step. */
const seekDelayMs = 150;

export function VisitPlayer({
  language,
  visit,
  onError,
}: {
  language: Language;
  visit: VisitDetails;
  onError: (error: unknown) => void;
}) {
  const text = messages[language].library;
  const { id, durationMs } = visit;
  const [playback, setPlayback] = useState<Playback>({ state: "paused", positionMs: 0 });
  /** Where the slider is until Rust has moved there. */
  const [target, setTarget] = useState<number | null>(null);
  const sliderId = useId();
  const playing = playback.state === "playing";
  const position = target ?? playback.positionMs;

  async function run(work: () => Promise<Playback>) {
    try {
      setPlayback(await work());
    } catch (error) {
      onError(error);
    }
  }

  // Rust can also stop by itself, for example at the end or for a consent prompt.
  useEffect(() => {
    if (!playing) return;
    let disposed = false;
    let timer: number | undefined;
    async function refresh() {
      try {
        const next = await playbackStatus(id);
        if (disposed) return;
        setPlayback(next);
        timer = window.setTimeout(refresh, 200);
      } catch (error) {
        if (!disposed) onError(error);
      }
    }
    void refresh();
    return () => {
      disposed = true;
      window.clearTimeout(timer);
    };
  }, [playing, id]);

  useEffect(() => {
    if (target === null) return;
    const timer = window.setTimeout(async () => {
      await run(() => seekVisit(id, target));
      setTarget((current) => (current === target ? null : current));
    }, seekDelayMs);
    return () => window.clearTimeout(timer);
  }, [target, id]);

  const moveTo = (positionMs: number) =>
    setTarget(Math.round(Math.min(durationMs, Math.max(0, positionMs))));

  function toggle() {
    void run(async () => {
      if (playing) {
        await pauseVisit();
        return playbackStatus(id);
      }
      if (target !== null) await seekVisit(id, target);
      return playVisit(id);
    });
  }

  function skipTo(positionMs: number) {
    void run(async () => {
      await seekVisit(id, positionMs);
      return playVisit(id);
    });
  }

  return (
    <div className="player">
      <div className="actions">
        <button type="button" className="primary play" onClick={toggle}>
          {playing ? text.pause : text.play}
        </button>
        <button type="button" onClick={() => moveTo(position - jumpMs)}>
          {text.back}
        </button>
        <button type="button" onClick={() => moveTo(position + jumpMs)}>
          {text.forward}
        </button>
      </div>
      <div role="status">
        {playback.state === "outputLost" && (
          <p className="message error">{text.outputLost}</p>
        )}
        {playback.state === "unreadable" && (
          <p className="message error">
            {text.unreadablePart(clockMs(playback.positionMs), clockMs(playback.untilMs))}
          </p>
        )}
      </div>
      {playback.state === "unreadable" && playback.untilMs < durationMs && (
        <button type="button" onClick={() => skipTo(playback.untilMs)}>
          {text.skipTo(clockMs(playback.untilMs))}
        </button>
      )}
      <label htmlFor={sliderId}>{text.position}</label>
      <input
        id={sliderId}
        type="range"
        min={0}
        max={durationMs}
        step={1000}
        value={position}
        aria-valuetext={text.positionOf(clockMs(position), clockMs(durationMs))}
        onChange={(event) => moveTo(event.target.valueAsNumber)}
      />
      <p className="times" aria-hidden="true">
        <span>{clockMs(position)}</span>
        <span>{clockMs(durationMs)}</span>
      </p>
    </div>
  );
}
