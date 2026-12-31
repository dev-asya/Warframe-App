<!-- The sidebar: the pages, in groups. In a narrow window only their icons are left. -->
<script lang="ts">
  import { app, route } from "../lib/app.svelte";
  import { NAV, navKey } from "../lib/nav";
  import Icon from "./Icon.svelte";

  const S = $derived(app.state);
</script>

<aside class="rail">
  <nav id="nav" aria-label="Pages">
    {#each NAV as p (p.id)}
      {#if p.group}<span class="nav-group">{p.group}</span>{/if}
      {@const key = navKey(p.id)}
      {@const n = p.badge && S ? p.badge(S) : 0}
      <a href="#{p.id}" class:on={route.page === p.id} class:last={p.id === "settings"} title={p.title} aria-current={route.page === p.id ? "page" : undefined} aria-keyshortcuts={key || undefined}>
        <Icon name={p.icon} /><span>{p.title}</span>
        {#if n}<b class="nav-badge" title={p.badgeTitle?.(n) ?? ""}>{n > 99 ? "99+" : n}<span>{" done"}</span></b>
        {:else if key}<kbd class="key" aria-hidden="true">{key}</kbd>{/if}
      </a>
    {/each}
  </nav>
</aside>
