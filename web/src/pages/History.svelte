<!-- History: what the account held over time, the platinum it traded, the relics it opened, and every trade. -->
<script lang="ts" module>
  type Measure = "platinum" | "credits" | "endo" | "ducats" | "aya" | "vitus" | "masteryRank" | "completion";
  const st = $state({ range: "all" as "30" | "90" | "365" | "all", measure: "platinum" as Measure, kind: "all" as "all" | "sold" | "bought" | "swapped", q: "", shown: 25 });
</script>

<script lang="ts">
  import Art from "../components/Art.svelte";
  import BarChart from "../components/BarChart.svelte";
  import Card from "../components/Card.svelte";
  import HistoryImport from "../components/HistoryImport.svelte";
  import LineChart from "../components/LineChart.svelte";
  import Modal from "../components/Modal.svelte";
  import Page from "../components/Page.svelte";
  import Seg from "../components/Seg.svelte";
  import { act } from "../lib/api";
  import { bucketOf, buckets, DAY, dayText } from "../lib/chart";
  import { fmt } from "../lib/format";
  import { loader } from "../lib/loader.svelte";
  import type { PastTrade } from "../types/PastTrade";
  import type { TimelineView } from "../types/TimelineView";
  import type { TradedItem } from "../types/TradedItem";

  const page = loader<TimelineView>("timeline", ["history", "inventory", "catalog"]);
  const RANGES = [["30", "30 days"], ["90", "90 days"], ["365", "Year"], ["all", "All"]] as const;
  const KINDS = [["all", "All"], ["sold", "Sold"], ["bought", "Bought"], ["swapped", "Swapped"]] as const;
  const MEASURES: { id: Measure; name: string; unit?: string }[] = [
    { id: "platinum", name: "Platinum", unit: "p" }, { id: "credits", name: "Credits" }, { id: "endo", name: "Endo" }, { id: "ducats", name: "Ducats" },
    { id: "aya", name: "Aya" }, { id: "vitus", name: "Vitus Essence" }, { id: "masteryRank", name: "Mastery rank" }, { id: "completion", name: "AlecaFrame completion", unit: "%" },
  ];

  const days = $derived(page.data?.days ?? []);
  const trades = $derived(page.data?.trades ?? []);
  const today = Math.floor(Date.now() / 1000 / DAY) * DAY;
  const until = $derived(Math.max(today, days.at(-1)?.t ?? 0));
  const from = $derived.by(() => {
    if (st.range !== "all") return until - (Number(st.range) - 1) * DAY;
    return Math.floor(Math.min(days[0]?.t ?? today, trades.at(-1)?.t ?? today) / DAY) * DAY;
  });

  /** Each measure's readings, its value now and how it changed over the range. */
  const measures = $derived(MEASURES.map((m) => {
    const all = days.flatMap((d) => (d[m.id] == null ? [] : [{ t: d.t, v: d[m.id]! }]));
    const inRange = all.filter((p) => p.t >= from);
    const start = all.filter((p) => p.t < from).at(-1) ?? inRange[0];
    const last = all.at(-1);
    return { ...m, points: inRange, last, change: last && start && start !== last ? last.v - start.v : null };
  }).filter((m) => m.last));
  const measure = $derived(measures.find((m) => m.id === st.measure) ?? measures[0]);
  const signed = (n: number) => (n > 0 ? "+" : n < 0 ? "−" : "±") + fmt(Math.abs(n));

  const inRange = $derived(trades.filter((t) => t.t >= from));
  const slots = $derived(buckets(from, until));
  const perSlot = (list: { t: number; n: number }[]) => {
    const out = slots.map(() => 0);
    for (const e of list) { const i = bucketOf(slots, e.t); if (i >= 0) out[i] += e.n; }
    return out;
  };
  const plat = (kind: string) => inRange.filter((t) => t.kind === kind).map((t) => ({ t: t.t, n: t.platinum }));
  const sum = (list: { n: number }[]) => list.reduce((a, e) => a + e.n, 0);
  const sold = $derived(plat("sold")), bought = $derived(plat("bought"));
  const relics = $derived(days.filter((d) => d.t >= from && d.relics).map((d) => ({ t: d.t, n: d.relics })));

  const rows = $derived.by(() => {
    const q = st.q.trim().toLowerCase();
    const hit = (t: PastTrade) => !q || [t.partner, ...t.given.map((i) => i.name), ...t.received.map((i) => i.name)].some((n) => n.toLowerCase().includes(q));
    return inRange.filter((t) => (st.kind === "all" || t.kind === st.kind) && hit(t));
  });
  const itemText = (i: TradedItem) => (i.count > 1 ? `${i.count}x ` : "") + i.name + (i.rank ? ` (rank ${i.rank})` : "");
  const names = (list: TradedItem[]) => list.map(itemText).join(", ") || "Nothing";
  const when = (t: number) => new Date(t * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
  const TEXT = { sold: "Sold", bought: "Bought", swapped: "Swapped" };

  let removing = $state(false);
  async function remove() {
    if (await act("timeline/remove-import", {}, "AlecaFrame import removed")) {
      removing = false;
      await page.refresh();
    }
  }
</script>

<Page title="History" {page}>
  {#snippet children(d)}
    <div class="page history">
      <div class="page-head"><div><h1>History</h1>
        <p>How your account changes over time. A day is added whenever your inventory or profile is read, and a trade once it goes through.</p></div><span class="grow"></span>
        {#if !d.imported}<HistoryImport ondone={page.refresh} />{/if}</div>
      {#if !d.days.length && !d.trades.length}
        <div class="empty"><b>No history yet</b>It starts with the next inventory or profile read. If you used AlecaFrame, import the statistics file it exports (alecaframeStatsExport.json) to fill in the past.</div>
      {:else}
        <div class="toolbar"><Seg options={RANGES} bind:value={st.range} label="Time shown" /><span class="count">{dayText(from)} to {dayText(until)}</span></div>
        {#if measure}
          <div class="tiles">
            {#each measures as m (m.id)}
              <button class="tile click" class:on={m.id === measure.id} aria-pressed={m.id === measure.id} onclick={() => (st.measure = m.id)}>
                <span>{m.name}</span><b>{fmt(m.last!.v)}{m.unit ?? ""}</b><span>{m.change == null ? "One reading so far" : m.change ? signed(m.change) : "No change"}</span>
              </button>
            {/each}
          </div>
          <Card title={measure.name}>
            {#snippet head()}<span class="muted">Last read {dayText(measure.last!.t)}</span>{/snippet}
            {#if measure.points.length}<LineChart points={measure.points} {from} {until} name={measure.name} unit={measure.unit} />
            {:else}<p class="muted">Not read in this time. Choose a longer one.</p>{/if}
          </Card>
        {/if}
        <div class="history-pair">
          <Card title="Platinum traded">
            {#snippet head()}{#if inRange.length}<span class="legend"><span><i class="key a"></i>Earned</span><span><i class="key b"></i>Spent</span></span>{/if}{/snippet}
            {#if sold.length || bought.length}
              <p class="history-sum"><b>{fmt(sum(sold))}p</b> earned from {fmt(sold.length)} sales, <b>{fmt(sum(bought))}p</b> spent on {fmt(bought.length)} purchases</p>
              <BarChart buckets={slots} label="Platinum earned and spent in trades" unit="p" series={[{ name: "earned", cls: "a", values: perSlot(sold) }, { name: "spent", cls: "b", values: perSlot(bought) }]} />
            {:else}<p class="muted">{d.trades.length ? "No platinum traded in this time." : "No trades yet. The ones you make are added from the game's log, and an AlecaFrame import brings earlier ones."}</p>{/if}
          </Card>
          <Card title="Relics opened">
            {#if relics.length}
              <p class="history-sum"><b>{fmt(sum(relics))}</b> relics on {fmt(relics.length)} days</p>
              <BarChart buckets={slots} label="Relics opened" series={[{ name: "opened", cls: "a", values: perSlot(relics) }]} />
            {:else}<p class="muted">None recorded in this time. Each reward screen the app reads counts as one.</p>{/if}
          </Card>
        </div>
        {#if d.trades.length}
          <Card title="Trades">
            {#snippet head()}<span class="muted">{fmt(rows.length)} trades</span>{/snippet}
            <div class="row wrap history-filter"><input type="search" placeholder="Item or player" aria-label="Search trades" bind:value={st.q} /><Seg options={KINDS} bind:value={st.kind} label="Which trades" /></div>
            <div class="list">
              {#each rows.slice(0, st.shown) as t (`${t.t} ${t.partner}`)}
                <div class="list-row">
                  <Art src={(t.kind === "bought" ? t.received : t.given)[0]?.image} cls="sm" />
                  <div class="main"><div class="t wrap">{t.kind === "swapped" ? `${names(t.given)} for ${names(t.received)}` : names(t.kind === "sold" ? t.given : t.received)}</div>
                    <div class="s">{TEXT[t.kind]} {t.kind === "sold" ? "to" : t.kind === "bought" ? "from" : "with"} {t.partner || "an unknown player"}</div></div>
                  <div class="side"><b>{t.kind === "swapped" ? "No platinum" : `${t.kind === "sold" ? "+" : "−"}${fmt(t.platinum)}p`}</b><span class="muted">{when(t.t)}</span></div>
                </div>
              {:else}<p class="muted">No trade matches that in this time.</p>{/each}
            </div>
            {#if rows.length > st.shown}<button class="history-more" onclick={() => (st.shown += 100)}>Show more</button>{/if}
          </Card>
        {/if}
      {/if}
      {#if d.imported}
        <Card title="AlecaFrame import">
          <p class="muted">{fmt(d.imported.days)} days and {fmt(d.imported.trades)} trades{d.imported.through ? `, up to ${when(d.imported.through)}` : ""}. Trades you make now are added from the game's log. Importing a newer export adds what was missed, and nothing counts twice.</p>
          <div class="row wrap"><HistoryImport again ondone={page.refresh} /><button class="ghost" onclick={() => (removing = true)}>Remove import</button></div>
        </Card>
      {/if}
    </div>
  {/snippet}
</Page>

{#if removing}
  <Modal label="Remove the AlecaFrame import" onclose={() => (removing = false)}>
    <div class="modal-head"><div><h2>Remove the AlecaFrame import?</h2><p class="muted">Its days and trades go. The days and trades this app recorded itself stay. You can import the file again.</p></div></div>
    <div class="modal-foot"><button onclick={() => (removing = false)}>Cancel</button><button class="primary" onclick={remove}>Remove</button></div>
  </Modal>
{/if}
