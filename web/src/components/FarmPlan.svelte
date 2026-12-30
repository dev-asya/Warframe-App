<!-- What to farm next (src/suggestions.rs): the places that bring the board closest to done, the
     tasks closest to done, and what no planet has. -->
<script lang="ts" module>
  const st = $state({ tab: "places" as "places" | "goals" | "elsewhere" });
</script>

<script lang="ts">
  import { app, openDetails } from "../lib/app.svelte";
  import { fmt, wiki } from "../lib/format";
  import { loader } from "../lib/loader.svelte";
  import type { FarmItem } from "../types/FarmItem";
  import type { FarmSuggestions } from "../types/FarmSuggestions";
  import Art from "./Art.svelte";
  import Seg from "./Seg.svelte";

  const plan = loader<FarmSuggestions>("tasks/suggestions", ["catalog", "tasks", "inventory"]);
  // A mission changes the board without a topic of its own: follow its signature, as the board does.
  let sig: string | undefined;
  $effect(() => {
    const now = app.state?.tasks.sig;
    if (sig && now && now !== sig) plan.refresh();
    sig = now;
  });

  const PAGE = { places: 3, goals: 8, elsewhere: 8 };
  let more = $state(0);
  $effect(() => {
    void st.tab;
    more = 0;
  });
  const total = $derived(plan.data ? plan.data[st.tab].length : 0);
  const shown = $derived(PAGE[st.tab] * (1 + more));
  const tabs = $derived([
    ["places", "Where to go"],
    ["goals", `Closest to done ${fmt(plan.data?.goals.length ?? 0)}`],
    ["elsewhere", `Not on a planet ${fmt(plan.data?.elsewhere.length ?? 0)}`],
  ] as const);
</script>

{#snippet row(x: FarmItem)}
  <div class="list-row">
    <Art src={x.image} cls="sm" />
    <div class="main"><div class="t">{x.name}</div>
      <div class="s wrap">For {x.goals.join(", ")}{x.note ? ` · ${x.note}` : ""}</div></div>
    <span class="farm-count">{fmt(x.count)}</span>
    {#if x.sources || x.upgrade}<button class="material-where" onclick={() => openDetails(x.upgrade ? `task:${x.uid}` : `drop:${x.name}`)}>Sources</button>
    {:else}<a class="material-where" href={wiki(x.name)} target="_blank" rel="noopener">Wiki</a>{/if}
  </div>
{/snippet}

{#if plan.data?.goals.length}
  {@const data = plan.data}
  <section class="card farm-plan" aria-labelledby="farm-plan-title">
    <div class="card-head"><h2 id="farm-plan-title">What to farm next</h2></div>
    <p class="muted material-lead">Places that finish a task come first, then those that have the most of what your tasks still miss. What you hold is counted for the task closest to done.</p>
    {#if !data.inventoryKnown}<p class="callout">No inventory loaded: everything you have not typed in counts as missing.</p>{/if}
    <div class="plan-tabs"><Seg options={tabs} bind:value={st.tab} label="Farming suggestions" /></div>
    {#if st.tab === "places"}
      {#each data.places.slice(0, shown) as p (p.place)}
        <div class="farm-place">
          <h3>{p.place}{#if p.finishes.length}<span class="pill lotus">Has everything left for {p.finishes.join(", ")}</span>{/if}</h3>
          <div class="list">{#each p.items as x (x.uid)}{@render row(x)}{/each}</div>
        </div>
      {:else}<div class="muted plan-empty">Nothing your tasks miss is tied to a planet.</div>{/each}
    {:else if st.tab === "goals"}
      <div class="list">
        {#each data.goals.slice(0, shown) as g (g.task)}
          <button type="button" class="list-row click" onclick={() => (g.task.startsWith("build:") ? (location.hash = "#builds") : openDetails("task:" + g.task))}>
            <span class="main"><span class="t">{g.name}</span>
              <span class="s wrap">{g.missing.map((m) => `${m.craft ? "craft " : ""}${fmt(m.count)} ${m.name}`).join(" · ")}{g.incomplete ? " · and what an unknown recipe takes" : ""}</span></span>
            <span class="farm-count">{fmt(g.missing.length)} to find</span>
          </button>
        {/each}
      </div>
    {:else}
      <div class="list">{#each data.elsewhere.slice(0, shown) as x (x.uid)}{@render row(x)}{:else}<div class="muted plan-empty">Everything your tasks miss is found on a planet.</div>{/each}</div>
    {/if}
    {#if total > shown}<button type="button" class="plan-more" onclick={() => (more += 1)}>Show more ({fmt(total - shown)})</button>{/if}
  </section>
{/if}
