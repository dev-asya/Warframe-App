import type { Drop } from "../types/Drop";

// Reading a build out of what was copied from its page (src/builds.rs does the matching).

/** What a copied page says, one text to a line: its words, the names its pictures carry
 *  and the ranks of its mods.
 *  The page is only parsed, never shown or run. */
export function pageLines(html: string): string {
  const doc = new DOMParser().parseFromString(html, "text/html");
  const out: string[] = [];
  const add = (s: string | null) => {
    const t = s?.replace(/\s+/g, " ").trim();
    if (t && t !== out[out.length - 1]) out.push(t);
  };
  const walk = doc.createTreeWalker(doc.body, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    if (n instanceof Element) {
      if (/^(SCRIPT|STYLE)$/.test(n.tagName)) continue;
      for (const a of ["alt", "title", "aria-label"]) add(n.getAttribute(a));
      const rank = n.getAttribute("data-rank");
      if (rank && /^\d+$/.test(rank)) add(`Rank ${rank}`);
    } else if (!/^(SCRIPT|STYLE)$/.test(n.parentElement?.tagName ?? "")) add(n.nodeValue);
  }
  return out.join("\n");
}

/** Percent, short: 12.5, 0.38, 0.0021. */
export const percent = (n: number) => `${n >= 1 ? +n.toFixed(1) : +n.toPrecision(2)}%`;

/** Where something drops, on one line. */
export function place(d: Drop): string {
  const real = d.chance * (d.enemyDropChance != null ? d.enemyDropChance / 100 : 1);
  return [d.location, d.mode === "Enemy" ? "" : d.mode, d.rotation ? `rotation ${d.rotation}` : "", d.stage, percent(real)].filter(Boolean).join(", ");
}
