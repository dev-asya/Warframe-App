// A page's data: fetched when the page is shown, again whenever the engine announces one of its
// topics (or a resync), and while the game data is still downloading. Everything stops when the
// page goes: a late answer never reaches another page.

import { api, isLoading } from "./api";
import { on, type Topic } from "./app.svelte";

export type Loaded<T> = {
  readonly data: T | null;
  readonly error: string | null;
  /** The game data is still downloading (with its error, if the download failed). */
  readonly downloading: string | true | null;
  refresh(): Promise<void>;
};

/** A page is reloaded for new prices at most this often (ms). */
const PRICES_EVERY = 3000;

export function loader<T>(fetch: string | ((signal: AbortSignal) => Promise<T>), topics: Topic[] = []): Loaded<T> {
  const get = typeof fetch === "string" ? (signal: AbortSignal) => api<T>(fetch, undefined, signal) : fetch;
  const s = $state<{ data: T | null; error: string | null; downloading: string | true | null }>({
    data: null,
    error: null,
    downloading: null,
  });
  let ctl: AbortController | null = null;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let later: ReturnType<typeof setTimeout> | undefined;
  let pricing: ReturnType<typeof setTimeout> | undefined;
  // Once the page is gone nothing of it runs again: not a late topic, not a retry.
  let alive = true;

  async function run() {
    if (!alive) return;
    ctl?.abort();
    clearTimeout(retry);
    clearTimeout(later);
    clearTimeout(pricing);
    pricing = undefined;
    const mine = (ctl = new AbortController());
    try {
      const d = await get(mine.signal);
      if (mine.signal.aborted || !alive) return;
      if (isLoading(d)) {
        s.downloading = d.error ?? true;
        retry = setTimeout(run, 2500);
        return;
      }
      s.downloading = null;
      s.data = d;
      s.error = null;
    } catch (e) {
      if (mine.signal.aborted || !alive) return;
      s.error = (e as Error).message;
    }
  }
  // Prices arrive one by one, for minutes: the first shows at once, the rest every few seconds.
  let priced = 0;
  function onPrice() {
    if (pricing) return;
    pricing = setTimeout(() => {
      priced = Date.now();
      run();
    }, Math.max(300, priced + PRICES_EVERY - Date.now()));
  }
  /** A burst of topics is one reload. What was asked before the change can only be older. */
  function soon() {
    ctl?.abort();
    clearTimeout(retry);
    clearTimeout(later);
    later = setTimeout(run, 300);
  }

  $effect(() => {
    alive = true;
    run();
    const off = on([...topics.filter((t) => t !== "prices"), "resync"], soon);
    const offPrices = topics.includes("prices") ? on("prices", onPrice) : () => {};
    // Another account: what the page shows is not its, so it goes at once, and nothing of the
    // last account's request may land.
    const offAccount = on("account", () => {
      s.data = null;
      s.error = null;
      s.downloading = null;
      run();
    });
    return () => {
      alive = false;
      off();
      offPrices();
      offAccount();
      ctl?.abort();
      clearTimeout(retry);
      clearTimeout(later);
      clearTimeout(pricing);
      pricing = undefined;
    };
  });

  return {
    get data() { return s.data; },
    get error() { return s.error; },
    get downloading() { return s.downloading; },
    refresh: run,
  };
}

/** Runs `fn` every `ms` while the component lives and the window shows. */
export function every(fn: () => void, ms: number) {
  $effect(() => {
    const id = setInterval(() => document.hidden || fn(), ms);
    return () => clearInterval(id);
  });
}
