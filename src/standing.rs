//! Syndicate standing: each syndicate's ranks and what they cost, the daily limits, the
//! medallions held, and what standing buys on warframe.market.
//!
//! The syndicates come from the game's own export (warframe-public-export-plus
//! `ExportSyndicates.json`, English names from its `dict.en.json`); the account's standing from
//! DE's profile or the inventory (`sources::Standing`). Standing counts up over all ranks
//! (289,873 is rank 5, whose range the export gives as 240,000-372,000), and every
//! `DailyAffiliation*` pool reads 16,000 + 500 x MR when nothing was earned that day, 0 once
//! it is capped.

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::gamedata;
use crate::sources::{Affiliation, Standing};
use crate::views::View;
use crate::{clock, now};

/// Where the game's interface pictures are served (see `art.rs`).
const GAME_FILES: &str = "https://browse.wf";
/// Counts for any syndicate: shown once, not under every syndicate.
const UNIVERSAL_MEDALLION: &str = "/Lotus/Types/Items/SyndicateDogTags/UniversalSyndicateDogTag";

/// The order syndicates are shown in: the six factions, then the open worlds and the rest roughly
/// in the order the game added them. A syndicate not listed here comes last.
const ORDER: [&str; 21] = [
    "SteelMeridianSyndicate",
    "ArbitersSyndicate",
    "CephalonSudaSyndicate",
    "PerrinSyndicate",
    "RedVeilSyndicate",
    "NewLokaSyndicate",
    "CetusSyndicate",
    "QuillsSyndicate",
    "SolarisSyndicate",
    "VoxSyndicate",
    "VentKidsSyndicate",
    "EntratiSyndicate",
    "NecraloidSyndicate",
    "ZarimanSyndicate",
    "EntratiLabSyndicate",
    "HexSyndicate",
    "KahlSyndicate",
    "NightcapJournalSyndicate",
    "ConclaveSyndicate",
    "LibrarySyndicate",
    "EventSyndicate",
];

/// Standing allowed per day in each pool: 16,000 + 500 per mastery rank (34,000 at MR 36).
pub fn daily_cap(mastery_rank: i64) -> i64 {
    16_000 + 500 * mastery_rank.max(0)
}

