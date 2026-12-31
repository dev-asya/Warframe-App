<!-- AlecaFrame's statistics export: picked, shown, then added to the history of the account shown. -->
<script lang="ts">
  import { act, pickJson } from "../lib/api";
  import { dayText } from "../lib/chart";
  import { fmt } from "../lib/format";
  import type { ExportPreview } from "../types/ExportPreview";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";

  let { again = false, ondone }: { again?: boolean; ondone: () => void } = $props();
  let file: unknown = null;
  let preview = $state<ExportPreview | null>(null);
  let busy = $state(false);

  async function pick() {
    file = await pickJson();
    if (file != null) preview = await act<ExportPreview>("timeline/read", file);
  }
  async function add() {
    busy = true;
    if (await act("timeline/import", file, "AlecaFrame history imported")) {
      preview = null;
      ondone();
    }
    busy = false;
  }
</script>

<button class:primary={!again} onclick={pick}><Icon name="tray" /> {again ? "Import again" : "Import from AlecaFrame"}</button>

{#if preview}
  {@const p = preview}
  <Modal label="Import AlecaFrame history" onclose={() => (preview = null)}>
    <div class="modal-head"><div><h2>Add this history to {p.account}?</h2>
      <p class="muted">{fmt(p.days)} days and {fmt(p.trades)} trades{p.from && p.until ? `, from ${dayText(p.from)} to ${dayText(p.until)}` : ""}.</p></div></div>
    <div class="modal-notes">
      {#if p.warning}<p class="callout">{p.warning}</p>{/if}
      {#if p.replaces}<p class="callout">It is from another AlecaFrame user than the last import, and replaces it.</p>{/if}
      {#if p.skipped}<p>{fmt(p.skipped)} entries could not be read and are left out.</p>{/if}
      <p>Days this app recorded itself stay as they are. Everything stays on this computer, and you can remove the import again.</p>
    </div>
    <div class="modal-foot"><button onclick={() => (preview = null)}>Cancel</button><button class="primary" disabled={busy} onclick={add}>Import</button></div>
  </Modal>
{/if}
