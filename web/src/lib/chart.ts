// What the charts share: round axis steps, short axis numbers, calendar days and the buckets bars stand for.

export const DAY = 86400;

/** Round numbers that cover `lo` to `hi`, about `n` of them; whole numbers only. */
export function ticks(lo: number, hi: number, n = 4): number[] {
  // Far from zero the axis starts near the data; close to it, at zero.
  const from = lo > hi * 0.4 ? lo : 0;
  const raw = Math.max(1, (hi - from) / n);
  const pow = 10 ** Math.floor(Math.log10(raw));
  const step = Math.max(1, [1, 2, 2.5, 5, 10].map((m) => m * pow).find((s) => s >= raw && Number.isInteger(s)) ?? 10 * pow);
  const out: number[] = [];
  for (let v = Math.floor(from / step) * step; ; v += step) {
    out.push(v);
    if (v >= hi && out.length > 1) return out;
  }
}

/** Axis numbers: in full below 10,000, else 25K, 1.5M; one style for the whole axis. */
export function axisNumbers(values: number[]): string[] {
  const top = Math.max(...values);
  if (top < 10000) return values.map((v) => v.toLocaleString());
  const [unit, suffix] = top >= 1e6 ? [1e6, "M"] : [1e3, "K"];
  return values.map((v) => (v ? `${+(v / unit).toFixed(2)}${suffix}` : "0"));
}

const date = (t: number, o: Intl.DateTimeFormatOptions) => new Date(t * 1000).toLocaleDateString(undefined, { timeZone: "UTC", ...o });
/** History is kept by UTC day, so its dates are written in UTC. */
export const dayText = (t: number) => date(t, { day: "numeric", month: "short", year: "numeric" });
export const monthText = (t: number) => date(t, { month: "short", year: "numeric" });
export const shortDay = (t: number) => date(t, { day: "numeric", month: "short" });

export type Bucket = { t: number; label: string; short: string };

/** Whole days, weeks (from Monday) or months from `from` to `until`, whichever gives a readable number of bars. */
export function buckets(from: number, until: number): Bucket[] {
  const days = (until - from) / DAY;
  const out: Bucket[] = [];
  if (days > 200) {
    const d = new Date(from * 1000);
    for (let y = d.getUTCFullYear(), m = d.getUTCMonth(); ; m++) {
      const t = Date.UTC(y, m, 1) / 1000;
      if (t > until) return out;
      out.push({ t, label: monthText(t), short: monthText(t) });
    }
  }
  const step = days > 45 ? 7 * DAY : DAY;
  // The epoch began on a Thursday: Mondays are 4 days after a multiple of 7.
  const first = step === DAY ? Math.floor(from / DAY) * DAY : Math.floor((from / DAY - 4) / 7) * step + 4 * DAY;
  for (let t = first; t <= until; t += step) out.push({ t, label: step === DAY ? dayText(t) : `Week of ${dayText(t)}`, short: shortDay(t) });
  return out;
}

/** The bucket a time falls in: the last one that starts at or before it, -1 for none. */
export function bucketOf(list: Bucket[], t: number): number {
  let i = list.length - 1;
  while (i >= 0 && list[i].t > t) i--;
  return i;
}
