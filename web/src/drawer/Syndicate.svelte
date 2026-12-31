<!-- A syndicate: its rank, what its standing buys, and what that is worth. -->
<script lang="ts">
  import Art from "../components/Art.svelte";
  import Img from "../components/Img.svelte";
  import Plat from "../components/Plat.svelte";
  import { api } from "../lib/api";
  import { fmt } from "../lib/format";
  import { rankStatus } from "../lib/standing";
  import { loader } from "../lib/loader.svelte";
  import type { OfferRow } from "../types/OfferRow";
  import type { SyndicateDetail } from "../types/SyndicateDetail";
  import Loading from "./Loading.svelte";
  import TaskButton from "./TaskButton.svelte";
  import Top from "./Top.svelte";

  let { tag }: { tag: string } = $props();
  const x = loader<SyndicateDetail>((signal) => api("syndicate?tag=" + encodeURIComponent(tag), undefined, signal), ["inventory", "prices", "tasks"]);
  // Prices arrive one by one from the market queue: look again while some are missing, for two
  // minutes at most.
  let tries = 0;
  $effect(() => {
    if (!x.data?.pricing || tries >= 30) return;
    const t = setTimeout(() => { tries++; x.refresh(); }, 4000);
    return () => clearTimeout(t);
  });
</script>

{#snippet row(o: OfferRow, title: number)}
  <div class="list-row" class:dim={!o.available}><Art src={o.image} cls="sm" />
    <div class="main"><div class="t">{o.name}</div><div class="s">{fmt(o.standing)} standing{o.level > title ? `, needs rank ${o.level}` : ""}</div></div>
    <div style="text-align:right">{#if o.slug}<Plat n={o.price} />{:else}<span class="faint">not tradable</span>{/if}
      {#if o.perK != null}<div class="faint num" style="font-size:12.5px">{o.perK}p / 1k</div>{/if}</div></div>
{/snippet}

{#if !x.data}
  <Loading error={x.error ?? (x.downloading ? "Downloading game data…" : null)} />
{:else}
  {@const s = x.data}
  {@const priced = s.offers.filter((o) => o.available && o.perK != null)}
  {@const tradable = s.offers.filter((o) => o.slug)}
  {@const up = s.known ? rankStatus(s) : null}
  {@const other = s.offers.filter((o) => !o.slug)}
  <Top />
  <div class="dhead"><Img src={s.rankIcon || s.icon} px={96} cls="gi" /><div class="grow">
    <h2>{s.name}</h2>
    <div class="row wrap"><span class="pill" style={s.colour ? `color:color-mix(in srgb, ${s.colour} 65%, #fff 35%);border-color:color-mix(in srgb, ${s.colour} 45%, transparent)` : null}>{s.rankName}</span>
      {#if up}<span class="pill {up.cls}" title={up.title}>{up.text}</span>{/if}{#if s.full}<span class="pill warn">Full: spend some</span>{/if}</div></div></div>
  {#if s.about}
    <p class="syn-bio">{s.about.bio}</p>
  {/if}
  <div class="kv">
    <div><span>Standing</span><b>{fmt(s.standing)}</b></div>
    <div><span>This rank</span><b>{s.steps ? `${s.progress} / ${s.size}` : s.size ? `${fmt(s.progress)} / ${fmt(s.size)}` : "–"}</b></div>
    <div><span>Best value</span><b>{priced.length ? `${priced[0].perK}p / 1k` : "–"}</b></div>
  </div>
  {#if s.onBoard != null}
    <div class="row wrap" style="margin-top:12px"><TaskButton uid={"syndicate:" + s.tag} onBoard={s.onBoard} ondone={() => x.refresh()} /></div>
  {/if}
  {#if s.next && !s.steps && (s.next.items.length || s.next.credits)}
    <div class="dsec"><h2>{s.known ? "For the next rank" : "For the first rank"}, {s.next.name}</h2><div class="list">
      {#each s.next.items as i}<div class="list-row"><Art src={i.image} cls="sm" /><div class="main"><div class="t">{i.name}</div></div><span class={!i.known ? "muted" : i.have >= i.count ? "lotus" : "warn-text"} title={i.known ? null : "Your inventory has not been read"}>{i.known ? fmt(i.have) : "?"} / {fmt(i.count)}</span></div>{/each}
      {#if s.next.credits}<div class="list-row"><img alt="" width="34" height="34" src="icons/credits.png" /><div class="main"><div class="t">Credits</div></div><span class={s.next.creditsHeld == null ? "" : s.next.creditsHeld >= s.next.credits ? "lotus" : "warn-text"}>{s.next.creditsHeld == null ? "" : `${fmt(s.next.creditsHeld)} / `}{fmt(s.next.credits)}</span></div>{/if}
    </div></div>
  {/if}
  {#if s.about?.place}
    <div class="dsec"><h2>How to find them</h2>
      <dl class="syn-find"><dt>Where</dt><dd>{s.about.place}</dd><dt>Unlock</dt><dd>{s.about.unlock}</dd><dt>Earn standing</dt><dd>{s.about.earn}</dd></dl></div>
  {/if}
  {#if s.allies.length}
    <div class="dsec"><h2>Standing earned here also changes</h2><div class="chips">
      {#each s.allies as a}<span class="chip res" class:owned={a.share > 0}>{a.share > 0 ? "+" : "−"}{Math.abs(Math.round(a.share * 100))}% {a.name}</span>{/each}
    </div></div>
  {/if}
  <div class="dsec"><h2>What standing buys <span class="count">{tradable.length} tradable</span>{#if s.pricing}<span class="muted" style="font-weight:400">, pricing {s.pricing}…</span>{/if}</h2>
    <p class="muted" style="margin:-4px 0 8px;font-size:13px">What you can buy at your rank first, by platinum per 1,000 standing (the lowest sell order on warframe.market).</p>
    <div class="list">{#each tradable as o}{@render row(o, s.title)}{:else}<div class="muted">Nothing this syndicate offers sells on warframe.market.</div>{/each}</div>
    {#if other.length}<details class="more"><summary>{other.length} more that cannot be traded</summary><div class="list">{#each other as o}{@render row(o, s.title)}{/each}</div></details>{/if}
  </div>
  {#if s.ranks.some((r) => r.level > 0)}
    <div class="dsec"><h2>Ranks</h2><div class="list">
      {#each s.ranks.filter((r) => r.level > 0) as r}<div class="list-row" class:here={r.level === s.title}><Img src={r.icon} px={28} cls="gi" /><div class="main"><div class="t">{r.name}</div></div><span class="faint num">rank {r.level}</span></div>{/each}
    </div></div>
  {/if}
{/if}
