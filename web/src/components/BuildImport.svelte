<!-- Bringing a build in: its copied page or a list of names goes in, and what was read is shown before it is kept. -->
<script lang="ts" module>
  import type { BuildDraft } from "../types/BuildDraft";
  // Kept while the app is open, so a look at another page loses nothing.
  const form = $state({ url: "", text: "", name: "", link: "", farm: true, draft: null as BuildDraft | null });
</script>

<script lang="ts">
  import { act, api } from "../lib/api";
  import { changed } from "../lib/app.svelte";
  import { pageLines } from "../lib/build";
  import type { TaskHit } from "../types/TaskHit";
  import type { PastedBuild } from "../types/PastedBuild";
  import type { SaveBuild } from "../types/SaveBuild";
  import Art from "./Art.svelte";
  import BuildExtras from "./BuildExtras.svelte";
  import BuildRows from "./BuildRows.svelte";
  import Card from "./Card.svelte";

  let { onsaved }: { onsaved?: () => void } = $props();
  let error = $state("");
  let busy = $state(false);
  const address = $derived(/^(https?:\/\/)?(www\.)?overframe\.gg\/build\/\d+/i.test(form.url.trim())
    ? "https://" + form.url.trim().replace(/^https?:\/\//i, "").replace(/^www\./i, "") : "");

  async function read() {
    error = "";
    busy = true;
    try {
      const body: PastedBuild = { text: form.text, url: form.url.trim() || undefined };
      form.draft = await api<BuildDraft>("builds/read", body);
      form.name = form.draft.build.name;
      form.link = form.draft.build.url ?? "";
    } catch (e) {
      form.draft = null;
      error = (e as Error).message;
    }
    busy = false;
  }
  // A copied page brings its layout along: the names on its pictures are only there.
  function paste(e: ClipboardEvent) {
    const html = e.clipboardData?.getData("text/html");
    const plain = e.clipboardData?.getData("text/plain") ?? "";
    e.preventDefault();
    form.text = [html ? pageLines(html) : "", plain].filter(Boolean).join("\n");
    void read();
  }
  // Looking up a mod or an arcane by name: what the page did not say, or a build put together here.
  let query = $state("");
  let hits = $state<TaskHit[]>([]);
  $effect(() => {
    const q = query.trim();
    hits = [];
    if (q.length < 2) return;
    const ctl = new AbortController();
    const timer = setTimeout(() => {
      api<TaskHit[]>("find-task?q=" + encodeURIComponent(q), undefined, ctl.signal)
        .then((r) => { if (!ctl.signal.aborted && Array.isArray(r)) hits = r.filter((h) => h.kind === "mod" || h.kind === "arcane").slice(0, 6); })
        .catch((e) => { if (!ctl.signal.aborted) error = (e as Error).message; });
    }, 150);
    return () => { ctl.abort(); clearTimeout(timer); };
  });
  async function add(hit: TaskHit) {
    query = "";
    error = "";
    const d = form.draft;
    const kept = (d?.build.rows ?? []).flatMap((r) => {
      const rank = d?.upgrades.find((u) => u.uid === r.uid)?.rank;
      return rank == null ? [r.name] : [r.name, `Rank ${rank}`];
    });
    try {
      const more = await api<BuildDraft>("builds/read", { text: [...kept, hit.name].join("\n") });
      if (d) form.draft = { upgrades: more.upgrades, build: { ...d.build, rows: more.build.rows, missing: more.build.missing, toAdd: more.build.toAdd } };
      else { form.draft = more; form.name = more.build.name; form.link = form.url.trim(); }
    } catch (e) {
      error = (e as Error).message;
    }
  }
  function leaveOut(uid: string) {
    const d = form.draft;
    if (!d) return;
    const rows = d.build.rows.filter((r) => r.uid !== uid);
    form.draft = {
      upgrades: d.upgrades.filter((u) => u.uid !== uid),
      build: { ...d.build, rows, missing: rows.filter((r) => r.state === "missing").length, toAdd: rows.filter((r) => r.state === "missing" && !r.onBoard).length },
    };
  }
  function clear() {
    Object.assign(form, { url: "", text: "", name: "", link: "", farm: true, draft: null });
    error = "";
  }
  async function save() {
    const d = form.draft;
    if (!d) return;
    busy = true;
    const body: SaveBuild = { name: form.name, url: form.link.trim() || null, item: d.build.item?.uid ?? null, upgrades: d.upgrades, farm: form.farm,
      subsumed: d.build.subsumed ? { ability: d.build.subsumed.ability.uid, replaces: d.build.subsumed.replaces } : null,
      shards: d.build.shards.map((r) => ({ uid: r.uid, count: r.need })), shardBonuses: d.build.shardBonuses };
    if (await act("builds/save", body, "Build saved")) {
      clear();
      await changed();
      onsaved?.();
    }
    busy = false;
  }
</script>

{#snippet lookup(label: string)}
  <div class="build-lookup"><label class="field">{label}
    <input type="search" placeholder="Search mods and arcanes" autocomplete="off" bind:value={query} /></label>
    {#if hits.length}<div class="list">{#each hits as h (h.key)}<div class="list-row"><Art src={h.image} cls="sm" /><div class="main"><div class="t">{h.name}</div><div class="s">{h.sub}</div></div><button onclick={() => add(h)}>Add</button></div>{/each}</div>{/if}</div>
{/snippet}

<Card title="Import a build">
  {#if !form.draft}
    <ol class="build-steps">
      <li><label class="field" for="build-url">Paste the build's Overframe address and open it</label>
        <div class="row"><input id="build-url" class="grow" type="url" placeholder="https://overframe.gg/build/…" autocomplete="off" spellcheck="false" bind:value={form.url} />
          {#if address}<a class="btn" href={address} target="_blank" rel="noopener">Open in browser</a>{/if}</div></li>
      <li>On that page press <kbd>Ctrl+A</kbd>, then <kbd>Ctrl+C</kbd></li>
      <li><label class="field" for="build-text">Paste it here, or type one mod or arcane per line</label>
        <textarea id="build-text" rows="4" spellcheck="false" placeholder="Paste with Ctrl+V" bind:value={form.text} onpaste={paste}></textarea></li>
    </ol>
    <div class="row wrap" style="margin-top:14px"><button class="primary" disabled={busy || !(form.text.trim() || form.url.trim())} onclick={read}>Read build</button></div>
    {@render lookup("Or put a build together by name")}
  {:else}
    {@const b = form.draft.build}
    <div class="build-draft">
      <label class="field">Name<input type="text" maxlength="120" bind:value={form.name} /></label>
      <label class="field">Overframe link<input type="url" placeholder="https://overframe.gg/build/..." autocomplete="off" bind:value={form.link} /></label>
      <p class="muted">Found {b.rows.length} mods and arcanes{b.item ? ` for ${b.item.name}` : ""}. Leave out any that are not part of the build.{form.draft.upgrades.some((u) => u.rank == null) ? " Any without a rank counts to its top rank." : ""}</p>
    </div>
    <BuildRows rows={b.rows} onremove={leaveOut} />
    <BuildExtras build={b} draft />
    {@render lookup("Add what is not listed")}
    <div class="row wrap" style="margin-top:16px">
      <button class="primary" disabled={busy || !b.rows.length} onclick={save}>Save build</button>
      <button disabled={busy} onclick={clear}>Discard</button>
      {#if b.missing}<label class="check"><input type="checkbox" bind:checked={form.farm} />Add the {b.missing} missing to Farming</label>{/if}
    </div>
  {/if}
  {#if error}<div class="callout" style="margin-top:12px">{error}</div>{/if}
</Card>
