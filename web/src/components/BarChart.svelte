<!-- Amounts per day, week or month, one bar per series side by side. -->
<script lang="ts">
  import { axisNumbers, ticks, type Bucket } from "../lib/chart";
  import { fmt } from "../lib/format";
  type Series = { name: string; cls: "a" | "b"; values: number[] };
  let { buckets, series, label, unit = "" }: { buckets: Bucket[]; series: Series[]; label: string; unit?: string } = $props();

  const H = 200, TOP = 10, BOTTOM = 26, RIGHT = 6;
  let width = $state(500);
  let picked = $state<number | null>(null);
  const axis = $derived(ticks(0, Math.max(1, ...series.flatMap((s) => s.values)), 3));
  const labels = $derived(axisNumbers(axis));
  const LEFT = $derived(Math.max(...labels.map((l) => l.length)) * 7.5 + 12);
  const slot = $derived((width - LEFT - RIGHT) / buckets.length);
  const bar = $derived(Math.max(1, Math.min(24, (slot * 0.76 - 2 * (series.length - 1)) / series.length)));
  const y = (v: number) => H - BOTTOM - (v / axis[axis.length - 1]) * (H - TOP - BOTTOM);
  const mid = (i: number) => LEFT + slot * (i + 0.5);
  const left = (i: number, s: number) => mid(i) - (bar * series.length + 2 * (series.length - 1)) / 2 + s * (bar + 2);
  /** Rounded where the value ends, square on the baseline. */
  function shape(px: number, v: number) {
    const top = y(v), base = H - BOTTOM, r = Math.min(4, bar / 2, base - top);
    return `M${px} ${base}V${top + r}q0 ${-r} ${r} ${-r}H${px + bar - r}q${r} 0 ${r} ${r}V${base}z`;
  }
  const every = $derived(Math.max(1, Math.ceil(78 / slot)));
  const at = $derived(picked == null ? null : Math.min(picked, buckets.length - 1));

  function move(e: PointerEvent) {
    const px = e.clientX - (e.currentTarget as Element).getBoundingClientRect().left;
    picked = Math.max(0, Math.min(buckets.length - 1, Math.floor((px - LEFT) / slot)));
  }
  function keydown(e: KeyboardEvent) {
    const end = buckets.length - 1, now = picked ?? end + 1;
    const to = { ArrowLeft: now - 1, ArrowRight: now + 1, Home: 0, End: end }[e.key];
    if (to == null) return;
    e.preventDefault();
    picked = Math.max(0, Math.min(end, to));
  }
</script>

<div class="chart" bind:clientWidth={width}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <svg {width} height={H} role="img" tabindex="0" aria-label="{label}. Arrow keys read single bars."
    onpointermove={move} onpointerleave={() => (picked = null)} onkeydown={keydown} onblur={() => (picked = null)}>
    {#each axis as v, i}
      <line class="grid" x1={LEFT} x2={width - RIGHT} y1={y(v)} y2={y(v)} />
      <text class="y" x={LEFT - 10} y={y(v) + 4}>{labels[i]}</text>
    {/each}
    {#if at != null}<rect class="slot" x={LEFT + slot * at} y={TOP} width={slot} height={H - TOP - BOTTOM} />{/if}
    {#each buckets as b, i}
      {#each series as s, n}{#if s.values[i]}<path class="bar {s.cls}" d={shape(left(i, n), s.values[i])} />{/if}{/each}
      {#if i % every === 0 && mid(i) + 34 < width}<text class="x" x={Math.max(mid(i), LEFT + 26)} y={H - 6} text-anchor="middle">{b.short}</text>{/if}
    {/each}
  </svg>
  {#if at != null}
    <div class="chart-tip" class:flip={mid(at) > width * 0.6} style:left="{mid(at)}px" style:top="{TOP}px">
      {#each series as s}<span class="row"><i class="key {s.cls}"></i><b>{fmt(s.values[at])}{unit}</b> {s.name}</span>{/each}
      <span>{buckets[at].label}</span>
    </div>
  {/if}
  <span class="sr-only" aria-live="polite">{at != null ? `${buckets[at].label}: ${series.map((s) => `${s.name} ${fmt(s.values[at])}`).join(", ")}` : ""}</span>
</div>
