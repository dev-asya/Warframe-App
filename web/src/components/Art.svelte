<!-- An item picture, from the engine's art cache at the size of its slot. A dropped request is
     tried twice more; a picture the source does not have leaves the slot empty. -->
<script lang="ts">
  import { artUrl } from "../lib/format";
  let { src, cls = "" }: { src: string | null | undefined; cls?: "" | "sm" | "lg" | "xl" | string } = $props();
  // The picture area of each .art size in app.css: the box minus its 1 px border.
  const PX: Record<string, number> = { sm: 30, lg: 70, xl: 102 };
  let attempt = $state(0);
  let hidden = $state(false);
  // Between two tries nothing is drawn, not the browser's broken-picture mark.
  let waiting = $state(false);
  let retry: ReturnType<typeof setTimeout> | undefined;
  const url = $derived(src ? artUrl(src, PX[cls] || 42) + (attempt ? `&_r=${attempt}` : "") : "");
  // Another picture in the same slot (a list that changed) starts over. By its value: the same
  // address arriving again with fresh data loads nothing, so a failed picture must stay failed.
  const picture = $derived(src);
  $effect(() => {
    void picture;
    attempt = 0;
    hidden = false;
    waiting = false;
    return () => clearTimeout(retry);
  });
  function failed() {
    waiting = true;
    if (attempt >= 2) hidden = true;
    else retry = setTimeout(() => attempt++, 400 * (attempt + 1));
  }
</script>

{#if src && !hidden}
  <img
    class="art {cls}"
    loading="lazy"
    decoding="async"
    alt=""
    src={url}
    style:visibility={waiting ? "hidden" : null}
    onerror={failed}
    onload={(e) => { hidden = !(e.currentTarget as HTMLImageElement).naturalWidth; waiting = false; }}
  />
{:else}
  <div class="art none {cls}"></div>
{/if}
