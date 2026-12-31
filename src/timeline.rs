//! How an account changes over time, for the History page: what it held each day, the relics it
//! opened and the trades it made.
//!
//! Two sources fill it. The app adds a day whenever it reads an inventory (at a login or a loading
//! screen, or from an imported file) or a profile. AlecaFrame's statistics export
//! (`alecaframeStatsExport.json`) fills in the days before that, and the trades. Both are kept
//! apart in the database, so an import can be repeated or removed without touching what the app
//! recorded itself; `merge` and `merge_trades` put them together. Trades made since come from the
//! game's log (`trade_log.rs`).
//!
//! A day is a UTC day, as in AlecaFrame's file: its trades per day only add up that way.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::sources::{Inventory, Profile};
use crate::{UserError, clock, eelog};

const AYA: &str = "/Lotus/Types/Items/MiscItems/SchismKey";
const VITUS: &str = "/Lotus/Types/Items/MiscItems/Elitium";
/// AlecaFrame's own name for platinum on either side of a trade.
const PLATINUM: &str = "/AF_Special/Platinum";
const DAY: f64 = 86400.0;

/// The UTC day a time falls on, counted from the epoch.
pub fn day_of(t: f64) -> i64 {
    (t / DAY).floor() as i64
}

/// What an account held on one day. `None`: not known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub day: i64,
    /// When the holdings were read; 0 when only the rank is known. A later read of a day wins.
    pub t: f64,
    pub platinum: Option<i64>,
    pub credits: Option<i64>,
    pub endo: Option<i64>,
    pub ducats: Option<i64>,
    pub aya: Option<i64>,
    pub vitus: Option<i64>,
    pub mastery_rank: Option<i64>,
    /// AlecaFrame's own account completion, in percent. The app has no figure like it.
    pub completion: Option<i64>,
    /// Relics opened that day.
    pub relics: Option<i64>,
}

impl Snapshot {
    pub fn of_inventory(inv: &Inventory) -> Snapshot {
        let t = inv.as_of().min(crate::now());
        let held = inv.currencies();
        // A stack that is not there is a zero only when the read had the other stacks.
        let stacks = inv.counts.keys().any(|k| k.starts_with("/Lotus/Types/Items/MiscItems/"));
        let stack = |uid: &str| inv.counts.get(uid).copied().or(stacks.then_some(0));
        Snapshot {
            day: day_of(t),
            t,
            platinum: held.platinum,
            credits: held.credits,
            endo: held.endo,
            ducats: held.ducats.or(stacks.then_some(0)),
            aya: stack(AYA),
            vitus: stack(VITUS),
            mastery_rank: inv.mastery_rank,
            ..Snapshot::default()
        }
    }

    pub fn of_profile(prof: &Profile) -> Snapshot {
        Snapshot { day: day_of(prof.fetched.min(crate::now())), mastery_rank: prof.mastery_rank, ..Snapshot::default() }
    }
}

/// An item on one side of a trade.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Traded {
    /// Empty for a trade read from the log, which only has names.
    pub uid: String,
    pub name: String,
    pub count: i64,
    /// A mod's, arcane's or riven's rank. `None` for what has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum TradeKind {
    /// Platinum came in.
    Sold,
    /// Platinum went out.
    Bought,
    /// Items for items.
    Swapped,
}

impl TradeKind {
    /// The kind of a trade and its platinum, which only ever stands on one side.
    pub fn of(earned: i64, paid: i64) -> (TradeKind, i64) {
        let kind = match (earned > 0, paid > 0) {
            (true, _) => TradeKind::Sold,
            (false, true) => TradeKind::Bought,
            (false, false) => TradeKind::Swapped,
        };
        (kind, earned.max(paid))
    }

    pub fn as_str(self) -> &'static str {
        match self {
            TradeKind::Sold => "sold",
            TradeKind::Bought => "bought",
            TradeKind::Swapped => "swapped",
        }
    }

    pub fn parse(s: &str) -> TradeKind {
        match s {
            "sold" => TradeKind::Sold,
            "bought" => TradeKind::Bought,
            _ => TradeKind::Swapped,
        }
    }
}

