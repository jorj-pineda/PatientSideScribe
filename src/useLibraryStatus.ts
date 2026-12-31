import { useCallback, useEffect, useRef, useState } from "react";
import { type KeyError, libraryStatus, type LibraryView, toKeyError } from "./library";

const checkMs = 1000;

export type LibraryStatus =
  | { state: "checking" }
  | { state: "known"; view: LibraryView }
  | { state: "failed"; error: KeyError };

/** Asks Rust about once a second, because the library can lock by itself. */
export function useLibraryStatus(paused: boolean) {
  const [status, setStatus] = useState<LibraryStatus>({ state: "checking" });
  const asked = useRef(0);
  const answered = useRef(0);

  const refresh = useCallback(async () => {
    const question = ++asked.current;
    let next: LibraryStatus;
    try {
      next = { state: "known", view: await libraryStatus() };
    } catch (error) {
      next = { state: "failed", error: toKeyError(error) };
    }
    // An older answer could show a locked library as unlocked.
    if (question < answered.current) return;
    answered.current = question;
    setStatus((current) =>
      JSON.stringify(current) === JSON.stringify(next) ? current : next,
    );
  }, []);

  useEffect(() => {
    if (paused) return;
    const check = () => void refresh();
    check();
    const timer = window.setInterval(check, checkMs);
    window.addEventListener("focus", check);
    document.addEventListener("visibilitychange", check);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", check);
      document.removeEventListener("visibilitychange", check);
    };
  }, [paused, refresh]);

  return { status, refresh };
}
