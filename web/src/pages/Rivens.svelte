<!-- Rivens: the ones you own with every stat graded, a check for any other, and what each weapon's sell for. -->
<script lang="ts" module>
  const st = $state({ tab: "owned" as "owned" | "check" | "prices", q: "", sort: "grade" as "grade" | "price" | "weapon", find: "", order: "rerolled" as "rerolled" | "unrolled" | "disposition" | "name", limit: 100 });
</script>

<script lang="ts">
  import Art from "../components/Art.svelte";
  import Page from "../components/Page.svelte";
  import Plat from "../components/Plat.svelte";
  import RivenCheck, { checkOwned, checkWeapon } from "../components/RivenCheck.svelte";
  import RivenRead from "../components/RivenRead.svelte";
  import RivenStats from "../components/RivenStats.svelte";
  import ScanToggle from "../components/ScanToggle.svelte";
  import Seg from "../components/Seg.svelte";
  import { fmt } from "../lib/format";
  import { loader } from "../lib/loader.svelte";
  import { gradeClass, median } from "../lib/riven";
  import type { OwnedRiven } from "../types/OwnedRiven";
  import type { OwnedRivens } from "../types/OwnedRivens";
  import type { RivenRow } from "../types/RivenRow";
  import type { Rivens } from "../types/Rivens";
  import type { Summary } from "../types/Summary";

  let { S }: { S: Summary } = $props();
  const page = loader<OwnedRivens>("rivens/owned", ["inventory", "catalog"]);
  // The first fetch of the day can take a while: the rest of the page does not wait for it.
  const prices = loader<Rivens>("rivens", ["catalog"]);
  const TABS = [["owned", "Your rivens"], ["check", "Check a riven"], ["prices", "Weapon prices"]] as const;
  const SORTS = [["grade", "Best rolls"], ["price", "Price"], ["weapon", "Weapon"]] as const;
  const ORDERS = [["rerolled", "Rerolled price"], ["unrolled", "Unrolled price"], ["disposition", "Disposition"], ["name", "Name"]] as const;

  const weapons = $derived(prices.data?.rows ?? []);
  const byName = $derived(new Map(weapons.map((w) => [w.name, w])));
  const sold = (r: OwnedRiven) => median(byName.get(r.weapon)?.[r.rerolls ? "rerolled" : "unrolled"]);
  const rivens = $derived.by(() => {
    const q = st.q.trim().toLowerCase();
    const out = (page.data?.rows ?? []).filter((r) => !q || [r.weapon, r.name, ...r.stats.map((g) => g.stat)].some((t) => t.toLowerCase().includes(q)));
    if (st.sort === "price") out.sort((a, b) => (sold(b) ?? -1) - (sold(a) ?? -1));
    if (st.sort === "weapon") out.sort((a, b) => a.weapon.localeCompare(b.weapon));
    return out;
  });
  const KEY: Record<Exclude<typeof st.order, "name">, (w: RivenRow) => number> = {
    rerolled: (w) => median(w.rerolled) ?? -1, unrolled: (w) => median(w.unrolled) ?? -1, disposition: (w) => w.disposition,
  };
  const listed = $derived.by(() => {
    const q = st.find.trim().toLowerCase();
    const order = st.order;
    const out = weapons.filter((w) => !q || w.name.toLowerCase().includes(q) || w.category.toLowerCase().includes(q));
    return out.sort((a, b) => (order === "name" ? 0 : KEY[order](b) - KEY[order](a)) || a.name.localeCompare(b.name));
  });
  function check(w: string | OwnedRiven) {
    if (typeof w === "string") checkWeapon(w);
    else checkOwned(w);
    st.tab = "check";
    document.getElementById("view")?.scrollTo({ top: 0 });
  }
</script>

