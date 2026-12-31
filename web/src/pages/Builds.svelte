<!-- Builds: mod builds to work towards, which of their mods and arcanes are held, and where the rest come from. -->
<script lang="ts">
  import BuildExtras from "../components/BuildExtras.svelte";
  import BuildImport from "../components/BuildImport.svelte";
  import BuildRows from "../components/BuildRows.svelte";
  import Icon from "../components/Icon.svelte";
  import Page from "../components/Page.svelte";
  import Ring from "../components/Ring.svelte";
  import { act } from "../lib/api";
  import { changed, openDetails } from "../lib/app.svelte";
  import { artUrl } from "../lib/format";
  import { loader } from "../lib/loader.svelte";
  import type { Builds } from "../types/Builds";
  import type { BuildView } from "../types/BuildView";

  const page = loader<Builds>("builds", ["catalog", "tasks", "inventory"]);
  let removing = $state("");
  // The build whose link is being typed, and what is typed so far.
  let linking = $state({ id: "", url: "" });
  async function link(e: SubmitEvent, b: BuildView) {
    e.preventDefault();
    const url = linking.url.trim();
    if (await act("builds/link", { id: b.id, url }, url ? "Link saved" : "Link removed")) {
      linking = { id: "", url: "" };
      await changed();
    }
  }

  async function farm(b: BuildView) {
    if (await act("builds/farm", { id: b.id }, "Added to the farming board")) await changed();
  }
  // Asked for twice: a build typed in by hand is not brought back by a click.
  async function remove(b: BuildView) {
    if (removing !== b.id) {
      removing = b.id;
      return;
    }
    removing = "";
    if (await act("builds/remove", { id: b.id }, `Removed ${b.name}. Its farming tasks stay.`)) await changed();
  }
</script>

<Page title="Builds" {page}>
  {#snippet children(d)}
    <div class="page">
      <div class="page-head"><div><h1>Builds</h1><p>Bring in a build from Overframe to see which mods, arcanes, archon shards and Helminth ability it takes, and where to get what you lack.</p></div></div>
      {#if !d.inventoryKnown}<p class="callout">No inventory loaded: every mod and arcane counts as missing unless you set its count by hand.</p>
      {:else if !d.ranksKnown}<p class="callout info">Ranked mods and arcanes are counted from the next inventory read; until then only unranked copies count.</p>{/if}
      <div class="build-page">
        <BuildImport />
        {#each d.builds as b (b.id)}
          {@const held = b.rows.length - b.missing}
          <section class="card build" aria-label={b.name}>
            <div class="build-head">
              <Ring share={b.rows.length ? held / b.rows.length : 0} px={76}><span class="task-pic">{#if b.item?.image}<img alt="" loading="lazy" decoding="async" src={artUrl(b.item.image, 60)} />{/if}</span></Ring>
              <div class="grow"><h2>{b.name}</h2>
                <div class="muted">{held} of {b.rows.length} mods and arcanes owned</div>
                {#if b.item}{@const item = b.item}<div class="row wrap"><button class="ghost build-name" onclick={() => openDetails(item.uid)}>{item.name}</button>{#if item.owned === false}<span class="pill bad">Not owned</span>{/if}</div>{/if}</div>
              <div class="row wrap">
                {#if b.toAdd}<button class="primary" onclick={() => farm(b)}><Icon name="plus" /> Farm {b.toAdd} missing</button>
                {:else if b.missing}<a class="btn" href="#farming">See on Farming</a>{/if}
                {#if b.url}<a class="btn" href={b.url} target="_blank" rel="noopener"><Icon name="link" /> Overframe</a>{/if}
                {#if linking.id !== b.id}<button onclick={() => (linking = { id: b.id, url: b.url ?? "" })}>{b.url ? "Edit link" : "Add Overframe link"}</button>{/if}
                <button onclick={() => remove(b)} onblur={() => (removing = "")}>{removing === b.id ? "Click again to remove" : "Remove"}</button>
              </div>
            </div>
            {#if linking.id === b.id}
              <form class="build-link" onsubmit={(e) => link(e, b)}>
                <!-- svelte-ignore a11y_autofocus -->
                <input type="text" inputmode="url" autofocus autocomplete="off" aria-label="Overframe link of {b.name}" placeholder="https://overframe.gg/build/..." bind:value={linking.url} />
                <button class="primary" disabled={!linking.url.trim() && !b.url}>Save link</button>
                <button type="button" onclick={() => (linking = { id: "", url: "" })}>Cancel</button>
              </form>
            {/if}
            <BuildRows rows={b.rows} />
            <BuildExtras build={b} />
          </section>
        {:else}
          <div class="empty"><b>No builds yet</b>Import one above. What it is missing can go straight on your farming board.</div>
        {/each}
      </div>
      {#if d.builds.length}<p class="footnote">Chances are per reward roll or per enemy killed, from WFCD's copy of the official drop tables. Shop stock changes and some sources, such as quests, may be missing.</p>{/if}
    </div>
  {/snippet}
</Page>
