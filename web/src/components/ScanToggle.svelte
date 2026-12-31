<!-- The memory scan's switch and what it last did. Switching it on goes through a warning first:
     it can cost the account. Nothing shows in a build made without the scan. -->
<script lang="ts">
  import { act } from "../lib/api";
  import { app, poll } from "../lib/app.svelte";
  import { ago, fmt } from "../lib/format";
  import { toast } from "../lib/toasts.svelte";
  import Countdown from "./Countdown.svelte";
  import Modal from "./Modal.svelte";

  const m = $derived(app.state?.sources.memscan);
  const on = $derived(!!m && m.state !== "off" && m.state !== "absent");
  let risk = $state<{ resolve: (yes: boolean) => void; agreed: boolean } | null>(null);
  const askRisk = () => new Promise<boolean>((resolve) => (risk = { resolve, agreed: false }));
  function answerRisk(yes: boolean) {
    risk?.resolve(yes);
    risk = null;
  }

  let busy = $state(false);
  async function toggle(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    const want = el.checked;
    busy = true;
    if ((!want || (await askRisk())) && (await act("settings", { memory_scan_enabled: want }))) {
      toast(want ? "On: your inventory is read at the next login or loading screen" : "Inventory reading is off");
      await poll();
    }
    // A refused change is put back.
    el.checked = on;
    busy = false;
  }
</script>

{#if m && m.state !== "absent"}
  <div class="setting scan-toggle">
    <div><div class="l">Read my inventory from the game</div>
      <div class="d" aria-live="polite">
        {#if m.state === "off"}Off. When on, it reads your counts at login and loading screens only.
        {:else if m.state === "scanning"}Reading… {Math.round(m.progress * 100)}%
        {:else if m.state === "unavailable"}{m.detail || "Not possible on this system."}
        {:else if m.state === "error"}<span class="warn-text">{m.detail || "Failed."}</span>
        {:else}{#if m.last}Last read {ago(m.last.t)}: {fmt(m.last.stacks)} stacks in {m.last.seconds}s.{/if}
          {m.detail || (m.last ? "" : "Waiting for your next login or loading screen. A trip to a relay or your dojo will do.")}{/if}
        {#if m.next}Next read in <Countdown until={m.next} done="a moment" />.{/if}</div></div>
    <div><span class="switch"><input type="checkbox" checked={on} disabled={busy} aria-label="Read my inventory from the game" onchange={toggle} /><span></span></span></div>
  </div>
{/if}

{#if risk}
  <Modal label="Read this before you turn it on" onclose={() => answerRisk(false)}>
    <div class="modal-head"><div class="grow"><h2>Read this before you turn it on</h2></div></div>
    <div class="modal-notes">
      <p><b>Memory scanning is a big risk.</b> Only turn it on if you know what you are doing: it may lead to a
        <b>permanent suspension of your Warframe account</b>, and of any account you make after it.</p>
      <p><b>This is a real warning.</b> It can happen to you.</p>
      {#if app.state?.os === "windows"}<p>On Windows the read means opening the game with read rights, which the game can see.</p>{/if}
      <p>Digital Extremes' EULA forbids third-party programs that collect information about the game. You use this
        entirely at your own risk; nobody can get a suspended account back for you.</p>
      <label class="row" style="gap:8px;margin:12px 0 4px;cursor:pointer"><input type="checkbox" bind:checked={risk.agreed} />
        <span>I have read and understand the risks</span></label>
    </div>
    <div class="modal-foot"><button type="button" onclick={() => answerRisk(false)}>Cancel</button>
      <button type="button" class="primary" disabled={!risk.agreed} onclick={() => answerRisk(true)}>Turn it on</button></div>
  </Modal>
{/if}
