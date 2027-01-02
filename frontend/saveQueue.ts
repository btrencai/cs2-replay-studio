// Debounced, serialized settings save queue used by the editor's autosave.
// `settle()` is what the close path awaits: it fires the pending debounce and
// waits for every queued/in-flight write to finish, and returns the outcome of
// the *last* write so a failure can never be reported as success.

export type SaveResult = { ok: boolean; error: string };

export type SaveEngine = {
  /** Called for each snapshot to persist (serialized, never concurrent). */
  write: (snapshot: unknown) => Promise<void>;
  /** Debounce before a queued snapshot hits disk. */
  delay?: number;
  /** Overridable timer hooks so tests can drive the debounce deterministically. */
  setTimer?: (run: () => void, ms: number) => unknown;
  clearTimer?: (handle: unknown) => void;
  onSaving?: () => void;
  onSaved?: () => void;
  onFailed?: (error: string) => void;
};

type Pending = { snapshot: unknown; seq: number };

export function createSaveQueue(engine: SaveEngine) {
  const delay = engine.delay ?? 400;
  const setTimer =
    engine.setTimer ?? ((run: () => void, ms: number) => setTimeout(run, ms));
  const clearTimer =
    engine.clearTimer ?? ((handle: unknown) => clearTimeout(handle as number));
  let timer: unknown;
  let pending: Pending | null = null;
  let seq = 0;
  let chain: Promise<void> = Promise.resolve();
  let settled: SaveResult = { ok: true, error: "" };
  let failed: Pending | null = null;

  function cancelTimer() {
    if (timer !== undefined) clearTimer(timer);
    timer = undefined;
  }

  /** Queue the latest snapshot, replacing any earlier unsaved one. */
  function enqueue(snapshot: unknown) {
    seq += 1;
    pending = { snapshot, seq };
    cancelTimer();
    timer = setTimer(() => {
      timer = undefined;
      void flush();
    }, delay);
  }

  /** Write the queued snapshot now and return the serialized chain. */
  function flush(): Promise<void> {
    cancelTimer();
    const next = pending;
    pending = null;
    if (!next) return chain;
    engine.onSaving?.();
    chain = chain.then(async () => {
      try {
        await engine.write(next.snapshot);
        settled = { ok: true, error: "" };
        failed = null;
        if (next.seq === seq) engine.onSaved?.();
      } catch (error) {
        settled = {
          ok: false,
          error: error instanceof Error ? error.message : String(error),
        };
        failed = next;
        if (next.seq === seq) engine.onFailed?.(settled.error);
      }
    });
    return chain;
  }

  /**
   * Fire the debounce and wait until the queue is quiescent: every snapshot
   * that was pending at entry, every write already in flight, and every write
   * queued while we waited (chain identity changed) has completed. If the
   * queue keeps accepting new snapshots, report failure while the newest ones
   * are still pending instead of claiming success.
   */
  async function settle(): Promise<SaveResult> {
    if (failed && failed.seq === seq && !pending) {
      // A retry (e.g. close after a cancelled exit) re-attempts the snapshot
      // that failed only when it is still the newest one. A newer enqueue
      // (`seq` advanced) means the old failure must never overwrite it.
      pending = failed;
      failed = null;
    }
    for (let pass = 0; pass < 8; pass++) {
      await flush();
      if (pending) continue;
      const stable = chain;
      await stable;
      if (stable !== chain || pending) continue;
      return { ...settled };
    }
    return { ok: false, error: "保存尚未稳定，请稍后重试。" };
  }

  function outcome(): SaveResult {
    return { ...settled };
  }

  return {
    enqueue,
    flush,
    settle,
    outcome,
    hasPending: () => pending !== null,
    /** Test hook: the last snapshot that failed, if any. */
    failed: () => failed,
  };
}
