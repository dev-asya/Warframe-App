import type { SyndicateCore } from "../types/SyndicateCore";
import { fmt } from "./format";

/** What of the next rank is there, in words: all of it, or which part and what is still short. */
export function rankStatus(r: SyndicateCore): { text: string; cls: string; title: string } | null {
  const next = r.next;
  if (!next) return null;
  const short = next.items.filter((i) => i.known && i.have < i.count);
  const credits = next.creditsHeld != null && next.creditsHeld < next.credits;
  const missing = [...short.map((i) => `${fmt(i.count - i.have)} ${i.name}`), ...(credits ? [`${fmt(next.credits - next.creditsHeld!)} Credits`] : [])];
  const what = short.length ? `${short.length} item${short.length > 1 ? "s" : ""} short` : "credits short";
  switch (r.ready) {
    case "ready":
      return {
        text: "Rank up ready",
        cls: "gold",
        title: !next.items.length ? "The standing is full, and this rank takes no items"
          : next.credits && next.creditsHeld == null ? "The standing is full and you hold the items. Your credits have not been read"
          : "The standing is full and you hold everything this rank takes",
      };
    case "standingOnly":
      return { text: `Standing ready, ${what}`, cls: "", title: `Still needed: ${missing.join(", ")}` };
    case "itemsUnknown":
      return { text: "Standing ready, items not read", cls: "", title: "The app has not read your inventory, so it cannot tell whether you hold the items" };
    case "itemsOnly":
      return { text: `Items ready, ${fmt(r.size - r.progress)} standing short`, cls: "", title: `You hold everything ${next.name} takes` };
    default:
      return null;
  }
}
