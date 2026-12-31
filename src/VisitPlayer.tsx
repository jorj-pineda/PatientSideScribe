import { type Ref, useEffect, useId, useImperativeHandle, useRef, useState } from "react";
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

export type PlayerControls = { playFrom: (positionMs: number) => void };

type PendingSeek = {
  positionMs: number;
  timer: number | undefined;
  playAfter: boolean;
};

function parseTimeMs(value: string) {
  const time = value.trim();
  if (!/^([0-5]?\d|\d+:[0-5]\d):[0-5]\d$/.test(time)) return null;
  const seconds = time.split(":").reduce((total, part) => total * 60 + Number(part), 0);
  return seconds * 1000;
}

export function VisitPlayer({
  language,
  visit,
  controls,
  onError,
}: {
  language: Language;
  visit: VisitDetails;
  controls?: Ref<PlayerControls>;
  onError: (error: unknown) => void;
}) {
  const text = messages[language].library;
  const { id, durationMs } = visit;
  const [playback, setPlayback] = useState<Playback>({ state: "paused", positionMs: 0 });
  /** Where the slider is until Rust has moved there. */
  const [target, setTarget] = useState<number | null>(null);
  const pending = useRef<PendingSeek | null>(null);
  const timeId = useId();
  const [invalidTime, setInvalidTime] = useState(false);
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

  function cancelSeek() {
    window.clearTimeout(pending.current?.timer);
    pending.current = null;
  }

  useEffect(() => cancelSeek, [id]);

  async function startSeek(seek: PendingSeek) {
    window.clearTimeout(seek.timer);
    seek.timer = undefined;
    try {
      const next = await seekVisit(id, seek.positionMs);
      if (pending.current !== seek) return;
      setPlayback(next);
      if (seek.playAfter) void run(() => playVisit(id));
    } catch (error) {
      if (pending.current === seek) onError(error);
    } finally {
      if (pending.current === seek) {
        pending.current = null;
        setTarget(null);
      }
    }
  }

  function moveTo(positionMs: number, playNow = false) {
    const playAfter = playNow || pending.current?.playAfter === true;
    cancelSeek();
    const seek: PendingSeek = {
      positionMs: Math.round(Math.min(durationMs, Math.max(0, positionMs))),
      timer: undefined,
      playAfter,
    };
    pending.current = seek;
    setTarget(seek.positionMs);
    if (playNow) void startSeek(seek);
    else seek.timer = window.setTimeout(() => void startSeek(seek), seekDelayMs);
  }

  useImperativeHandle(controls, () => ({
    playFrom: (positionMs) => moveTo(positionMs, true),
  }));

  function toggle() {
    if (playing) {
      void run(async () => {
        await pauseVisit();
        return playbackStatus(id);
      });
      return;
    }
    const seek = pending.current;
    if (seek) {
      seek.playAfter = true;
      if (seek.timer !== undefined) void startSeek(seek);
    } else {
      void run(() => playVisit(id));
    }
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
        <button type="button" onClick={() => moveTo(playback.untilMs, true)}>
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
      <form
        className="time-jump field"
        onSubmit={(event) => {
          event.preventDefault();
          const value = new FormData(event.currentTarget).get("time");
          const time = parseTimeMs(String(value));
          const invalid = time === null || time > durationMs;
          setInvalidTime(invalid);
          if (!invalid) moveTo(time);
        }}
      >
        <label htmlFor={timeId}>{text.jumpTime}</label>
        <input
          id={timeId}
          name="time"
          type="text"
          autoComplete="off"
          aria-invalid={invalidTime}
          aria-describedby={invalidTime ? timeId + "-error" : undefined}
          onChange={() => setInvalidTime(false)}
        />
        <button type="submit">{text.go}</button>
        {invalidTime && (
          <p id={timeId + "-error"} className="message error" role="alert">
            {text.invalidTime(clockMs(durationMs))}
          </p>
        )}
      </form>
    </div>
  );
}
