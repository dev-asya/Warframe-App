<!-- One line of the crafting tree and, once opened, the lines it is made from. -->
<script lang="ts">
  import Art from "../components/Art.svelte";
  import Icon from "../components/Icon.svelte";
  import { openDetails } from "../lib/app.svelte";
  import { fmt, wiki } from "../lib/format";
  import type { CraftNode } from "../types/CraftNode";
  import CraftBranch from "./CraftBranch.svelte";
  let { node }: { node: CraftNode } = $props();

  // Whether nothing is left to craft: the blueprint of a part alone does not do.
  const ready = $derived((node.crafted ?? node.have ?? 0) >= node.count);
  // Required equipment still to build starts open: its recipe is what the tree is for.
  let toggled = $state<boolean | null>(null);
  const open = $derived(toggled ?? (node.kind === "item" && !ready && !node.building));
  const held = $derived.by(() => {
    if (node.building) return { text: "in the foundry", cls: "lotus" };
    if (node.have == null) return { text: "", cls: "" };
    if (ready) return { text: node.kind === "resource" ? `${fmt(node.have)} held` : node.crafted != null ? "crafted" : "owned", cls: "lotus" };
    if (node.have >= node.count) return { text: "blueprint owned, to craft", cls: "amber" };
    return { text: `${fmt(node.have)} / ${fmt(node.count)}`, cls: "warn-text" };
  });
  const hours = (s: number) => (s >= 3600 ? `${fmt(Math.round(s / 360) / 10)} h` : `${fmt(Math.max(1, Math.round(s / 60)))} min`);
  const cost = $derived([
    node.credits ? `${fmt(node.credits)} credits` : "",
    node.seconds ? `${hours(node.seconds)} per build` : "",
  ].filter(Boolean).join(", "));
</script>

<li>
  <div class="craft-line">
    {#if node.children.length}
      <button class="ghost craft-toggle" class:open aria-expanded={open} aria-label="What {node.name} is made from" onclick={() => (toggled = !open)}><Icon name="next" /></button>
    {:else}<span class="craft-toggle"></span>{/if}
    <Art src={node.image} cls="sm" />
    <span class="craft-count">{fmt(node.count)} ×</span>
    {#if node.kind !== "resource"}<button class="ghost craft-name" onclick={() => openDetails(node.uid)}>{node.name}</button>
    {:else if node.sources}<button class="ghost craft-name" onclick={() => openDetails(`drop:${node.name}`)}>{node.name}</button>
    {:else}<a class="craft-name" href={wiki(node.name)} target="_blank" rel="noopener">{node.name}</a>{/if}
    <span class="craft-held {held.cls}">{held.text}</span>
  </div>
  {#if node.recipeUnknown}<p class="muted craft-note">Crafted, but the game data has no recipe for it yet.</p>{/if}
  {#if open && node.children.length}
    {#if cost}<p class="muted craft-note">{cost}</p>{/if}
    <ul>{#each node.children as child, i (i)}<CraftBranch node={child} />{/each}</ul>
  {/if}
</li>
