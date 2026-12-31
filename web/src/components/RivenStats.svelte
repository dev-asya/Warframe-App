<!-- A riven's stats, each with its grade and where it landed between the lowest and highest roll. -->
<script lang="ts">
  import { gradeClass, impossible } from "../lib/riven";
  import type { Graded } from "../types/Graded";
  let { stats }: { stats: Graded[] } = $props();
  const off = (n: number) => {
    const s = Math.abs(n).toFixed(1);
    return `${s === "0.0" ? "" : n > 0 ? "+" : "−"}${s}%`;
  };
</script>

<div class="riv-stats">
  {#each stats as g}
    {@const bad = impossible(g)}
    <div class="riv-stat"><span class="riv-grade {gradeClass(bad ? null : g.grade)}">{bad ? "?" : g.grade}</span>
      <span class="grow"><b>{g.printed}</b> {g.stat}</span>{#if !bad}<span class="muted num" title="Compared with the average roll">{off(g.deviation)}</span>{/if}
      {#if !bad}<div class="riv-roll {gradeClass(g.grade)}"><i style:width="{Math.max(0, Math.min(100, (g.deviation + 10) * 5))}%"></i><b></b></div>{/if}
      {#if g.signConflict}<span class="warn-text">This stat cannot roll this way.</span>
      {:else if g.outOfRange}<span class="warn-text">No riven of this weapon rolls this. Check the number, the rank and how many stats it has.</span>{/if}</div>
  {/each}
</div>