/// A trade. The platinum is in `platinum`, not among the items.
#[derive(Clone, Debug, PartialEq)]
pub struct Trade {
    pub t: f64,
    pub kind: TradeKind,
    pub partner: String,
    pub platinum: i64,
    pub given: Vec<Traded>,
    pub received: Vec<Traded>,
}

/// What an AlecaFrame statistics export holds.
#[derive(Debug, Default)]
pub struct Export {
    pub days: Vec<Snapshot>,
    pub trades: Vec<Trade>,
    /// When AlecaFrame last added to it.
    pub through: Option<f64>,
    /// AlecaFrame's name for the user, a hash. Tells the files of two accounts apart.
    pub user: Option<String>,
    /// Days and trades that could not be read.
    pub skipped: usize,
}

/// An import kept: which file filled an account's past, and when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Imported {
    pub at: f64,
    pub through: Option<f64>,
    pub user: Option<String>,
}

/// A whole number, however the file writes it; never below zero.
fn amount(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64)).filter(|n| *n >= 0)
}

fn time(v: &Value) -> Option<f64> {
    clock::parse_iso(v.as_str()?).filter(|t| t.is_finite() && *t > 0.0 && *t < crate::now() + 2.0 * DAY)
}

fn alecaframe_day(p: &Value) -> Option<Snapshot> {
    let t = time(&p["ts"])?;
    let of = |key: &str| amount(&p[key]);
    let day = Snapshot {
        day: day_of(t),
        t,
        platinum: of("plat"),
        credits: of("credits"),
        endo: of("endo"),
        ducats: of("ducats"),
        aya: of("aya"),
        vitus: of("vitus"),
        mastery_rank: of("mr"),
        completion: of("percentageCompletion"),
        relics: of("relicOpened"),
    };
    let blank = Snapshot { day: day.day, t, ..Snapshot::default() };
    (day != blank).then_some(day)
}

/// One side of a trade: its items, and the platinum among them.
fn alecaframe_side(v: &Value) -> Option<(Vec<Traded>, i64)> {
    let mut platinum = 0;
    let mut items = Vec::new();
    for i in v.as_array()? {
        let uid = i["name"].as_str()?;
        let count = amount(&i["cnt"]).unwrap_or(1);
        if uid == PLATINUM {
            platinum += count;
            continue;
        }
        let name = i["displayName"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(uid);
        items.push(Traded { uid: uid.to_string(), name: name.to_string(), count, rank: amount(&i["rank"]) });
    }
    Some((items, platinum))
}

fn alecaframe_trade(v: &Value) -> Option<Trade> {
    let t = time(&v["ts"])?;
    let (given, paid) = alecaframe_side(&v["tx"])?;
    let (received, earned) = alecaframe_side(&v["rx"])?;
    // What the sides hold decides, not the file's own number for the type.
    let (kind, platinum) = TradeKind::of(earned, paid);
    let partner = eelog::strip_glyphs(v["user"].as_str().unwrap_or_default());
    Some(Trade { t, kind, partner, platinum, given, received })
}

/// Reads AlecaFrame's statistics export.
pub fn read_alecaframe(data: &Value) -> anyhow::Result<Export> {
    let (Some(points), Some(trades)) = (data["generalDataPoints"].as_array(), data["trades"].as_array()) else {
        return Err(UserError::new(
            "This is not an AlecaFrame statistics export. Pick the file AlecaFrame saves as alecaframeStatsExport.json.",
        )
        .into());
    };
    let mut out = Export {
        days: points.iter().filter_map(alecaframe_day).collect(),
        trades: trades.iter().filter_map(alecaframe_trade).collect(),
        through: time(&data["lastUpdate"]),
        user: data["userHash"].as_str().filter(|h| !h.is_empty()).map(str::to_owned),
        skipped: 0,
    };
    if out.days.is_empty() && out.trades.is_empty() {
        return Err(UserError::new("This AlecaFrame export has no days and no trades in it.").into());
    }
    out.skipped = points.len() + trades.len() - out.days.len() - out.trades.len();
    out.days.sort_by_key(|d| d.day);
    out.trades.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(out)
}

/// One day as the page shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDay {
    /// The start of the UTC day, epoch seconds.
    pub t: f64,
    pub platinum: Option<i64>,
    pub credits: Option<i64>,
    pub endo: Option<i64>,
    pub ducats: Option<i64>,
    pub aya: Option<i64>,
    pub vitus: Option<i64>,
    pub mastery_rank: Option<i64>,
    pub completion: Option<i64>,
    pub relics: i64,
}