/// Focus allowed per day: 250,000 + 5,000 per mastery rank (430,000 at MR 36, 250,000 at MR 0).
pub fn daily_focus_cap(mastery_rank: i64) -> i64 {
    250_000 + 5_000 * mastery_rank.max(0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Steel Meridian, Arbiters, Suda, Perrin, Red Veil, New Loka: one shared daily pool.
    Faction,
    /// A Nightwave season; only the current one matters.
    Nightwave,
    Other,
}

#[derive(Clone, Debug)]
pub struct Rank {
    pub level: i64,
    pub name: String,
    pub icon: Option<String>,
    /// The standing range of the rank, counted like the account's standing.
    pub min: i64,
    pub max: i64,
    /// What reaching this rank costs.
    pub credits: i64,
    pub items: Vec<(String, i64)>,
}

#[derive(Clone, Debug)]
pub struct Offer {
    /// The item's own uid (the export lists it as a store item).
    pub uid: String,
    pub standing: i64,
    /// The rank it needs.
    pub level: i64,
}

#[derive(Clone, Debug)]
pub struct Syndicate {
    pub tag: String,
    pub name: String,
    pub icon: Option<String>,
    /// "#rrggbb", the syndicate's own colour.
    pub colour: Option<String>,
    /// The game's own line about it.
    pub description: Option<String>,
    pub kind: Kind,
    /// The daily pool it counts against, by the name the profile gives it
    /// ("DailyAffiliationCetus"); `None` when its standing has no daily limit.
    pub pool: Option<String>,
    /// Lowest rank first. Rank 0 (neutral) is not listed; it lies between -1 and 1.
    pub ranks: Vec<Rank>,
    /// For factions: what standing gained here does to the others, as a share (-1 to 1).
    pub allies: Vec<(String, f64)>,
    pub offers: Vec<Offer>,
    /// Items handed in for standing, with the standing each gives.
    pub medallions: Vec<(String, i64)>,
    /// Whether those hand-ins count against the daily pool.
    pub medallions_capped: bool,
}

impl Syndicate {
    fn rank(&self, level: i64) -> Option<&Rank> {
        self.ranks.iter().find(|r| r.level == level)
    }

    /// Ranks counted in steps of one rather than standing (Kahl's Garrison, Nightcap).
    pub fn counts_steps(&self) -> bool {
        self.ranks.last().is_some_and(|r| r.max <= 10)
    }
}

#[derive(Default)]
pub struct Syndicates {
    pub list: IndexMap<String, Syndicate>,
}

/// "STANDING_LIMIT_BIN_CETUS" -> "DailyAffiliationCetus", the name of the same pool in the
/// profile; the shared faction pool is plain "DailyAffiliation".
fn pool_name(bin: &str) -> Option<String> {
    let rest = bin.strip_prefix("STANDING_LIMIT_BIN_")?;
    match rest {
        "NONE" => None,
        "NORMAL" => Some("DailyAffiliation".to_string()),
        _ => {
            let lower = rest.to_lowercase();
            let mut chars = lower.chars();
            let first = chars.next()?.to_ascii_uppercase();
            Some(format!("DailyAffiliation{first}{}", chars.as_str()))
        }
    }
}

/// The game writes some names in capitals ("OLD MATE"); the app shows them like the others.
fn tidy(name: &str) -> String {
    if name.chars().any(|c| c.is_lowercase()) {
        return name.to_string();
    }
    name.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "0x00F39579" -> "#f39579".
fn colour(v: &Value) -> Option<String> {
    let raw = v["value"].as_str()?.trim_start_matches("0x");
    let hex = raw.get(raw.len().checked_sub(6)?..)?;
    hex.chars().all(|c| c.is_ascii_hexdigit()).then(|| format!("#{}", hex.to_lowercase()))
}

/// The syndicates from the export, named from the dictionary.
pub fn build(export: &Value, dict: &Value) -> Syndicates {
    let text = |key: &Value| key.as_str().and_then(|k| dict[k].as_str()).map(tidy);
    let mut list = IndexMap::new();
    for (tag, s) in export.as_object().into_iter().flatten() {
        let kind = if tag.starts_with("RadioLegion") {
            Kind::Nightwave
        } else if s["dailyLimitBin"] == "STANDING_LIMIT_BIN_NORMAL" {
            Kind::Faction
        } else {
            Kind::Other
        };
        let mut ranks: Vec<Rank> = s["titles"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| Rank {
                level: t["level"].as_i64().unwrap_or(0),
                name: text(&t["name"]).unwrap_or_else(|| format!("Rank {}", t["level"])),
                icon: t["icon"].as_str().map(|p| format!("{GAME_FILES}{p}")),
                min: t["minStanding"].as_i64().unwrap_or(0),
                max: t["maxStanding"].as_i64().unwrap_or(0),
                credits: t["sacrifice"]["credits"].as_i64().unwrap_or(0),
                items: t["sacrifice"]["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|i| Some((i["ItemType"].as_str()?.to_string(), i["ItemCount"].as_i64().unwrap_or(1))))
                    .collect(),
            })
            .collect();
        ranks.sort_by_key(|r| r.level);
        let offers = s["favours"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| {
                // "/Lotus/StoreItems/Upgrades/Mods/..." sells "/Lotus/Upgrades/Mods/...".
                let uid = f["storeItem"].as_str()?.replacen("/StoreItems", "", 1);
                Some(Offer {
                    uid,
                    standing: f["standingCost"].as_i64().unwrap_or(0),
                    level: f["requiredLevel"].as_i64().unwrap_or(0),
                })
            })
            .collect();
        let syndicate = Syndicate {
            tag: tag.clone(),
            name: text(&s["name"])
                .unwrap_or_else(|| gamedata::camel_name(tag).trim_end_matches(" Syndicate").to_string()),
            icon: s["icon"].as_str().map(|p| format!("{GAME_FILES}{p}")),
            colour: colour(&s["colour"]),
            description: s["description"].as_str().and_then(|k| dict[k].as_str()).map(str::to_string),
            kind,
            pool: s["dailyLimitBin"].as_str().and_then(pool_name),
            ranks,
            allies: s["alignments"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(other, share)| Some((other.clone(), share.as_f64()?)))
                .collect(),
            offers,
            medallions: s["medallions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| Some((m["itemType"].as_str()?.to_string(), m["standing"].as_i64()?)))
                .collect(),
            medallions_capped: s["medallionsCappedByDailyLimit"] == true,
        };
        list.insert(tag.clone(), syndicate);
    }
    let place = |tag: &str| ORDER.iter().position(|t| *t == tag).unwrap_or(ORDER.len());
    list.sort_by(|a, _, b, _| place(a).cmp(&place(b)));
    Syndicates { list }
}

/// Where an account stands within its rank.
#[derive(Debug, PartialEq)]
pub struct Progress {
    /// Standing within the rank: from 0 up to `size`; below 0 for a negative rank, down to
    /// `-size`.
    pub value: i64,
    pub size: i64,
    /// The rank's standing is full and a higher rank exists: rank up to earn more.
    pub at_cap: bool,
    /// The top rank, full: anything earned now is lost unless standing is spent.
    pub full: bool,
}

/// Rank progress the way the game shows it: neutral counts from 0 to the first rank's start,
/// a positive rank from its start to its end, a negative one down from its upper end.
pub fn progress(s: &Syndicate, a: Affiliation) -> Progress {
    let top = s.ranks.iter().map(|r| r.level).max().unwrap_or(0);
    if s.counts_steps() {
        // Ranked by what the account has done: no standing to fill, spend or rank up with.
        return Progress { value: a.title.max(0), size: top, at_cap: false, full: false };
    }
    match s.rank(a.title) {
        Some(r) if a.title < 0 => {
            Progress { value: a.standing - r.max, size: r.max - r.min, at_cap: false, full: false }
        }
        Some(r) => {
            let full_rank = a.standing >= r.max;
            Progress {
                value: a.standing - r.min,
                size: r.max - r.min,
                at_cap: full_rank && a.title < top,
                full: full_rank && a.title >= top,
            }
        }
        None => {
            // Neutral (or a syndicate without ranks, like Simaris): up to the first rank.
            let first = s.rank(1).map(|r| r.min).filter(|f| *f > 0);
            Progress {
                value: a.standing,
                size: first.unwrap_or(0),
                at_cap: first.is_some_and(|f| a.standing >= f),
                full: false,
            }
        }
    }
}

/// The account's standing from its profile and inventory: each syndicate from the newer source
/// that has it, the daily pools from the newest source that has them.
pub struct Merged {
    pub syndicates: IndexMap<String, Affiliation>,
    /// Pools with when they were read.
    pub daily: Option<(IndexMap<String, i64>, f64)>,
    pub focus: Option<(i64, f64)>,
    /// When the newest source was read, and what it was.
    pub as_of: Option<(f64, &'static str)>,
}

pub fn merge(readings: &[(&Standing, f64, &'static str)]) -> Merged {
    let mut sorted: Vec<&(&Standing, f64, &str)> = readings.iter().collect();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut out = Merged { syndicates: IndexMap::new(), daily: None, focus: None, as_of: None };
    for (st, t, label) in sorted {
        for (tag, a) in &st.syndicates {
            out.syndicates.insert(tag.clone(), *a);
        }
        if !st.daily.is_empty() {
            out.daily = Some((st.daily.clone(), *t));
        }
        if let Some(f) = st.daily_focus {
            out.focus = Some((f, *t));
        }
        out.as_of = Some((*t, *label));
    }
    out
}

/// The standing of the account shown, from its profile and its inventory.
fn merged(view: &View) -> Merged {
    let mut readings = Vec::new();
    if let Some(p) = view.profile.as_deref() {
        if let Some(st) = &p.standing {
            readings.push((st, p.fetched, "profile"));
        }
    }
    if let Some(inv) = view.inv.as_deref() {
        if let Some(st) = &inv.standing {
            readings.push((st, inv.as_of(), "inventory"));
        }
    }
    merge(&readings)
}

/// What is held of exactly `uid`: a rank-up takes the blueprint or the crafted part it names,
/// not either. A count set by hand is for both, and equipment is counted apart from stacks.
pub fn held(view: &View, uid: &str) -> i64 {
    if view.hand_counted(uid) {
        return view.count(uid);
    }
    if view.cat.items.contains_key(uid) { view.owned(uid).unwrap_or(0) } else { view.held_stack(uid) }
}

/// A syndicate and where the account shown stands in it.
pub struct Climb<'a> {
    pub syndicate: &'a Syndicate,
    /// The account's standing there has been read; else it is taken to be neutral.
    pub known: bool,
    pub title: i64,
    /// Enough standing for the next rank.
    pub at_cap: bool,
    /// The rank to reach next; `None` at the top, and below neutral, where ranks cost nothing.
    pub next: Option<&'a Rank>,
}

/// Where the account stands with `tag`; `None` for a syndicate whose ranks take no items or
/// credits (Nightwave, Kahl's Garrison).
pub fn climb<'a>(view: &'a View, tag: &str) -> Option<Climb<'a>> {
    let s = view.cat.syndicates.list.get(tag)?;
    if s.kind == Kind::Nightwave || !s.ranks.iter().any(|r| r.credits > 0 || !r.items.is_empty()) {
        return None;
    }
    let mine = merged(view).syndicates.get(tag).copied();
    let a = mine.unwrap_or_default();
    Some(Climb {
        syndicate: s,
        known: mine.is_some(),
        title: a.title,
        at_cap: progress(s, a).at_cap,
        next: s.rank(a.title + 1).filter(|_| a.title >= 0),
    })
}

/// How far the next rank is within reach. A rank-up takes a full standing bar, the items and the
/// credits, and the game asks for all of them at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub enum Readiness {
    /// Everything is there: standing, items and credits.
    Ready,
    /// The standing is full, but items or credits are short.
    StandingOnly,
    /// The standing is full, but no inventory has been read, so the items are not known.
    ItemsUnknown,
    /// Items and credits are held, but the standing is not full yet.
    ItemsOnly,
    /// Neither the standing nor all the items, or no rank-up to buy.
    Not,
}

fn readiness(at_cap: bool, next: Option<&NextRank>) -> Readiness {
    let Some(next) = next else { return Readiness::Not };
    // Credits that were never read do not hold a rank back; items that were not read do.
    let short = next.items.iter().any(|i| i.known && i.have < i.count)
        || next.credits_held.is_some_and(|held| held < next.credits);
    let unread = next.items.iter().any(|i| !i.known);
    match (at_cap, short, unread) {
        (true, true, _) => Readiness::StandingOnly,
        (true, false, true) => Readiness::ItemsUnknown,
        (true, false, false) => Readiness::Ready,
        (false, false, false) if !next.items.is_empty() => Readiness::ItemsOnly,
        (false, ..) => Readiness::Not,
    }
}

/// Who a syndicate is and how to reach it. The game's files hold only a line of flavour, so these
/// are written here, checked against wiki.warframe.com in December 2026.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct About {
    pub bio: String,
    /// Where to find them; the rest is empty for a syndicate the app does not know yet.
    pub place: String,
    pub unlock: String,
    pub earn: String,
}

fn about(s: &Syndicate) -> Option<About> {
    const PLEDGE: &str = "Mastery rank 3, then pledge to them at the Syndicates console in your Orbiter.";
    const FACTION: &str = "Pledge to them and part of the affinity you earn in missions becomes standing. From rank 1 there are daily syndicate missions, which also hide medallions to hand in at their relay room.";
    let (bio, place, unlock, earn) = match s.tag.as_str() {
        "SteelMeridianSyndicate" => (
            "Grineer deserters who fight a guerrilla war to protect what is left of the colonies.",
            "Any relay: East Wing, off the Concourse.",
            PLEDGE,
            FACTION,
        ),
        "ArbitersSyndicate" => (
            "Seekers of truth through discipline, who think the Tenno are more than the warriors of legend.",
            "Any relay: East Wing, off the Concourse.",
            PLEDGE,
            FACTION,
        ),
        "CephalonSudaSyndicate" => (
            "A vast, curious Cephalon who collects knowledge and hates to see it destroyed.",
            "Any relay: East Wing, off the Concourse.",
            PLEDGE,
            FACTION,
        ),
        "PerrinSyndicate" => (
            "Merchants who split from the Corpus to bring order through fair trade and prosperity.",
            "Any relay: West Wing, off the Concourse.",
            PLEDGE,
            FACTION,
        ),
        "RedVeilSyndicate" => (
            "Zealots who see corruption everywhere and mean to purge it, whatever the cost in blood.",
            "Any relay: West Wing, off the Concourse.",
            PLEDGE,
            FACTION,
        ),
        "NewLokaSyndicate" => (
            "Worshippers of pure humanity and of Earth as it was before its corruption.",
            "Any relay: West Wing, off the Concourse.",
            PLEDGE,
            FACTION,
        ),
        "CetusSyndicate" => (
            "Merchants, fishers and survivors who live around an Orokin tower at the edge of the Plains of Eidolon.",
            "Cetus, on Earth. Konzu, near the gate to the Plains, gives out bounties.",
            "No quest needed to visit Cetus.",
            "Konzu's bounties, and the fish, gems and animals you bring back from the Plains.",
        ),
        "QuillsSyndicate" => (
            "A secretive order that serves the Unum and studies the Sentients. They make Amps.",
            "Cetus, on Earth: a cave in the northeast, behind Konzu's notice board. Its door opens only for your Operator. Ask for Onkko.",
            "Finish The War Within.",
            "Hand Onkko Sentient Cores from Eidolons and other Sentients, or a max-rank Amp.",
        ),
        "SolarisSyndicate" => (
            "Indebted workers of Fortuna who are rising up against their Corpus masters.",
            "Fortuna, on Venus, under the Orb Vallis. Eudico gives out bounties.",
            "Finish the Vox Solaris quest for full access.",
            "Eudico's bounties, Debt-Bonds handed to Ticker, and the fish, gems and animals of the Orb Vallis.",
        ),
        "VoxSyndicate" => (
            "The hidden core of Solaris United, which strikes at the Corpus and their Orb Mothers.",
            "Fortuna, on Venus: Little Duck, in the back room. Talk to her as your Operator or Drifter, not in your Warframe.",
            "Finish The War Within.",
            "Hand Little Duck Toroids. They drop in the Orb Vallis, and the Profit-Taker and Exploiter Orbs always give some.",
        ),
        "VentKidsSyndicate" => (
            "Kids who live in Fortuna's air ducts and race K-Drives across the Orb Vallis.",
            "Fortuna, on Venus: the painted vent on the second floor, by Legs' shop. Roky is on the fast travel list.",
            "Finish the Vox Solaris quest to get your first K-Drive.",
            "Do K-Drive tricks and finish K-Drive races in the Orb Vallis.",
        ),
        "EntratiSyndicate" => (
            "A bitter, divided Orokin family of Void researchers, stranded on Infested Deimos.",
            "The Necralisk, on Deimos.",
            "Finish the Heart of Deimos quest.",
            "Earn the family's tokens (bounties for Mother; fish, gems, tags and resources for the others) and trade them to Grandmother.",
        ),
        "NecraloidSyndicate" => (
            "Loid, a Necramech who kept his mind, and Otak, the Cephalon who shares his body.",
            "The Necralisk, on Deimos: behind the door at its north end, which opens for your Operator. After Whispers in the Walls your Warframe can enter too.",
            "Finish Heart of Deimos and The War Within.",
            "Hand Loid Orokin Matrices, from Necramechs and Mother's Isolation Vault bounties.",
        ),
        "ZarimanSyndicate" => (
            "The last crew of the Zariman, given a second life by the Void and struggling to stay sane.",
            "The Chrysalith, on the Zariman Ten Zero. Quinn gives out bounties and handles rank-ups.",
            "Finish the Angels of the Zariman quest.",
            "Collect Voidplumes in Zariman missions and Quinn's bounties, and trade them to Archimedean Yonta.",
        ),
        "EntratiLabSyndicate" => (
            "Three animals changed by Albrecht Entrati's Void experiments, now as clever as people.",
            "The Sanctum Anatomica, under the Necralisk on Deimos. Fibonacci gives out bounties and handles rank-ups.",
            "Finish the Whispers in the Walls quest.",
            "Trade Voca to Loid. Fibonacci's bounties, Netracells and Deep Archimedea earn it too.",
        ),
        "HexSyndicate" => (
            "Six people turned into Protoframes by Albrecht Entrati, defending Höllvania in 1999.",
            "The Höllvania Central Mall. Arthur handles rank-ups.",
            "Finish The Hex quest.",
            "The Hex's bounties and Temporal Archimedea, and treasures and pizza handed to Leticia.",
        ),
        "KahlSyndicate" => (
            "Kahl-175 and the Grineer brothers he frees from Narmer.",
            "The Drifter's Camp, on Earth, also on the fast travel list. Chipper runs the shop.",
            "Finish the Veilbreaker quest.",
            "No standing: ranks come from Kahl's weekly Break Narmer missions.",
        ),
        "NightcapJournalSyndicate" => (
            "A mushroom collector who trades in what grows in the Deepmines.",
            "Fortuna, on Venus: the Airlock vent near the entrance.",
            "Finish The New War.",
            "No standing: ranks come from analyzing mushrooms, found in Deepmines bounties.",
        ),
        "ConclaveSyndicate" => (
            "Teshin's school for Tenno who test themselves against each other.",
            "Any relay: North Wing, first floor. Ask for Teshin.",
            "Open from the start, at any relay.",
            "Play Conclave (player versus player) matches.",
        ),
        "LibrarySyndicate" => (
            "Cephalon Simaris, who preserves the creatures of the system by having them scanned.",
            "Any relay: North Wing, second floor, by elevator, or fast travel to Cephalon Simaris.",
            "No quest needed to visit.",
            "Scan targets with Synthesis Scanners. His daily task gives the most. He has no ranks.",
        ),
        "EventSyndicate" => (
            "The shop of Operation: Plague Star, open only while the event runs.",
            "Cetus, on Earth: Nakak.",
            "Only during Operation: Plague Star.",
            "Plague Star bounties from Konzu.",
        ),
        _ if s.kind == Kind::Nightwave => (
            "Nora Night's radio show, which rewards you for daily and weekly tasks.",
            "The Nightwave entry in your Orbiter and the pause menu: there is nobody to visit.",
            "Open to everyone while a season runs.",
            "Finish the daily and weekly acts.",
        ),
        _ => {
            let bio = s.description.clone()?;
            return Some(About { bio, place: String::new(), unlock: String::new(), earn: String::new() });
        }
    };
    Some(About { bio: bio.into(), place: place.into(), unlock: unlock.into(), earn: earn.into() })
}

/// What is left of a daily allowance: as read, unless the read is from before the last reset,
/// when the whole allowance is back.
fn left_today(read: i64, read_at: f64, cap: Option<i64>) -> (Option<i64>, bool) {
    let last_reset = clock::next_daily_reset(now()) - 86_400.0;
    if read_at < last_reset {
        return (cap, false);
    }
    (Some(read), true)
}

/// The Standing page and the Overview card: every syndicate, the daily pools, and the medallions.
#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct StandingView {
    pub syndicates: Vec<SyndicateRow>,
    pub pools: Vec<Pool>,
    pub focus: Allowance,
    pub mastery_rank: Option<i64>,
    /// The daily standing cap of every pool.
    pub cap: Option<i64>,
    /// The next daily reset, ISO.
    pub reset: String,
    pub as_of: Option<f64>,
    /// What the standing was read from: "profile" or "inventory".
    pub source: Option<&'static str>,
    /// Universal medallions held.
    pub universal: i64,
    pub loaded: bool,
    /// The account shown (`/api/standing` only).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<String>,
}

/// One daily standing pool, named after the syndicates in it.
#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct Pool {
    pub key: String,
    pub name: String,
    pub left: Option<i64>,
    pub cap: Option<i64>,
    /// Read today (else the whole allowance is assumed back).
    pub read: bool,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Allowance {
    pub left: Option<i64>,
    pub cap: Option<i64>,
    pub read: bool,
}

/// A syndicate as the Standing page lists it.
#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct SyndicateRow {
    #[serde(flatten)]
    pub core: SyndicateCore,
    /// How many offerings it has.
    pub offers: usize,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct SyndicateCore {
    pub tag: String,
    pub name: String,
    pub icon: Option<String>,
    pub colour: Option<String>,
    /// "faction", "nightwave" or "other".
    pub kind: &'static str,
    /// The account's standing there has been read.
    pub known: bool,
    /// Ranked in steps (Kahl's Garrison, Nightcap): no standing bar.
    pub steps: bool,
    pub standing: i64,
    pub title: i64,
    pub rank_name: String,
    pub rank_icon: Option<String>,
    pub top_rank: Option<i64>,
    pub progress: i64,
    pub size: i64,
    pub at_cap: bool,
    pub full: bool,
    pub ready: Readiness,
    pub next: Option<NextRank>,
    pub about: Option<About>,
    pub pool: Option<String>,
    pub medallions: Medallions,
    pub allies: Vec<Ally>,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct NextRank {
    pub level: i64,
    pub name: String,
    pub credits: i64,
    /// Credits held; null when no inventory has been read.
    pub credits_held: Option<i64>,
    pub items: Vec<RankCost>,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct RankCost {
    pub name: String,
    pub count: i64,
    pub have: i64,
    /// `have` was read from an inventory or set by hand; else it is only assumed to be 0.
    pub known: bool,
    pub image: Option<String>,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct Medallions {
    /// The standing the held medallions are worth.
    pub standing: i64,
    pub items: Vec<Medallion>,
    pub capped: bool,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct Medallion {
    pub name: String,
    pub count: i64,
    pub each: i64,
    pub image: Option<String>,
}

#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct Ally {
    pub tag: String,
    pub share: f64,
    pub name: String,
}

/// `shown` is a syndicate that is listed even when it otherwise would not be: the current
/// Nightwave season on the Standing page, the one whose details are asked for in `detail`.
pub fn summary(view: &View, mastery_rank: Option<i64>, shown: Option<&str>) -> StandingView {
    let cat = &view.cat;
    let merged = merged(view);
    let held = |uid: &str| held(view, uid);
    let cap = mastery_rank.map(daily_cap);

    let mut rows = Vec::new();
    for s in cat.syndicates.list.values() {
        let mine = merged.syndicates.get(&s.tag).copied();
        let wanted = shown.is_some_and(|t| t == s.tag);
        match s.kind {
            Kind::Nightwave if !wanted => continue,
            // Events come and go: show one only while the account has standing there.
            Kind::Other if s.tag == "EventSyndicate" && mine.is_none() && !wanted => continue,
            _ => {}
        }
        rows.push(syndicate_row(view, s, mine, &held));
    }

    // One row per daily pool, named after the syndicates in it.
    let mut pools: IndexMap<String, Vec<String>> = IndexMap::new();
    for s in cat.syndicates.list.values().filter(|s| s.kind != Kind::Nightwave) {
        if let Some(pool) = &s.pool {
            pools.entry(pool.clone()).or_default().push(s.name.clone());
        }
    }
    let pool_rows: Vec<Pool> = pools
        .iter()
        .map(|(pool, names)| {
            let read = merged.daily.as_ref().and_then(|(d, t)| d.get(pool).map(|v| (*v, *t)));
            let (left, fresh) = match read {
                Some((v, t)) => left_today(v, t, cap),
                None => (cap, false),
            };
            let name = if pool == "DailyAffiliation" { "Faction syndicates".to_string() } else { names.join(", ") };
            Pool { key: pool.clone(), name, left, cap: cap.map(|c| c.max(left.unwrap_or(0))), read: fresh }
        })
        .collect();
    let focus_cap = mastery_rank.map(daily_focus_cap);
    let focus = merged.focus.map_or((focus_cap, false), |(v, t)| left_today(v, t, focus_cap));
    StandingView {
        syndicates: rows,
        pools: pool_rows,
        focus: Allowance { left: focus.0, cap: focus_cap.map(|c| c.max(focus.0.unwrap_or(0))), read: focus.1 },
        mastery_rank,
        cap,
        reset: clock::iso(clock::next_daily_reset(now())),
        as_of: merged.as_of.map(|(t, _)| t),
        source: merged.as_of.map(|(_, s)| s),
        universal: held(UNIVERSAL_MEDALLION),
        loaded: !cat.syndicates.list.is_empty(),
        account: None,
    }
}

fn syndicate_row(view: &View, s: &Syndicate, mine: Option<Affiliation>, held: &dyn Fn(&str) -> i64) -> SyndicateRow {
    let cat = &view.cat;
    let a = mine.unwrap_or_default();
    let p = progress(s, a);
    let rank = s.rank(a.title);
    let next = s.rank(a.title + 1).filter(|_| a.title >= 0).map(|r| NextRank {
        level: r.level,
        name: r.name.clone(),
        credits: r.credits,
        credits_held: view.inv.as_ref().and_then(|i| i.currencies.credits),
        items: r
            .items
            .iter()
            .map(|(uid, n)| {
                let name = cat.name_of(uid);
                let known = view.inv.is_some() || view.hand_counted(uid);
                RankCost { image: cat.art_by_name(&name), name, count: *n, have: held(uid), known }
            })
            .collect(),
    });
    let medal_items: Vec<Medallion> = s
        .medallions
        .iter()
        .filter(|(uid, _)| uid != UNIVERSAL_MEDALLION)
        .filter_map(|(uid, each)| {
            let n = held(uid);
            (n > 0).then(|| {
                let name = cat.name_of(uid);
                Medallion { image: cat.art_by_name(&name), name, count: n, each: *each }
            })
        })
        .collect();
    let medal_standing: i64 = medal_items.iter().map(|m| m.count * m.each).sum();
    let names = &cat.syndicates.list;
    SyndicateRow {
        core: SyndicateCore {
            tag: s.tag.clone(),
            name: s.name.clone(),
            icon: s.icon.clone(),
            colour: s.colour.clone(),
            kind: match s.kind {
                Kind::Faction => "faction",
                Kind::Nightwave => "nightwave",
                Kind::Other => "other",
            },
            known: mine.is_some(),
            steps: s.counts_steps(),
            standing: a.standing,
            title: a.title,
            rank_name: rank.map_or_else(
                || if a.title == 0 { "Neutral".to_string() } else { format!("Rank {}", a.title) },
                |r| r.name.clone(),
            ),
            rank_icon: rank.and_then(|r| r.icon.clone()),
            top_rank: s.ranks.iter().map(|r| r.level).max(),
            progress: p.value,
            size: p.size,
            at_cap: p.at_cap,
            full: p.full,
            ready: readiness(p.at_cap, next.as_ref()),
            next,
            about: about(s),
            pool: s.pool.clone(),
            medallions: Medallions { standing: medal_standing, items: medal_items, capped: s.medallions_capped },
            allies: s
                .allies
                .iter()
                .map(|(tag, share)| Ally {
                    tag: tag.clone(),
                    share: *share,
                    name: names.get(tag).map_or(tag.as_str(), |o| o.name.as_str()).to_string(),
                })
                .collect(),
        },
        offers: s.offers.len(),
    }
}

/// One syndicate with its offerings, the ones the account can buy priced in platinum per 1,000
/// standing. Prices of those are asked for; the page polls while they arrive.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct SyndicateDetail {
    #[serde(flatten)]
    pub core: SyndicateCore,
    pub offers: Vec<OfferRow>,
    /// Prices still being fetched.
    pub pricing: usize,
    pub ranks: Vec<RankRow>,
    pub pools: Vec<Pool>,
    /// Whether its next rank is on the farming board; null when it cannot go there.
    #[serde(rename = "onBoard")]
    pub on_board: Option<bool>,
}

#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct OfferRow {
    pub uid: String,
    pub name: String,
    pub image: Option<String>,
    pub standing: i64,
    pub level: i64,
    /// The account's rank allows it.
    pub available: bool,
    pub slug: Option<String>,
    pub price: Option<i64>,
    /// Platinum per 1,000 standing.
    pub per_k: Option<f64>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct RankRow {
    pub level: i64,
    pub name: String,
    pub icon: Option<String>,
    pub min: i64,
    pub max: i64,
}

pub fn detail(view: &View, tag: &str, mastery_rank: Option<i64>) -> Option<SyndicateDetail> {
    let s = view.cat.syndicates.list.get(tag)?;
    let summary = summary(view, mastery_rank, Some(tag));
    let row = summary.syndicates.into_iter().find(|r| r.core.tag == tag)?;
    let title = row.core.title;
    let mut waiting = 0;
    let mut offers: Vec<(f64, OfferRow)> = s
        .offers
        .iter()
        .map(|o| {
            let slug = view.market.slug_for(Some(&o.uid), None, None);
            let available = o.level <= title;
            // Every tradable offering is priced, those of higher ranks too: they show what a
            // rank-up is worth. An item nobody sells has a price entry without a sell order, which
            // is an answer too.
            let entry = slug.as_deref().and_then(|sl| view.market.price(Some(sl), true));
            if slug.is_some() && entry.is_none() {
                waiting += 1;
            }
            let price = entry.and_then(|p| p.sell);
            let per_k = price.filter(|_| o.standing > 0).map(|p| p as f64 * 1000.0 / o.standing as f64);
            let name = slug.as_deref().and_then(|sl| view.market.name(sl)).unwrap_or_else(|| view.cat.name_of(&o.uid));
            let image = view.market.image(slug.as_deref()).or_else(|| view.image_for(&o.uid));
            // Buyable now first, then the rest; within each, the most platinum per standing.
            let key = per_k.unwrap_or(-1.0) + if available { 1e9 } else { 0.0 };
            (
                key,
                OfferRow {
                    uid: o.uid.clone(),
                    name,
                    image,
                    standing: o.standing,
                    level: o.level,
                    available,
                    slug,
                    price,
                    per_k: per_k.map(|v| crate::difflib::py_round(v, 2)),
                },
            )
        })
        .collect();
    offers.sort_by(|a, b| b.0.total_cmp(&a.0));
    Some(SyndicateDetail {
        core: row.core,
        offers: offers.into_iter().map(|(_, v)| v).collect(),
        pricing: waiting,
        ranks: s
            .ranks
            .iter()
            .map(|r| RankRow { level: r.level, name: r.name.clone(), icon: r.icon.clone(), min: r.min, max: r.max })
            .collect(),
        pools: summary.pools,
        on_board: climb(view, tag).map(|_| view.manual.has_task(&crate::tasks::syndicate_uid(tag))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A syndicate as the export describes Steel Meridian, shortened.
    fn export() -> Value {
        json!({
            "SteelMeridianSyndicate": {
                "name": "/Lotus/Language/Syndicates/SteelMeridianName", "dailyLimitBin": "STANDING_LIMIT_BIN_NORMAL",
                "icon": "/Lotus/Interface/Icons/Syndicates/FactionSigilRebels.png", "colour": {"value": "0x00F39579"},
                "alignments": {"PerrinSyndicate": -1, "RedVeilSyndicate": 0.5},
                "medallionsCappedByDailyLimit": false,
                "medallions": [{"itemType": "/Lotus/Types/Items/SyndicateDogTags/SteelMeridianDogTag", "standing": 500},
                               {"itemType": UNIVERSAL_MEDALLION, "standing": 1000}],
                "favours": [{"storeItem": "/Lotus/StoreItems/Upgrades/Mods/Syndicate/Augment", "standingCost": 25000, "requiredLevel": 5}],
                "titles": [
                    {"level": 5, "name": "/T5", "minStanding": 240000, "maxStanding": 372000,
                     "sacrifice": {"items": [{"ItemCount": 3, "ItemType": "/Lotus/Types/Items/MiscItems/SchismKey"}], "credits": 500000}},
                    {"level": 4, "name": "/T4", "minStanding": 141000, "maxStanding": 240000},
                    {"level": 3, "name": "/T3", "minStanding": 71000, "maxStanding": 141000},
                    {"level": 2, "name": "/T2", "minStanding": 27000, "maxStanding": 71000},
                    {"level": 1, "name": "/T1", "minStanding": 5000, "maxStanding": 27000},
                    {"level": -1, "name": "/TN1", "minStanding": -27000, "maxStanding": -5000},
                    {"level": -2, "name": "/TN2", "minStanding": -71000, "maxStanding": -27000}]},
            "CetusSyndicate": {"name": "/Ostron", "dailyLimitBin": "STANDING_LIMIT_BIN_CETUS",
                "titles": [{"level": 1, "name": "/O1", "minStanding": 5000, "maxStanding": 27000}]},
            "KahlSyndicate": {"name": "/Kahl", "dailyLimitBin": "STANDING_LIMIT_BIN_KAHL",
                "titles": [{"level": 5, "minStanding": 4, "maxStanding": 5}, {"level": 1, "minStanding": 0, "maxStanding": 1}]},
            "RadioLegionIntermission16Syndicate": {"name": "/NW", "dailyLimitBin": "STANDING_LIMIT_BIN_NONE"},
        })
    }

    fn dict() -> Value {
        json!({"/Lotus/Language/Syndicates/SteelMeridianName": "Steel Meridian", "/T5": "General", "/T1": "Brave",
               "/TN2": "Enemy", "/Ostron": "Ostron", "/O1": "OFFWORLDER", "/Kahl": "Garrison", "/NW": "Nightwave"})
    }

    #[test]
    fn the_export_is_read_with_its_names() {
        let s = build(&export(), &dict());
        let tags: Vec<&str> = s.list.keys().map(String::as_str).collect();
        assert_eq!(
            tags,
            ["SteelMeridianSyndicate", "CetusSyndicate", "KahlSyndicate", "RadioLegionIntermission16Syndicate"]
        );
        let sm = &s.list["SteelMeridianSyndicate"];
        assert_eq!(
            (sm.name.as_str(), sm.kind.clone(), sm.pool.as_deref()),
            ("Steel Meridian", Kind::Faction, Some("DailyAffiliation"))
        );
        assert_eq!(sm.colour.as_deref(), Some("#f39579"));
        assert_eq!(sm.ranks.first().map(|r| r.level), Some(-2));
        assert_eq!(sm.rank(5).map(|r| (r.name.as_str(), r.credits, r.items.len())), Some(("General", 500_000, 1)));
        assert_eq!(sm.offers[0].uid, "/Lotus/Upgrades/Mods/Syndicate/Augment");
        assert_eq!(s.list["CetusSyndicate"].rank(1).unwrap().name, "Offworlder", "capitals are tidied");
        assert!(s.list["KahlSyndicate"].counts_steps());
        assert_eq!(s.list["RadioLegionIntermission16Syndicate"].kind, Kind::Nightwave);
    }

    #[test]
    fn pools_are_named_like_the_profile_names_them() {
        // Every bin of the export against the 14 pools a profile has.
        let pairs = [
            ("NORMAL", "DailyAffiliation"),
            ("PVP", "DailyAffiliationPvp"),
            ("LIBRARY", "DailyAffiliationLibrary"),
            ("CETUS", "DailyAffiliationCetus"),
            ("QUILLS", "DailyAffiliationQuills"),
            ("SOLARIS", "DailyAffiliationSolaris"),
            ("VENTKIDS", "DailyAffiliationVentkids"),
            ("VOX", "DailyAffiliationVox"),
            ("ENTRATI", "DailyAffiliationEntrati"),
            ("NECRALOID", "DailyAffiliationNecraloid"),
            ("ZARIMAN", "DailyAffiliationZariman"),
            ("KAHL", "DailyAffiliationKahl"),
            ("CAVIA", "DailyAffiliationCavia"),
            ("HEX", "DailyAffiliationHex"),
        ];
        for (bin, pool) in pairs {
            assert_eq!(pool_name(&format!("STANDING_LIMIT_BIN_{bin}")).as_deref(), Some(pool));
        }
        assert_eq!(pool_name("STANDING_LIMIT_BIN_NONE"), None);
        assert_eq!(daily_cap(36), 34_000);
        assert_eq!(daily_cap(0), 16_000);
        assert_eq!(daily_focus_cap(36), 430_000);
    }

    #[test]
    fn progress_within_a_rank_like_the_game_shows_it() {
        let s = build(&export(), &dict());
        let sm = &s.list["SteelMeridianSyndicate"];
        let at = |standing, title| progress(sm, Affiliation { standing, title });
        // 289,873 at rank 5 is 49,873 of 132,000.
        assert_eq!(at(289_873, 5), Progress { value: 49_873, size: 132_000, at_cap: false, full: false });
        assert_eq!(at(372_000, 5), Progress { value: 132_000, size: 132_000, at_cap: false, full: true });
        assert_eq!(at(27_000, 1), Progress { value: 22_000, size: 22_000, at_cap: true, full: false });
        assert_eq!(at(1_000, 0), Progress { value: 1_000, size: 5_000, at_cap: false, full: false });
        assert_eq!(at(-71_000, -2), Progress { value: -44_000, size: 44_000, at_cap: false, full: false });
        // Kahl's Garrison and Nightcap count ranks in steps: no standing bar, no rank-up to buy.
        let kahl = &s.list["KahlSyndicate"];
        assert_eq!(
            progress(kahl, Affiliation { standing: 5, title: 5 }),
            Progress { value: 5, size: 5, at_cap: false, full: false }
        );
        assert_eq!(
            progress(kahl, Affiliation { standing: 0, title: 0 }),
            Progress { value: 0, size: 5, at_cap: false, full: false }
        );
    }

    #[test]
    fn a_rank_up_is_ready_only_with_standing_items_and_credits() {
        let next = |items: &[(i64, i64, bool)], credits_held| NextRank {
            level: 1,
            name: "R1".into(),
            credits: 1_000,
            credits_held,
            items: items
                .iter()
                .map(|&(have, count, known)| RankCost { name: "I".into(), count, have, known, image: None })
                .collect(),
        };
        let of = |cap, items: &[(i64, i64, bool)], credits| readiness(cap, Some(&next(items, credits)));
        let rich = Some(5_000);
        assert_eq!(of(true, &[(3, 3, true), (9, 1, true)], rich), Readiness::Ready);
        assert_eq!(of(true, &[(3, 3, true), (0, 1, true)], rich), Readiness::StandingOnly);
        assert_eq!(of(true, &[(3, 3, true)], Some(999)), Readiness::StandingOnly, "credits count too");
        assert_eq!(of(true, &[(0, 3, false)], None), Readiness::ItemsUnknown);
        assert_eq!(of(true, &[(0, 3, false), (1, 2, true)], None), Readiness::StandingOnly, "one is known short");
        assert_eq!(of(false, &[(3, 3, true)], rich), Readiness::ItemsOnly);
        assert_eq!(of(false, &[(2, 3, true)], rich), Readiness::Not);
        // The Ventkids' ranks take standing alone.
        assert_eq!(of(true, &[], None), Readiness::Ready);
        assert_eq!(of(false, &[], rich), Readiness::Not);
        assert_eq!(readiness(false, None), Readiness::Not, "the top rank");
    }

    #[test]
    fn every_listed_syndicate_says_who_it_is_and_where() {
        let mut ex = export();
        for tag in ORDER {
            ex[tag] = json!({"name": "/x"});
        }
        ex["NewSyndicate"] = json!({"name": "/x", "description": "/d"});
        ex["BareSyndicate"] = json!({"name": "/x"});
        let s = build(&ex, &json!({"/d": "Said by the game."}));
        for tag in ORDER.into_iter().chain(["RadioLegionIntermission16Syndicate"]) {
            let a = about(&s.list[tag]).unwrap_or_else(|| panic!("{tag} has no text"));
            assert!([&a.bio, &a.place, &a.unlock, &a.earn].iter().all(|t| !t.is_empty()), "{tag}");
        }
        let new = about(&s.list["NewSyndicate"]).unwrap();
        assert_eq!((new.bio.as_str(), new.place.as_str()), ("Said by the game.", ""));
        assert_eq!(about(&s.list["BareSyndicate"]), None);
    }

    #[test]
    fn the_event_syndicate_opens_without_standing_in_it() {
        let mut ex = export();
        ex["EventSyndicate"] = json!({"name": "/Ev", "dailyLimitBin": "STANDING_LIMIT_BIN_NONE"});
        let cat = crate::gamedata::Catalog { syndicates: build(&ex, &dict()), ..Default::default() };
        let view = View {
            cat: std::sync::Arc::new(cat),
            profile: None,
            inv: None,
            manual: std::sync::Arc::new(crate::accounts::Manual::default()),
            market: crate::market::Market::for_tests(),
            foundry: Default::default(),
        };
        let listed = |s: StandingView| s.syndicates.iter().any(|r| r.core.tag == "EventSyndicate");
        assert!(!listed(summary(&view, None, None)), "not on the page without standing");
        assert!(detail(&view, "EventSyndicate", None).is_some(), "but the search's hit opens");
    }

    #[test]
    fn the_newer_source_wins() {
        let aff = |standing, title| Affiliation { standing, title };
        let profile = Standing {
            syndicates: IndexMap::from([("A".into(), aff(10, 1)), ("B".into(), aff(20, 1))]),
            daily: IndexMap::from([("DailyAffiliation".into(), 16_000)]),
            daily_focus: Some(250_000),
        };
        let inventory = Standing {
            syndicates: IndexMap::from([("A".into(), aff(15, 1))]),
            daily: IndexMap::new(),
            daily_focus: None,
        };
        let m = merge(&[(&inventory, 200.0, "inventory"), (&profile, 100.0, "profile")]);
        assert_eq!(m.syndicates["A"], aff(15, 1));
        assert_eq!(m.syndicates["B"], aff(20, 1));
        assert_eq!(m.daily.map(|(d, t)| (d["DailyAffiliation"], t)), Some((16_000, 100.0)));
        assert_eq!(m.as_of, Some((200.0, "inventory")));
        // A pool read before today's reset is full again.
        assert_eq!(left_today(0, 0.0, Some(16_000)), (Some(16_000), false));
        assert_eq!(left_today(0, now(), Some(16_000)), (Some(0), true));
    }
}
