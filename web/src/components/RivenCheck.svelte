<!-- Checking a riven by hand: its weapon, stats and numbers in, grades and prices out. -->
<script lang="ts" module>
  import type { OwnedRiven } from "../types/OwnedRiven";

  type Line = { stat: string; value: number | null };
  const blank = (): Line => ({ stat: "", value: null });
  // Kept while the app is open, so a look at another page loses nothing.
  const form = $state({ weapon: "", positives: "3" as "2" | "3", negative: true, rank: 8, up: [blank(), blank(), blank()], down: blank() });

  /** Another weapon, with the stats still to pick. */
  export function checkWeapon(name: string) {
    Object.assign(form, { weapon: name, up: [blank(), blank(), blank()], down: blank() });
  }
  /** A riven from the inventory, as it is at rank 8. */
  export function checkOwned(r: OwnedRiven) {
    const line = (g: OwnedRiven["stats"][number]): Line => ({ stat: g.stat, value: Math.round(g.value * 10) / 10 });
    const up = r.stats.filter((g) => !g.negative).map(line);
    const down = r.stats.find((g) => g.negative);
    Object.assign(form, {
      weapon: r.weapon, positives: r.positives === 2 ? "2" : "3", negative: !!down, rank: 8,
      up: [up[0] ?? blank(), up[1] ?? blank(), up[2] ?? blank()], down: down ? line(down) : blank(),
    });
  }
</script>

<script lang="ts">
  import { api } from "../lib/api";
  import { fmt } from "../lib/format";
  import { gradeClass, impossible, median } from "../lib/riven";
  import type { RivenGrades } from "../types/RivenGrades";
  import type { RivenListings } from "../types/RivenListings";
  import type { RivenRow } from "../types/RivenRow";
  import type { RivenTable } from "../types/RivenTable";
  import type { StatRow } from "../types/StatRow";
  import Art from "./Art.svelte";
  import Card from "./Card.svelte";
  import Plat from "./Plat.svelte";
  import RivenStats from "./RivenStats.svelte";
  import Seg from "./Seg.svelte";

  let { weapons }: { weapons: RivenRow[] } = $props();
  const COUNTS = [["2", "2 positives"], ["3", "3 positives"]] as const;

  const weapon = $derived(weapons.find((w) => w.name.toLowerCase() === form.weapon.trim().toLowerCase()) ?? null);
  const name = $derived(weapon?.name ?? "");
  const up = $derived(form.up.slice(0, Number(form.positives)));
  const chosen = $derived(up.map((l) => l.stat).filter(Boolean));

  // What the weapon can roll with this many stats.
  let table = $state<StatRow[]>([]);
  let error = $state("");
  $effect(() => {
    const path = `riven?weapon=${encodeURIComponent(name)}&pos=${form.positives}&neg=${form.negative ? 1 : 0}`;
    error = "";
    if (!name) { table = []; return; }
    const ctl = new AbortController();
    api<RivenTable | { error: string }>(path, undefined, ctl.signal).then((t) => {
      if (ctl.signal.aborted) return;
      if ("error" in t) error = t.error;
      else table = t.stats;
    }).catch((e) => { if (!ctl.signal.aborted) error = (e as Error).message; });
    return () => ctl.abort();
  });
  // What was picked for another weapon goes when this one cannot roll it that way.
  $effect(() => {
    if (!table.length) return;
    for (const l of [...form.up, form.down]) {
      const s = table.find((x) => x.stat === l.stat);
      if (l.stat && !(l === form.down ? s?.negative : s?.positive)) Object.assign(l, blank());
    }
  });

  const typed = (l: Line) => l.stat && l.value != null && Number.isFinite(l.value) && l.value !== 0;
  const request = $derived({
    weapon: name, positives: Number(form.positives), negatives: form.negative ? 1 : 0, rank: form.rank,
    stats: [...up.filter(typed).map((l) => ({ stat: l.stat, value: Math.abs(l.value!), negative: false })),
      ...(form.negative && typed(form.down) ? [{ stat: form.down.stat, value: Math.abs(form.down.value!), negative: true }] : [])],
  });
  let grades = $state<RivenGrades | null>(null);
  $effect(() => {
    const body = request;
    if (!body.weapon || !body.stats.length) { grades = null; return; }
    const ctl = new AbortController();
    const timer = setTimeout(() => {
      api<RivenGrades>("riven/grade", body, ctl.signal).then((g) => { if (!ctl.signal.aborted) grades = g; })
        .catch((e) => { if (!ctl.signal.aborted) error = (e as Error).message; });
    }, 150);
    return () => { ctl.abort(); clearTimeout(timer); };
  });

  // One search on warframe.market, when asked for; it goes when the riven changes.
  const wanted = $derived(JSON.stringify([name, [...chosen].sort()]));
  let listings = $state<RivenListings | null>(null);
  let listingsError = $state("");
  let looking = $state(false);
  let search: AbortController | null = null;
  $effect(() => {
    void wanted;
    listings = null;
    listingsError = "";
    looking = false;
    return () => search?.abort();
  });
  async function look() {
    const ctl = (search = new AbortController());
    looking = true;
    listingsError = "";
    try {
      const found = await api<RivenListings>("riven/listings", { weapon: name, positives: chosen }, ctl.signal);
      if (!ctl.signal.aborted) listings = found;
    } catch (e) {
      if (!ctl.signal.aborted) listingsError = (e as Error).message;
    } finally {
      if (!ctl.signal.aborted) looking = false;
    }
  }

  const scale = $derived((form.rank + 1) / 9);
  function range(l: Line, negative: boolean): string {
    const s = table.find((x) => x.stat === l.stat);
    if (!s) return "";
    const [lo, hi] = negative ? [s.negMin ?? 0, s.negMax ?? 0] : [s.min, s.max];
    return `${(lo * scale).toFixed(1)} to ${(hi * scale).toFixed(1)}${s.unit}`;
  }
