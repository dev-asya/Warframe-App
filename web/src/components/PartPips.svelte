<!-- One pip per part needed, filled when held, outlined when held only as a blueprint. -->
<script lang="ts">
  import { uncrafted } from "../lib/format";
  import Img from "./Img.svelte";
  let { parts }: { parts: { name: string; need: number; have: number; crafted?: number | null; image: string | null }[] } = $props();
</script>

{#each parts as p}
  {#each Array.from({ length: p.need }, (_, i) => i) as i}
    <span class="pip" class:ok={i < (uncrafted(p) ? p.crafted! : p.have)} class:bp={uncrafted(p) && i >= p.crafted!} title="{p.name} - own {p.have} of {p.need}{uncrafted(p) ? `, ${p.need - p.crafted!} still to craft` : ''}"><Img src={p.image} px={24} />{#if i === 0 && p.have > p.need}<b>{p.have}</b>{/if}</span>
  {/each}
{/each}
