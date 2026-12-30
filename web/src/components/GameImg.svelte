<!-- A texture from the game's interface (lib/game.ts), `px` by `px`; `instead` when it cannot be loaded. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { tex } from "../lib/game";
  let { path, px, cls = "", title = "", instead }: { path: string | null | undefined; px: number; cls?: string; title?: string; instead?: Snippet } = $props();
  let gone = $state(false);
  const picture = $derived(path);
  $effect(() => {
    void picture;
    gone = false;
  });
</script>

{#if path && !gone}
  <img class="gi {cls}" alt="" title={title || null} width={px} height={px} loading="lazy" src={tex(path, px)} onerror={() => (gone = true)} />
{:else}{@render instead?.()}{/if}
