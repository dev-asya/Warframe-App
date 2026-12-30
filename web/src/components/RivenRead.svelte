<!-- The last riven read from the screen, with its grades and its listings once they arrive. -->
<script lang="ts">
  import { fmt } from "../lib/format";
  import { loader } from "../lib/loader.svelte";
  import { gradeClass, median } from "../lib/riven";
  import type { RivenResult } from "../types/RivenResult";
  import Art from "./Art.svelte";
  import Card from "./Card.svelte";
  import Plat from "./Plat.svelte";
  import RivenStats from "./RivenStats.svelte";

  const riven = loader<RivenResult | null>("riven/result", ["riven"]);
  const r = $derived(riven.data);
</script>

<Card title="Last read from the screen">
  {#if !r || (!r.weapon && !r.error)}
    <div class="empty"><b>No riven read yet</b>Open a riven in the game so its card shows (cycling it, or its own screen) and press the riven hotkey (F10 unless you changed it in Settings).</div>
  {:else if r.error}
    <div class="callout">{r.error}</div>
  {:else}
    {@const m = r.market}
    {@const rerolled = median(r.traded?.rerolled)}
    {@const unrolled = median(r.traded?.unrolled)}
    <div class="riv-head"><Art src={r.image} cls="lg" /><div class="grow"><div class="riv-weapon">{r.weapon}</div>
      <div class="muted">{r.positives} positives{r.negatives ? " and 1 negative" : ""}{r.unread ? `, ${r.unread} not readable` : ""}. Read {new Date(r.t * 1000).toLocaleString([], { weekday: "short", hour: "numeric", minute: "2-digit" })}.</div></div>
      {#if r.overall}<span class="riv-overall {gradeClass(r.overall)}" title="The average roll">{r.overall}</span>{/if}</div>
    <RivenStats stats={r.stats} />
    <div class="figures" style="margin-top:16px">
      <div><b><Plat n={m?.count ? m.lowest : null} /></b><span>{m ? `lowest of ${fmt(m.count)} listed with these positives` : r.marketError ? "warframe.market did not answer" : "looking up listings…"}</span></div>
      <div><b><Plat n={m?.median} /></b><span>median listing</span></div>
      <div><b><Plat n={rerolled} /></b><span>sold lately, rerolled</span></div>
      <div><b><Plat n={unrolled} /></b><span>sold lately, unrolled</span></div>
    </div>
    {#if m?.url}<p style="margin:10px 0 0"><a href={m.url} target="_blank" rel="noopener">See these listings on warframe.market</a></p>{/if}
  {/if}
</Card>
