<!-- One measure over time. The pointer or the arrow keys pick a day and show its value. A stretch
     with no reading for over a month is bridged by a thin line: what lay between is not known. -->
<script lang="ts">
  import { axisNumbers, DAY, dayText, monthText, shortDay, ticks } from "../lib/chart";
  import { fmt } from "../lib/format";
  type Point = { t: number; v: number };
  let { points, from, until, name, unit = "" }: { points: Point[]; from: number; until: number; name: string; unit?: string } = $props();

  const H = 260, TOP = 12, BOTTOM = 26, RIGHT = 14;
  let width = $state(800);
  let picked = $state<number | null>(null);
  const axis = $derived(ticks(Math.min(...points.map((p) => p.v)), Math.max(...points.map((p) => p.v))));
  const labels = $derived(axisNumbers(axis));
  const LEFT = $derived(Math.max(...labels.map((l) => l.length)) * 7.5 + 12);
  const x = (t: number) => LEFT + ((t - from) / Math.max(DAY, until - from)) * (width - LEFT - RIGHT);
  const y = (v: number) => H - BOTTOM - ((v - axis[0]) / (axis[axis.length - 1] - axis[0])) * (H - TOP - BOTTOM);
  const line = (list: Point[]) => list.map((p, i) => `${i ? "L" : "M"}${x(p.t).toFixed(1)} ${y(p.v).toFixed(1)}`).join("");
  /** Unbroken stretches of readings, and the bridges between them. */
  const parts = $derived.by(() => {
    const runs: Point[][] = [], bridges: Point[][] = [];
    for (const p of points) {
      const last = runs.at(-1)?.at(-1);
      if (last && p.t - last.t <= 31 * DAY) runs.at(-1)!.push(p);
      else {
        if (last) bridges.push([last, p]);
        runs.push([p]);
      }
    }
    return { runs, bridges };
  });
  const dates = $derived.by(() => {
    const n = Math.max(2, Math.min(7, Math.floor((width - LEFT) / 130)));
    const text = until - from > 200 * DAY ? monthText : shortDay;
    return Array.from({ length: n }, (_, i) => from + ((until - from) * i) / (n - 1)).map((t) => ({ t, text: text(t) }));
  });
  // Another measure or range: the day picked may be gone.
  const at = $derived(picked == null ? null : (points[Math.min(picked, points.length - 1)] ?? null));
  const last = $derived(points[points.length - 1]);

  function move(e: PointerEvent) {
    const px = e.clientX - (e.currentTarget as Element).getBoundingClientRect().left;
    let best = 0;
    points.forEach((p, i) => { if (Math.abs(x(p.t) - px) < Math.abs(x(points[best].t) - px)) best = i; });
    picked = best;
  }
  function keydown(e: KeyboardEvent) {
    const end = points.length - 1, now = picked ?? end;
    const to = { ArrowLeft: now - 1, ArrowRight: now + 1, Home: 0, End: end }[e.key];
    if (to == null) return;
    e.preventDefault();
    picked = Math.max(0, Math.min(end, to));
  }
</script>

<div class="chart" bind:clientWidth={width}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <svg {width} height={H} role="img" tabindex="0" aria-label="{name} from {dayText(points[0].t)} ({fmt(points[0].v)}) to {dayText(last.t)} ({fmt(last.v)}). Arrow keys read single days."
    onpointermove={move} onpointerleave={() => (picked = null)} onkeydown={keydown} onblur={() => (picked = null)}>
    {#each axis as v, i}
      <line class="grid" x1={LEFT} x2={width - RIGHT} y1={y(v)} y2={y(v)} />
      <text class="y" x={LEFT - 10} y={y(v) + 4}>{labels[i]}</text>
    {/each}
    {#each dates as d, i}
      <text class="x" x={x(d.t)} y={H - 6} text-anchor={i === 0 ? "start" : i === dates.length - 1 ? "end" : "middle"}>{d.text}</text>
    {/each}
    {#each parts.bridges as b}<path class="bridge" d={line(b)} />{/each}
    {#each parts.runs as r}
      {#if r.length > 1}<path class="line" d={line(r)} />{:else}<circle class="dot small" cx={x(r[0].t)} cy={y(r[0].v)} r="2.5" />{/if}
    {/each}
    {#if at}<line class="cross" x1={x(at.t)} x2={x(at.t)} y1={TOP} y2={H - BOTTOM} />{/if}
    <circle class="dot" cx={x((at ?? last).t)} cy={y((at ?? last).v)} r="5" />
  </svg>
  {#if at}
    <div class="chart-tip" class:flip={x(at.t) > width * 0.6} style:left="{x(at.t)}px" style:top="{TOP}px"><b>{fmt(at.v)}{unit}</b><span>{dayText(at.t)}</span></div>
  {/if}
  <span class="sr-only" aria-live="polite">{at ? `${dayText(at.t)}: ${fmt(at.v)}` : ""}</span>
</div>
