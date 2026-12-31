<!-- How far along something is, as an arc around its picture. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  let { share, px, stroke = 4, title = "", cls = "", children }: { share: number; px: number; stroke?: number; title?: string; cls?: string; children?: Snippet } = $props();
  const full = $derived(Math.max(0, Math.min(1, share || 0)));
  const r = $derived((px - stroke) / 2);
  const round = $derived(2 * Math.PI * r);
</script>

<span class="ring {cls}" style:width="{px}px" style:height="{px}px" title={title || null}>
  <svg width={px} height={px} viewBox="0 0 {px} {px}" aria-hidden="true">
    <circle class="track" cx={px / 2} cy={px / 2} {r} stroke-width={stroke} />
    {#if full > 0}<circle class="arc" cx={px / 2} cy={px / 2} {r} stroke-width={stroke} stroke-dasharray="{full * round} {round}" transform="rotate(-90 {px / 2} {px / 2})" />{/if}
  </svg>
  {@render children?.()}
</span>
