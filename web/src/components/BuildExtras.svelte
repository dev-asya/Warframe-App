<!-- What a build takes besides mods and arcanes: its Helminth ability and its archon shards. -->
<script lang="ts">
  import { act } from "../lib/api";
  import { changed, openDetails } from "../lib/app.svelte";
  import { place } from "../lib/build";
  import { fmt } from "../lib/format";
  import type { BuildView } from "../types/BuildView";
  import type { ShardRow } from "../types/ShardRow";
  import type { SubsumedView } from "../types/SubsumedView";
  import Art from "./Art.svelte";
  import Icon from "./Icon.svelte";

  // `draft`: the build is not kept yet, so nothing of it goes on the farming board from here.
  let { build, draft = false }: { build: BuildView; draft?: boolean } = $props();

  function how(s: SubsumedView): string {
    const a = s.ability;
    if (a.unlocked) return `Helminth has been fed ${a.frameName}`;
    if (a.frameName) return `Feed ${a.frameName} to Helminth to unlock it${s.frameOwned === false ? `. You have no ${a.frameName} to feed` : ""}`;
    return a.rank ? `Helminth's own, from its rank ${a.rank}` : "Helminth's own";
  }
  // On its own button: shards already in a Warframe are not known, so none is asked for unprompted.
  async function farm(r: ShardRow) {
    if (await act("manual/task", { uid: r.uid, onBoard: true, target: r.need }, "Added to the farming board")) await changed();
  }
</script>

{#if build.subsumed}
  {@const s = build.subsumed}
  <h3 class="build-part">Helminth ability</h3>
  <div class="list"><div class="list-row build-row">
    <Art src={s.ability.image} cls="sm" />
    <div class="main">
      <div class="t">{s.ability.name}</div>
      <div class="s wrap">{s.replaces != null ? `In place of ability ${s.replaces + 1}. ` : ""}{how(s)}</div>
    </div>
    <div class="side">
      {#if s.ability.unlocked}<span class="pill good">Unlocked</span>
      {:else if s.ability.unlocked === false}<span class="pill bad">Not unlocked</span>
        {#if s.onBoard}<span class="muted">{s.ability.frameName} is on the farming board</span>{/if}{/if}
    </div>
  </div></div>
{/if}
{#if build.shards.length}
  <h3 class="build-part">Archon shards</h3>
  <div class="list">
    {#each build.shards as r (r.uid)}
      <div class="list-row build-row">
        <Art src={r.image} cls="sm" />
        <div class="main">
          <div class="t">{fmt(r.need)} × <button class="ghost build-name" onclick={() => openDetails("task:" + r.uid)}>{r.name}</button></div>
          {#if r.have < r.need}
            {#if r.fusedFrom}<div class="s wrap">Fused by Helminth from {r.fusedFrom}</div>{/if}
            {#each r.drops as d}<div class="s wrap">{place(d)}</div>{/each}
          {/if}
        </div>
        <div class="side">
          <span class="pill {r.have >= r.need ? "good" : "bad"}">{fmt(r.have)} of {fmt(r.need)} loose</span>
          {#if r.onBoard}<span class="muted">On the farming board</span>
          {:else if !draft && r.have < r.need}<button onclick={() => farm(r)}><Icon name="plus" /> Farm it</button>{/if}
        </div>
      </div>
    {/each}
  </div>
  <p class="muted">{build.shardBonuses.length ? `Set to: ${build.shardBonuses.join("; ")}. ` : ""}Shards already in a Warframe are not counted.</p>
{/if}
