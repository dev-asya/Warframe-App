<!-- The mods and arcanes of a build: held or not, and where the missing ones come from. -->
<script lang="ts">
  import { openDetails } from "../lib/app.svelte";
  import { percent } from "../lib/build";
  import { fmt, wiki } from "../lib/format";
  import type { BuildRow } from "../types/BuildRow";
  import type { Drop } from "../types/Drop";
  import Art from "./Art.svelte";
  import Icon from "./Icon.svelte";

  let { rows, onremove }: { rows: BuildRow[]; onremove?: (uid: string) => void } = $props();
  const ORDER: Record<string, number> = { missing: 0, rank: 1, have: 2 };
  const sorted = $derived([...rows].sort((a, b) => ORDER[a.state] - ORDER[b.state]));

  function place(d: Drop): string {
    const real = d.chance * (d.enemyDropChance != null ? d.enemyDropChance / 100 : 1);
    return [d.location, d.mode === "Enemy" ? "" : d.mode, d.rotation ? `rotation ${d.rotation}` : "", d.stage, percent(real)].filter(Boolean).join(", ");
  }
</script>

<div class="list">
  {#each sorted as r (r.uid)}
    <div class="list-row build-row">
      <Art src={r.image} cls="sm" />
      <div class="main">
        <div class="t"><button class="ghost build-name" onclick={() => openDetails("task:" + r.uid)}>{r.name}</button></div>
        {#if r.state === "missing"}
          {#each r.vendors as v}<div class="s wrap"><b>{v.from}</b>{v.cost ? `, ${v.cost}` : ""}{v.note ? `. ${v.note}` : ""}</div>{/each}
          {#each r.drops as d}<div class="s wrap">{place(d)}</div>{/each}
          {#if r.moreDrops}<div class="s"><button class="ghost build-name" onclick={() => openDetails("task:" + r.uid)}>{fmt(r.moreDrops)} more {r.moreDrops === 1 ? "place" : "places"}</button></div>{/if}
          {#if !r.vendors.length && !r.drops.length}<div class="s wrap">No source in the game data. <a href={wiki(r.name)} target="_blank" rel="noopener">Look it up on the wiki</a></div>{/if}
        {:else if r.state === "rank"}<div class="s wrap">Held at rank {r.heldRank ?? 0} of {r.rank}. Ranking it up takes Endo and credits.</div>
        {:else}<div class="s">{r.sub}</div>{/if}
      </div>
      <div class="side">
        {#if r.state === "missing"}<span class="pill bad">{r.need > 1 ? `${fmt(r.have)} of ${fmt(r.need)} copies` : "Missing"}</span>
          {#if r.onBoard}<span class="muted">On the farming board</span>{/if}
        {:else if r.state === "rank"}<span class="pill amber">Rank up</span>
        {:else}<span class="pill good">Owned</span>{/if}
      </div>
      {#if onremove}<button class="ghost icon" title="Leave {r.name} out" aria-label="Leave {r.name} out" onclick={() => onremove(r.uid)}><Icon name="x" /></button>{/if}
    </div>
  {/each}
</div>
