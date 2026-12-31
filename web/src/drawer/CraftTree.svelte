<!-- How a piece of equipment is built: its recipe with the recipe of everything crafted for it
     below (src/crafting.rs), and what one build still takes in all. -->
<script lang="ts">
  import { fmt } from "../lib/format";
  import type { CraftPlan } from "../types/CraftPlan";
  import CraftBranch from "./CraftBranch.svelte";
  import ResourceRows from "./ResourceRows.svelte";
  let { plan, totals = true }: { plan: CraftPlan; totals?: boolean } = $props();
  const credits = $derived(plan.credits);
</script>

<div class="dsec"><h2>Crafting tree</h2>
  <p class="muted craft-lead">The whole recipe for one, from nothing. Open a line to see what it is made from.</p>
  <ul class="craft-tree">
    {#each plan.tree.children as node, i (i)}<CraftBranch {node} />{/each}
  </ul>
</div>
{#if totals}
  <div class="dsec"><h2>Total still needed</h2>
    <p class="muted craft-lead">For one build, with the ingredients of everything it requires. What is already crafted, or crafting in the foundry, is left out.</p>
    {#if plan.unknown.length}<p class="callout">Not included, because the game data has no recipe for them: {plan.unknown.join(", ")}.</p>{/if}
    <div class="list"><ResourceRows resources={plan.materials} />
      {#if credits.need}
        <div class="list-row res-row"><img class="res-pic" alt="" src="icons/credits.png" />
          <div class="main"><div class="t">Credits</div>
            <div class="s">{credits.have == null ? "Held: unknown" : `${fmt(credits.have)} held`}, {fmt(credits.need)} needed{#if credits.have != null && credits.have < credits.need}, <span class="warn-text">{fmt(credits.need - credits.have)} short</span>{/if}</div></div></div>
      {/if}
    </div>
  </div>
{/if}