</script>

{#snippet line(l: Line, negative: boolean, label: string)}
  <div class="riv-line">
    <select aria-label={label} bind:value={l.stat} disabled={!table.length}>
      <option value="">{label}</option>
      {#each table.filter((s) => (negative ? s.negative : s.positive)) as s (s.stat)}
        <option value={s.stat} disabled={s.stat !== l.stat && (chosen.includes(s.stat) || (form.negative && form.down.stat === s.stat))}>{s.stat}{s.spliced ? " (spliced)" : ""}</option>
      {/each}
    </select>
    <input type="number" step="any" min="0" placeholder="Value" aria-label="{label}, value" bind:value={l.value} disabled={!l.stat} />
    <span class="range num">{range(l, negative)}</span>
  </div>
{/snippet}

<Card title="Check a riven">
  <div class="riv-form">
    <label class="field">Weapon
      <input type="text" list="riven-weapons" placeholder="Like Torid or Boltor Prime" autocomplete="off" spellcheck="false" bind:value={form.weapon} /></label>
    <datalist id="riven-weapons">{#each weapons as w (w.name)}<option value={w.name}></option>{/each}</datalist>
    <div class="row wrap">
      <Seg options={COUNTS} bind:value={form.positives} label="Positives" />
      <label class="check"><input type="checkbox" bind:checked={form.negative} />Has a negative</label>
      <label class="row muted">Card's rank <select aria-label="Card's rank" bind:value={form.rank}>{#each [0, 1, 2, 3, 4, 5, 6, 7, 8] as n}<option value={n}>{n}</option>{/each}</select></label>
    </div>
    {#each up as l, i}{@render line(l, false, `Positive ${i + 1}`)}{/each}
    {#if form.negative}{@render line(form.down, true, "Negative")}{/if}
  </div>
  <p class="footnote">Type the numbers without their sign. For damage to a faction, x1.45 on the card is 45.</p>
  {#if error}<div class="callout" style="margin-top:12px">{error}</div>{/if}

  {#if weapon}
    <div class="riv-head" style="margin-top:20px"><Art src={weapon.image} cls="lg" /><div class="grow"><div class="riv-weapon">{weapon.name}</div>
      <div class="muted">Disposition {weapon.disposition} <span title="{weapon.dots} of 5">{weapon.dotStr}</span></div></div>
      {#if grades?.overall && !grades.stats.some(impossible)}<span class="riv-overall {gradeClass(grades.overall)}" title="The average roll">{grades.overall}</span>{/if}</div>
    {#if grades?.stats.length}
      <RivenStats stats={grades.stats} />
      <p class="footnote">{form.rank < 8 ? "Values are shown as they are at rank 8. " : ""}Grades say how high the numbers rolled, not whether the stats suit the weapon.</p>
    {/if}
    <div class="figures" style="margin-top:16px">
      <div><b><Plat n={median(weapon.rerolled)} /></b><span>sold lately, rerolled</span></div>
      <div><b><Plat n={median(weapon.unrolled)} /></b><span>sold lately, unrolled</span></div>
      {#if listings}
        <div><b><Plat n={listings.lowest} /></b><span>{listings.count ? `lowest of ${fmt(listings.count)} listed` : "none listed"} with these positives</span></div>
        {#if listings.count}<div><b><Plat n={listings.median} /></b><span>median listing</span></div>{/if}
      {/if}
    </div>
    <div class="row wrap" style="margin-top:16px">
      <button class="primary" disabled={!chosen.length || looking} onclick={look}>{looking ? "Looking…" : "Find similar listings"}</button>
      {#if listings}<a href={listings.url} target="_blank" rel="noopener">See them on warframe.market</a>
      {:else if !chosen.length}<span class="muted">Pick at least one positive first.</span>{/if}
    </div>
    {#if listingsError}<div class="callout" style="margin-top:12px">{listingsError}</div>{/if}
  {:else if form.weapon.trim()}
    <p class="muted">No weapon with rivens has exactly this name yet. Pick one from the list.</p>
  {/if}
</Card>
