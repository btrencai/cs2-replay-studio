// Safe-close coordination for the native close button, the in-app close
// button and Alt+F4. All of them arrive as one close request. A close may only
// proceed once every queued or in-flight settings write has settled. A failed
// write must keep the window open with a clear prompt (or let the user
// explicitly give up saving) instead of silently dropping the draft.

export type CloseOutcome =
  | { action: "proceed" }
  | { action: "wait" }
  | { action: "stay"; message: string };

export type CloseEngine = {
  /** Flush the debounce timer and wait for every queued/running write. */
  flush(): Promise<{ ok: boolean; error: string }>;
  /** Ask the user whether to give up saving and exit anyway. */
  confirmDiscard: (message: string) => boolean | Promise<boolean>;
  /** Message shown after a failed write, before asking whether to discard. */
  failedMessage: (error: string) => string;
  /** How long a close may wait for a stuck save before answering "wait" (ms). */
  delay?: number;
  setTimer?: (run: () => void, ms: number) => unknown;
  clearTimer?: (handle: unknown) => void;
};

export function createCloseGuard(engine: CloseEngine) {
  let attempt = 0;
  let waiting = false;
  const clearTimer =
    engine.clearTimer ?? ((handle: unknown) => clearTimeout(handle as number));

  // The flush can never hang a close request forever: if the save does not
  // settle within `delay` ms we answer "wait" and the window stays open.
  async function flushWithTimeout(): Promise<
    { ok: boolean; error: string } | { action: "wait" }
  > {
    const ms = engine.delay ?? 400;
    const setTimer =
      engine.setTimer ?? ((run: () => void, t: number) => setTimeout(run, t));
    let timer: unknown;
    const guard = new Promise<{ action: "wait" }>((resolve) => {
      timer = setTimer(() => resolve({ action: "wait" }), ms);
    });
    try {
      return await Promise.race([engine.flush(), guard]);
    } finally {
      if (timer !== undefined) clearTimer(timer);
    }
  }

  async function request(): Promise<CloseOutcome> {
    // Repeated close requests while a flush is already running are ignored;
    // only the first one decides, and the window stays open until it does.
    if (waiting) return { action: "wait" };
    waiting = true;
    const current = ++attempt;
    try {
      const outcome = await flushWithTimeout();
      if (current !== attempt) return { action: "wait" };
      if ("action" in outcome) return outcome;
      if (!outcome.ok) {
        const message = engine.failedMessage(outcome.error);
        if (await engine.confirmDiscard(message)) return { action: "proceed" };
        return { action: "stay", message };
      }
      return { action: "proceed" };
    } finally {
      if (current === attempt) waiting = false;
    }
  }

  return {
    request,
    busy: () => waiting,
    /** Allow a later close attempt to run (used when a new save is queued). */
    reset() {
      attempt += 1;
      waiting = false;
    },
  };
}