/// Puts the app's own days and the imported ones together, oldest first. `screens` are the times
/// of the reward screens the app read. Where both know a day the app's figure stands, and of the
/// relics the larger count: both counted the same ones, and either may have missed some.
pub fn merge(own: &[Snapshot], imported: &[Snapshot], screens: &[f64]) -> Vec<HistoryDay> {
    let mut opened: BTreeMap<i64, i64> = BTreeMap::new();
    for t in screens {
        *opened.entry(day_of(*t)).or_default() += 1;
    }
    let mut days: BTreeMap<i64, HistoryDay> = BTreeMap::new();
    // The app's own first: what is known already is never replaced.
    for s in own.iter().chain(imported) {
        let d = days.entry(s.day).or_default();
        d.platinum = d.platinum.or(s.platinum);
        d.credits = d.credits.or(s.credits);
        d.endo = d.endo.or(s.endo);
        d.ducats = d.ducats.or(s.ducats);
        d.aya = d.aya.or(s.aya);
        d.vitus = d.vitus.or(s.vitus);
        // Only ever gained, so the higher one is the later one.
        d.mastery_rank = d.mastery_rank.max(s.mastery_rank);
        d.completion = d.completion.or(s.completion);
        d.relics = d.relics.max(s.relics.unwrap_or(0));
    }
    for (day, n) in opened {
        let d = days.entry(day).or_default();
        d.relics = d.relics.max(n);
    }
    days.into_iter().map(|(day, d)| HistoryDay { t: day as f64 * DAY, ..d }).collect()
}

/// The app and AlecaFrame note the same trade up to this many seconds apart.
const SAME_TRADE: f64 = 120.0;

/// Puts the trades the app recorded and the imported ones together, newest first. One in both
/// counts once, as imported: that one knows every item's id. Two like trades with one player
/// minutes apart are two, so each imported one stands for one of the app's at most: the nearest.
pub fn merge_trades(own: Vec<Trade>, imported: Vec<Trade>) -> Vec<Trade> {
    let like = |a: &Trade, b: &Trade| {
        a.kind == b.kind && a.platinum == b.platinum && a.partner.eq_ignore_ascii_case(&b.partner)
    };
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (i, a) in own.iter().enumerate() {
        for (j, b) in imported.iter().enumerate() {
            let apart = (a.t - b.t).abs();
            if apart <= SAME_TRADE && like(a, b) {
                pairs.push((apart, i, j));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut known, mut taken) = (vec![false; own.len()], vec![false; imported.len()]);
    for (_, i, j) in pairs {
        if !known[i] && !taken[j] {
            (known[i], taken[j]) = (true, true);
        }
    }
    let mut all = imported;
    all.extend(own.into_iter().zip(known).filter(|(_, known)| !known).map(|(t, _)| t));
    all.sort_by(|a, b| b.t.total_cmp(&a.t));
    all
}

/// An item of a trade, with its picture.
#[derive(Clone, Debug, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TradedItem {
    pub uid: String,
    pub name: String,
    pub count: i64,
    pub rank: Option<i64>,
    pub image: Option<String>,
}

#[derive(Clone, Debug, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PastTrade {
    pub t: f64,
    pub kind: TradeKind,
    pub partner: String,
    pub platinum: i64,
    pub given: Vec<TradedItem>,
    pub received: Vec<TradedItem>,
}

/// The AlecaFrame import behind an account's past.
#[derive(Clone, Debug, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ImportedView {
    pub at: f64,
    /// When AlecaFrame last added to the file.
    pub through: Option<f64>,
    pub days: usize,
    pub trades: usize,
}

/// `/api/timeline`: the History page.
#[derive(Clone, Debug, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TimelineView {
    /// Oldest first.
    pub days: Vec<HistoryDay>,
    /// Newest first.
    pub trades: Vec<PastTrade>,
    pub imported: Option<ImportedView>,
    /// Days the app recorded itself.
    pub own: usize,
}

