<!-- Helminth: the Warframes it was fed and the abilities they gave, the ones left, and what the next takes. -->
<script lang="ts" module>
  const st = $state({ q: "", show: "left" as "left" | "fed" | "all" });
</script>

<script lang="ts">
  import Art from "../components/Art.svelte";
  import Icon from "../components/Icon.svelte";
  import Page from "../components/Page.svelte";
  import Seg from "../components/Seg.svelte";
  import { act } from "../lib/api";
  import { changed, openDetails } from "../lib/app.svelte";
  import { loader } from "../lib/loader.svelte";
  import type { HelminthRow } from "../types/HelminthRow";
  import type { HelminthView } from "../types/HelminthView";

  const page = loader<HelminthView>("helminth", ["catalog", "inventory", "tasks"]);
  const SHOW = [["left", "Left to feed"], ["fed", "Fed"], ["all", "All"]] as const;
  /** Warframes Helminth takes up to each of its ranks (wiki.warframe.com/w/Helminth). */
  const LIMITS: Record<number, number> = { 3: 4, 10: 7, 20: 10 };

  const RANK: Record<string, number> = { owned: 0, building: 1, missing: 2, fed: 3 };
  const share = (r: HelminthRow) => (r.need ? r.have / r.need : 0);
  /** What can be fed now first, the mastered ones leading; then the closest to being built. */
  const order = (a: HelminthRow, b: HelminthRow) =>
    RANK[a.state] - RANK[b.state] ||
    (a.state === "owned" ? Number(b.mastered) - Number(a.mastered) : a.state === "missing" ? share(b) - share(a) : 0) ||
    a.name.localeCompare(b.name);
  const rows = $derived.by(() => {
    const q = st.q.trim().toLowerCase();
    const hit = (r: HelminthRow) => !q || [r.name, ...r.abilities.map((a) => a.name)].some((n) => n.toLowerCase().includes(q));
    return (page.data?.rows ?? []).filter((r) => (st.show === "all" || (r.state === "fed") === (st.show === "fed")) && hit(r)).sort(order);
  });

  const pct = (n: number) => `${+(n / 10).toFixed(1)}%`;

  function status(r: HelminthRow): { text: string; cls: string } {
    if (r.state === "fed") return { text: "Fed", cls: "good" };
    if (r.state === "building") return { text: "In the foundry", cls: "lotus" };
    if (r.state === "missing") return { text: "Not owned", cls: "missing" };
    return r.mastered ? { text: "Ready to feed", cls: "gold" } : { text: "Owned, not mastered", cls: "lotus" };
  }

  async function setFed(r: HelminthRow, fed: boolean) {
    if (await act("helminth/fed", { uid: r.uid, fed }, fed ? `${r.name} ticked as fed` : `${r.name} is no longer ticked`)) await changed();
  }
  async function farm(r: HelminthRow) {
    if (await act("manual/task", { uid: r.uid, onBoard: true }, "Added to the farming board")) await changed();
  }
</script>

<Page title="Helminth" {page}>
  {#snippet children(d)}
    {@const ready = d.rows.filter((r) => r.state === "owned" && r.mastered).length}
    <div class="page">
      <div class="page-head"><div><h1>Helminth</h1>
        <p>{d.fed} of {d.rows.length} Warframes fed{ready ? `, ${ready} ready to feed now` : ""}. Feeding a Warframe uses it up and unlocks its ability for all your others.</p></div></div>
      {#if d.rows.length && !d.read}
        <p class="callout info">{d.inventoryKnown ? "The last inventory read has nothing about Helminth yet." : "No inventory loaded."} Tick what you have already fed; the next memory scan or imported inventory fills in the rest.</p>
      {/if}
      {#if LIMITS[d.fed]}<p class="callout info">Helminth takes {d.fed} Warframes until it reaches rank {LIMITS[d.fed]}. If it refuses the next one, feed it resources to rank it up.</p>{/if}
      <div class="toolbar">
        <input type="search" placeholder="Warframe or ability" aria-label="Search Warframes and abilities" bind:value={st.q} />
        <Seg options={SHOW} bind:value={st.show} label="Which Warframes" />
        <span class="count">{rows.length} Warframes</span>
      </div>
      {#if rows.length}
        <section class="card" aria-label="Warframes">
          <div class="list">
            {#each rows as r (r.uid)}
              {@const s = status(r)}
              <div class="list-row helminth-row">
                <Art src={r.image} />
                <div class="main frame">
                  <div class="t"><button class="ghost link-name" onclick={() => openDetails(r.uid)}>{r.name}</button></div>
                  <div><span class="pill {s.cls}">{s.text}</span></div>
                </div>
                <div class="main">
                  {#each r.abilities as a (a.uid)}<div class="ability"><Art src={a.image} cls="sm" /><span>{a.name}</span></div>
                  {:else}<div class="s wrap">Its ability is not in the game data yet</div>{/each}
                </div>
                <div class="main wide">
                  {#if r.state === "missing"}<div class="s wrap">{r.note}{r.mastered ? "" : ". Not mastered yet"}</div>
                  {:else if r.state === "owned" && !r.mastered}<div class="s wrap">Level it to 30 first, or its mastery is lost until you build another</div>{/if}
                  {#if r.state !== "fed" && r.cost.length}
                    <div class="s wrap">Takes {#each r.cost as c, i (c.uid)}{i ? ", " : ""}<span class:short={c.have != null && c.have < c.need}>{pct(c.need)} {c.name}{c.have != null ? ` (you have ${pct(c.have)})` : ""}</span>{/each}</div>
                  {/if}
                </div>
                <div class="side">
                  {#if r.state === "fed"}{#if r.byHand}<button onclick={() => setFed(r, false)}>Undo</button>{/if}
                  {:else}
                    {#if r.state === "missing"}
                      {#if r.onBoard}<a class="btn" href="#farming">See on Farming</a>{:else}<button onclick={() => farm(r)}><Icon name="plus" /> Farm it</button>{/if}
                    {/if}
                    <button class="ghost" onclick={() => setFed(r, true)}><Icon name="check" /> Already fed</button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        </section>
      {:else}
        <div class="empty"><b>{d.rows.length ? "Nothing here" : "No Helminth data"}</b>{!d.rows.length ? "The game's Warframe list could not be downloaded; it is tried again later." : st.q ? "No Warframe or ability matches that." : st.show === "fed" ? "No Warframe fed yet." : "Every Warframe has been fed."}</div>
      {/if}
      {#if d.rows.length}<p class="footnote">Primes and Excalibur Umbra cannot be fed. Feeding takes about 23 hours, one Warframe at a time.</p>{/if}
    </div>
  {/snippet}
</Page>
