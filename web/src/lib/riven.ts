// What the riven views share.

import type { Graded } from "../types/Graded";
import type { RivenPrices } from "../types/RivenPrices";

/** A grade's colour class: green, gold or coral. */
export const gradeClass = (g: string | null | undefined) => (g?.[0] === "A" ? "a" : g?.[0] === "B" ? "b" : "c");

export const median = (p: RivenPrices | null | undefined) => (p?.median == null ? null : Math.round(Number(p.median)));

/** No riven rolls this: a number, the rank or the stat count is wrong, so its grade means nothing. */
export const impossible = (g: Graded) => g.outOfRange || g.signConflict;