<Page title="Rivens" {page}>
  {#snippet children(d)}
    <div class="page">
      <div class="page-head"><div><h1>Rivens</h1><p>How well each stat rolled, and what the weapon's rivens sell for.</p></div><span class="grow"></span>
        <Seg options={TABS} bind:value={st.tab} label="View" /></div>
      {#if prices.error || prices.data?.error}<div class="callout" style="margin-bottom:16px">{prices.error ?? prices.data?.error}</div>{/if}

      {#if st.tab === "owned"}
        {#if !d.known}
          {#if S.sources.inventory.source}
            <div class="empty"><b>Your rivens are not read yet</b>The inventory was last read before the app kept rivens, or without its mods. They show up after the next read.</div>
          {:else}
            <div class="empty"><b>No inventory loaded yet</b>Your rivens come from the inventory. An exported inventory file can be imported in Settings, and Check a riven works without one.</div>
          {/if}
          <div style="margin-top:16px"><ScanToggle /></div>
        {:else}
          <div class="toolbar">
            <input type="search" placeholder="Search weapon or stat" aria-label="Search your rivens" bind:value={st.q} />
            <Seg options={SORTS} bind:value={st.sort} label="Sort" />
            <span class="count">{fmt(rivens.length)} shown{d.veiled ? `, ${fmt(d.veiled)} still veiled` : ""}{d.unreadable ? `, ${fmt(d.unreadable)} not recognised` : ""}</span>
          </div>
          {#if rivens.length}
            <div class="riv-cards">
              {#each rivens as r}
                <article class="riv-card">
                  <div class="riv-head"><Art src={r.image} /><div class="grow"><div class="riv-weapon ellipsis" title={r.weapon}>{r.weapon}</div><div class="muted ellipsis">{r.name}</div></div>
                    {#if r.overall}<span class="riv-overall {gradeClass(r.overall)}" title="The average roll">{r.overall}</span>{/if}</div>
                  <RivenStats stats={r.stats} />
                  <div class="muted" style="font-size:var(--t-13);margin-top:10px">Rank {r.rank} of 8, {r.rerolls ? `rerolled ${fmt(r.rerolls)} time${r.rerolls === 1 ? "" : "s"}` : "never rerolled"}, MR {r.mastery}{r.polarity ? `, ${r.polarity}` : ""}</div>
                  <div class="riv-foot"><span class="muted" title="The median price of {r.rerolls ? 'rerolled' : 'unrolled'} rivens for this weapon, whatever their stats">Weapon's median <Plat n={sold(r)} /></span>
                    <button onclick={() => check(r)}>Check price</button></div>
                </article>
              {/each}
            </div>
            <p class="footnote">Values are shown as they are at rank 8, for the weapon the riven is named after. Grades say how high the numbers rolled, not whether the stats suit the weapon.</p>
          {:else if d.rows.length}<div class="empty"><b>Nothing matches</b>Try another weapon or stat.</div>
          {:else}<div class="empty"><b>No unveiled rivens</b>{d.veiled ? "Finish a veiled riven's challenge and it shows up here." : "They show up here once your inventory has one."}</div>{/if}
        {/if}
      {:else if st.tab === "check"}
        <div class="grid cols-even" style="align-items:start">
          {#if weapons.length}<RivenCheck {weapons} />{:else}<div class="empty"><b>Loading weapons…</b></div>{/if}
          <RivenRead />
        </div>
      {:else}
        <div class="toolbar">
          <input type="search" placeholder="Search weapons" aria-label="Search weapons" bind:value={st.find} oninput={() => (st.limit = 100)} />
          <Seg options={ORDERS} bind:value={st.order} label="Sort" />
          <span class="count">{fmt(listed.length)} weapons</span>
        </div>
        <div class="table-wrap"><table class="table">
          <thead><tr><th>Weapon</th><th>Type</th><th class="r">Disposition</th><th class="r">Unrolled</th><th class="r">Rerolled</th></tr></thead>
          <tbody>
            {#each listed.slice(0, st.limit) as w (w.name)}
              <tr class="click" onclick={() => check(w.name)}>
                <td><div class="row"><Art src={w.image} cls="sm" /><button class="ghost" style="padding:0;height:auto;color:inherit;background:none;font-weight:600" title="Check a riven for {w.name}">{w.name}</button></div></td>
                <td class="muted">{w.category}</td>
                <td class="r num">{w.disposition.toFixed(2)} <span class="muted">{w.dotStr}</span></td>
                <td class="r"><Plat n={median(w.unrolled)} /></td><td class="r"><Plat n={median(w.rerolled)} /></td></tr>
            {:else}<tr><td colspan="5" class="muted">{weapons.length ? "No weapon matches." : "Loading prices…"}</td></tr>{/each}
          </tbody></table></div>
        {#if listed.length > st.limit}<div style="margin-top:12px"><button onclick={() => (st.limit += 100)}>Show {fmt(Math.min(100, listed.length - st.limit))} more</button></div>{/if}
        <p class="footnote">Median platinum of recent trades, whatever the stats, so a few costly trades can set the price of a rarely sold one. A Prime or other variant shows the price of the weapon its rivens are named after.</p>
      {/if}
    </div>
  {/snippet}
</Page>
