<!-- What the whole farming board takes together (src/tasks.rs totals): each material once, with
     what every task takes of it, how much of what is held to keep, and what is still to find. -->
<script lang="ts" module>
  const st = $state({ tab: "" as "" | "short" | "covered" | "all" });
</script>

<script lang="ts">
  import { act } from "../lib/api";
  import { app, changed, openDetails } from "../lib/app.svelte";
  import { fmt, wiki } from "../lib/format";
  import { loader } from "../lib/loader.svelte";
  import type { MaterialTotal } from "../types/MaterialTotal";
  import type { MaterialTotals } from "../types/MaterialTotals";
  import Art from "./Art.svelte";
  import ScanToggle from "./ScanToggle.svelte";
  import Seg from "./Seg.svelte";

  const plan = loader<MaterialTotals>("tasks/materials", ["catalog", "tasks", "inventory"]);
  // A mission changes the board without a topic of its own: follow its signature, as the board does.
  let sig: string | undefined;
  $effect(() => {
    const now = app.state?.tasks.sig;
    if (sig && now && now !== sig) plan.refresh();
    sig = now;
  });

  const PAGE = 12;
  let shown = $state(PAGE);
  const covered = (m: MaterialTotal) => m.have != null && m.have >= m.need;
  const groups = $derived.by(() => {
    const all = plan.data?.materials ?? [];
    return { short: all.filter((m) => !covered(m)), covered: all.filter(covered), all };
  });
  const tab = $derived(st.tab || (groups.short.length ? "short" : "covered"));
  const rows = $derived(groups[tab]);
  const tabs = $derived([["short", `To find ${fmt(groups.short.length)}`], ["covered", `Covered ${fmt(groups.covered.length)}`], ["all", "All"]] as const);
  $effect(() => {
    void tab;
    shown = PAGE;
  });

  async function setHeld(m: MaterialTotal, input: HTMLInputElement) {
    const text = input.value.trim();
    const count = Math.round(Number(text));
    if (text === "" || !Number.isFinite(count) || count < 0) {
      input.value = m.have == null ? "" : String(m.have);
      return;
    }
    if (await act("manual/count", { uid: m.uid, count })) await changed();
    else input.value = m.have == null ? "" : String(m.have);
  }
</script>

{#if plan.data && (plan.data.materials.length || plan.data.credits.need || plan.data.unknown.length)}
  {@const data = plan.data}
  {@const c = data.credits}
  <section class="card material-plan" aria-labelledby="material-plan-title">
    <div class="card-head">
      <h2 id="material-plan-title">Materials for everything here <span class="count">{fmt(data.materials.length)}</span></h2>
      <span class="grow"></span>
      {#if c.need}<span class={c.have != null && c.have < c.need ? "warn-text" : "muted"}>Credits: {c.have == null ? "" : `${fmt(c.have)} / `}{fmt(c.need)}{c.have != null && c.have < c.need ? `, ${fmt(c.need - c.have)} short` : ""}</span>{/if}
    </div>
    <p class="muted material-lead">All tasks added up, so nothing you hold is counted twice. Keep what is listed as covered: a task needs it. For what is crafted, such as Fieldron or alloys, the ingredients of the missing ones are listed too.</p>
    <ScanToggle />
    {#if !data.inventoryKnown}<p class="callout">No inventory loaded: type in what you hold, or have it read above.</p>{/if}
    {#if data.unranked.length}<p class="callout info">Your rank with {data.unranked.join(", ")} is not read yet, so this counts the first rank. Link your account in Settings to use your own.</p>{/if}
    {#if data.unknown.length}<p class="callout">Not included, because the game data has no recipe for them: {data.unknown.join(", ")}.</p>{/if}
    {#if data.materials.length}
      <div class="plan-tabs"><Seg options={tabs} bind:value={() => tab, (v) => (st.tab = v)} label="Materials" /></div>
      <div class="list">
        {#each rows.slice(0, shown) as m (m.uid)}
          <div class="list-row">
            <Art src={m.image} cls="sm" />
            <div class="main"><div class="t">{m.name}</div>
              <div class="s wrap">{m.uses.map((u) => `${u.name}: ${fmt(u.count)}`).join(" · ")}</div></div>
            <span class="material-status {m.have == null ? 'muted' : covered(m) ? 'lotus' : 'warn-text'}">
              {#if m.have == null}Count unknown
              {:else if m.have < m.need}{fmt(m.need - m.have)} to {m.crafted ? "craft" : "find"}
              {:else if m.have === m.need}Keep all {fmt(m.need)}
              {:else}Keep {fmt(m.need)}, {fmt(m.have - m.need)} spare{/if}</span>
            <label class="material-held"><input type="number" min="0" step="1" value={m.have} aria-label="{m.name} held" onchange={(e) => setHeld(m, e.currentTarget)} /><span>/ {fmt(m.need)}</span></label>
            {#if m.sources}<button class="material-where" onclick={() => openDetails(`drop:${m.name}`)}>Sources</button>
            {:else}<a class="material-where" href={wiki(m.name)} target="_blank" rel="noopener">Wiki</a>{/if}
          </div>
        {:else}
          <div class="muted plan-empty">{tab === "short" ? "You hold everything these tasks take." : "Nothing is covered yet."}</div>
        {/each}
      </div>
      {#if rows.length > shown}<button type="button" class="plan-more" onclick={() => (shown += PAGE * 2)}>Show more ({fmt(rows.length - shown)})</button>{/if}
    {/if}
  </section>
{/if}