/// `/api/timeline/read`: what a file holds, before it is imported.
#[derive(Clone, Debug, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ExportPreview {
    /// The account it would be added to.
    pub account: String,
    pub days: usize,
    pub trades: usize,
    pub from: Option<f64>,
    pub until: Option<f64>,
    pub skipped: usize,
    /// Why it may not be this account's.
    pub warning: Option<String>,
    /// It replaces an earlier import.
    pub replaces: bool,
}

impl Export {
    /// The highest rank in the file.
    fn rank(&self) -> Option<i64> {
        self.days.iter().filter_map(|d| d.mastery_rank).max()
    }

    /// Why the file may be another account's, judged by the rank `known` of the one shown.
    pub fn doubt(&self, known: Option<i64>, name: &str) -> Option<String> {
        let (file, known) = (self.rank()?, known?);
        (file > known).then(|| {
            format!(
                "The file reaches mastery rank {file}, but {name} is rank {known} here. It may be another account's."
            )
        })
    }

    pub fn first(&self) -> Option<f64> {
        let day = self.days.first().map(|d| d.day as f64 * DAY);
        day.into_iter().chain(self.trades.first().map(|t| t.t)).min_by(f64::total_cmp)
    }

    pub fn last(&self) -> Option<f64> {
        let day = self.days.last().map(|d| d.day as f64 * DAY);
        day.into_iter().chain(self.trades.last().map(|t| t.t)).max_by(f64::total_cmp)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// A made-up export in the shape AlecaFrame writes (seen 2026-12-31).
    pub(crate) fn export() -> Value {
        let item = |name: &str, shown: &str, cnt: i64, rank: i64| json!({"name": name, "displayName": shown, "cnt": cnt, "rank": rank, "picture": "https://example.invalid/a.png"});
        let plat = |n: i64| item("/AF_Special/Platinum", "Platinum", n, -1);
        json!({
            "generalDataPoints": [
                {"ts": "2026-01-01T00:00:00.000Z", "plat": 100, "credits": 5000, "endo": 300, "ducats": 45, "aya": 1,
                 "vitus": null, "relicOpened": 2, "trades": 1, "mr": 8, "percentageCompletion": 12},
                {"ts": "2026-01-03T00:00:00.000Z", "plat": 125, "credits": 6000, "endo": 200, "ducats": 45, "aya": 1,
                 "vitus": 3, "relicOpened": 0, "trades": 2, "mr": 9, "percentageCompletion": 13, "platGain": 25},
                {"ts": "not a time", "plat": 1}
            ],
            "trades": [
                {"ts": "2026-01-01T10:00:00.500Z", "tx": [item("/Lotus/A", "Example Prime Set", 1, -1)], "rx": [plat(40)],
                 "user": "Buyer\u{e000}", "type": 0, "totalPlat": 40},
                {"ts": "2026-01-03T10:00:00.000Z", "tx": [plat(15)], "rx": [item("/Lotus/B", "Example Mod", 2, 3)],
                 "user": "Seller", "type": 1, "totalPlat": 15},
                {"ts": "2026-01-03T11:00:00.000Z", "tx": [item("/Lotus/A", "A", 1, -1)], "rx": [item("/Lotus/B", "B", 1, 0)],
                 "user": "Swapper", "type": 2, "totalPlat": 0}
            ],
            "lastUpdate": "2026-01-03T12:00:00.1234567Z",
            "userHash": "abc", "publicParts": 0, "usernameWhenPublic": null
        })
    }

    #[test]
    fn an_alecaframe_export_reads() {
        let e = read_alecaframe(&export()).unwrap();
        assert_eq!((e.days.len(), e.trades.len(), e.skipped), (2, 3, 1));
        assert_eq!((e.days[0].platinum, e.days[0].vitus, e.days[0].relics), (Some(100), None, Some(2)));
        assert_eq!(e.days[1].mastery_rank, Some(9));
        let kinds: Vec<_> = e.trades.iter().map(|t| (t.kind, t.platinum)).collect();
        assert_eq!(kinds, [(TradeKind::Sold, 40), (TradeKind::Bought, 15), (TradeKind::Swapped, 0)]);
        // The platinum is no item, the platform glyph no part of the name, and -1 no rank.
        assert!(e.trades[0].received.is_empty());
        assert_eq!((e.trades[0].partner.as_str(), e.trades[0].given[0].rank), ("Buyer", None));
        assert_eq!((e.trades[1].received[0].count, e.trades[1].received[0].rank), (2, Some(3)));
        assert_eq!(e.first().map(clock::iso).as_deref(), Some("2026-01-01T00:00:00Z"));
        assert_eq!(e.last().map(clock::iso).as_deref(), Some("2026-01-03T11:00:00Z"));
    }

    #[test]
    fn other_files_are_refused() {
        assert!(read_alecaframe(&json!({"MiscItems": []})).is_err());
        assert!(read_alecaframe(&json!([1, 2])).is_err());
        assert!(read_alecaframe(&json!({"generalDataPoints": [], "trades": []})).is_err());
    }

    #[test]
    fn a_file_with_a_higher_rank_is_doubted() {
        let e = read_alecaframe(&export()).unwrap();
        assert!(e.doubt(Some(7), "Tenno").is_some());
        assert_eq!(e.doubt(Some(9), "Tenno"), None);
        assert_eq!(e.doubt(None, "Tenno"), None);
    }

    #[test]
    fn the_apps_own_figures_stand_over_imported_ones() {
        let at = |day: i64| Snapshot { day, ..Snapshot::default() };
        let own = [Snapshot { platinum: Some(50), mastery_rank: Some(9), ..at(10) }];
        let imported = [
            Snapshot { platinum: Some(20), relics: Some(4), ..at(9) },
            Snapshot { platinum: Some(40), endo: Some(7), mastery_rank: Some(8), relics: Some(1), ..at(10) },
        ];
        let days = merge(&own, &imported, &[10.5 * DAY, 10.6 * DAY, 12.1 * DAY]);
        assert_eq!(days.iter().map(|d| day_of(d.t)).collect::<Vec<_>>(), [9, 10, 12]);
        assert_eq!((days[1].platinum, days[1].endo, days[1].mastery_rank), (Some(50), Some(7), Some(9)));
        assert_eq!(days.iter().map(|d| d.relics).collect::<Vec<_>>(), [4, 2, 1], "the same relics count once");
        assert_eq!(days[2].platinum, None);
    }

    #[test]
    fn a_trade_in_both_counts_once() {
        let trade = |t: f64, partner: &str, platinum: i64, uid: &str| Trade {
            t,
            kind: TradeKind::Sold,
            partner: partner.into(),
            platinum,
            given: vec![Traded { uid: uid.into(), name: "A".into(), count: 1, rank: None }],
            received: Vec::new(),
        };
        let own = vec![
            trade(1000.0, "Buyer", 10, ""),
            trade(1070.0, "Buyer", 10, ""), // a second like it
            trade(1005.0, "Buyer", 20, ""), // another price
            trade(5000.0, "Buyer", 10, ""), // much later
        ];
        let imported = vec![trade(1071.0, "buyer", 10, "/a"), trade(10.0, "Buyer", 10, "/a")];
        let all: Vec<_> = merge_trades(own, imported).into_iter().map(|t| (t.t, t.given[0].uid.clone())).collect();
        let at = |t: f64, uid: &str| (t, uid.to_string());
        assert_eq!(all, [at(5000.0, ""), at(1071.0, "/a"), at(1005.0, ""), at(1000.0, ""), at(10.0, "/a")]);
    }

    #[test]
    fn a_missing_stack_is_zero_only_when_the_stacks_were_read() {
        let mut inv = Inventory { imported: 5.0 * DAY + 1.0, ..Inventory::default() };
        inv.currencies.platinum = Some(7);
        let s = Snapshot::of_inventory(&inv);
        assert_eq!((s.day, s.platinum, s.ducats, s.aya), (5, Some(7), None, None));
        inv.counts.insert(AYA.into(), 3);
        let s = Snapshot::of_inventory(&inv);
        assert_eq!((s.ducats, s.aya, s.vitus), (Some(0), Some(3), Some(0)));
    }
}
