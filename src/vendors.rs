//! Who sells a mod or an arcane: what the drop tables leave out.
//!
//! Syndicate offerings come from the game data the app loads anyway. The other shops
//! (Arbitration Honors, Chipper, Nightwave...) are not in that data, so `data/mod_vendors.json`
//! lists them by the item's uid; it was made from warframe-public-export-plus 0.6.16
//! `ExportVendors.json` (MIT), without the shops of past events. Baro Ki'Teer, the login rewards and the Halls
//! of Ascension are in no export: those follow the wiki.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::standing;
use crate::tasks::grouped;
use crate::views::View;

/// One place that gives a mod or an arcane for something other than luck.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct VendorSource {
    /// "Cephalon Suda, rank Genius".
    pub from: String,
    /// "25,000 standing"; null when it is not known.
    pub cost: Option<String>,
    /// "Not always in stock".
    pub note: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    from: String,
    cost: String,
    rotates: bool,
}

static LISTED: LazyLock<HashMap<String, Vec<Listed>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/mod_vendors.json")).expect("the bundled list of vendors is valid")
});

/// The Primed mods that are login rewards, not Baro's (wiki.warframe.com/w/Primed_Mods).
const TRIBUTE: [&str; 4] = ["Primed Fury", "Primed Shred", "Primed Sure Footed", "Primed Vigor"];

/// Who gives the mod or arcane `uid`, called `name`, the cheapest syndicate rank first.
pub fn sources(view: &View, uid: &str, name: &str) -> Vec<VendorSource> {
    let mut offers: Vec<(i64, VendorSource)> = Vec::new();
    for s in view.cat.syndicates.list.values().filter(|s| s.kind != standing::Kind::Nightwave) {
        for o in s.offers.iter().filter(|o| o.uid == uid) {
            let rank = s.ranks.iter().find(|r| r.level == o.level).map(|r| format!(", rank {}", r.name));
            let from = format!("{}{}", s.name, rank.unwrap_or_default());
            let cost = (o.standing > 0).then(|| format!("{} standing", grouped(o.standing)));
            offers.push((o.level, VendorSource { from, cost, note: None }));
        }
    }
    offers.sort_by_key(|(level, _)| *level);
    let mut out: Vec<VendorSource> = offers.into_iter().map(|(_, s)| s).collect();
    out.extend(LISTED.get(uid).into_iter().flatten().map(|l| VendorSource {
        from: l.from.clone(),
        cost: Some(l.cost.clone()).filter(|c| !c.is_empty()),
        note: l.rotates.then(|| "Not always in stock".to_string()),
    }));
    let one = |from: &str, cost: Option<&str>, note: &str| VendorSource {
        from: from.to_string(),
        cost: cost.map(str::to_owned),
        note: Some(note.to_string()),
    };
    if TRIBUTE.contains(&name) {
        out.push(one("Daily Tribute", None, "A choice on login days 200, 400, 600 and 900"));
    } else if name.starts_with("Primed ") && out.is_empty() {
        out.push(one(
            "Baro Ki'Teer",
            Some("Ducats and credits"),
            "Most Primed mods are his; he visits a relay every two weeks",
        ));
    } else if uid.contains("/OrokinChallenge/") {
        out.push(one("Halls of Ascension, Lua", None, "Complete one of the seven tests"));
    }
    out
}
