//! Mod builds to work towards: which mods and arcanes a build takes, which of them the account
//! holds, and where the missing ones come from.
//!
//! A build comes from its page on overframe.gg, as the player copies it out of their own browser
//! (`read`). The app never opens the site itself: it has no public interface, and it turns
//! programs away (HTTP 403, checked 2026-12-30). What is pasted is only
//! searched for names the game data knows, so a copied page in any layout, or a plain list of
//! names typed in, reads the same.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::drops::Drop;
use crate::tasks::{self, Kind};
use crate::vendors::{self, VendorSource};
use crate::views::View;

/// A mod or an arcane of a build.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Upgrade {
    pub uid: String,
    /// The rank the build has it at; null for its top rank.
    #[serde(default)]
    pub rank: Option<i64>,
}

/// The ability a build puts on its Warframe through Helminth.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Subsumed {
    /// The game's unique name of the ability.
    pub ability: String,
    /// The ability it takes the place of, 0 to 3; null when the page does not say.
    #[serde(default)]
    pub replaces: Option<i64>,
}

/// A build as it is kept.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Build {
    pub id: String,
    pub name: String,
    /// Its page.
    #[serde(default)]
    pub url: Option<String>,
    /// The equipment it is for.
    #[serde(default)]
    pub item: Option<String>,
    #[serde(default)]
    pub upgrades: Vec<Upgrade>,
    /// Kept, but not read from a page yet.
    #[serde(default)]
    pub subsumed: Option<Subsumed>,
    /// When it was added, epoch seconds.
    #[serde(default)]
    pub added: f64,
}

/// More than any build takes: a paste with more than this is no build.
pub const MAX_UPGRADES: usize = 40;
pub const MAX_BUILDS: usize = 200;
const MAX_NAME: usize = 120;

// ------------------------------------------------------------------ what a build takes

/// The equipment a build is for.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct BuildItem {
    pub uid: String,
    pub name: String,
    pub image: Option<String>,
    /// Null without an inventory.
    pub owned: Option<bool>,
}

/// One mod or arcane of a build against what is held.
#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct BuildRow {
    pub uid: String,
    pub name: String,
    pub image: Option<String>,
    /// "mod" or "arcane".
    pub kind: &'static str,
    /// "Mod · Rare".
    pub sub: String,
    /// The rank the build has it at, as far as is known; else its top rank.
    pub rank: Option<i64>,
    /// "have", "rank" (held, at a lower rank than the build's) or "missing".
    pub state: &'static str,
    /// Copies held and needed; ranked arcanes count as what they were fused from.
    pub have: i64,
    pub need: i64,
    /// The highest rank held.
    pub held_rank: Option<i64>,
    pub on_board: bool,
    /// Shops and rewards that give it for certain.
    pub vendors: Vec<VendorSource>,
    /// Likeliest first; the drawer has the rest.
    pub drops: Vec<Drop>,
    pub more_drops: usize,
}

#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct BuildView {
    pub id: String,
    pub name: String,
    pub url: Option<String>,
    pub item: Option<BuildItem>,
    pub rows: Vec<BuildRow>,
    pub missing: usize,
    /// Of the missing ones, those not on the farming board.
    pub to_add: usize,
}

#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct Builds {
    pub builds: Vec<BuildView>,
    pub inventory_known: bool,
    /// Ranked copies are known; without them only unranked ones count.
    pub ranks_known: bool,
}

/// Percent of a roll, with an enemy's chance to drop anything counted in.
pub(crate) fn chance(d: &Drop) -> f64 {
    d.chance * d.enemy_drop_chance.map_or(1.0, |c| c / 100.0)
}

/// Drops listed on a build's page per mod.
const DROPS_SHOWN: usize = 3;

/// `None` for something this game data does not know as a mod or an arcane.
fn build_row(view: &View, u: &Upgrade) -> Option<BuildRow> {
    let t = tasks::thing(view, &u.uid).filter(|t| matches!(t.kind, Kind::Mod | Kind::Arcane))?;
    let rank = match (u.rank, t.top_rank) {
        (Some(r), Some(top)) => Some(r.clamp(0, top)),
        (r, top) => r.or(top),
    };
    let need = if t.kind == Kind::Arcane { tasks::arcane_copies(rank.unwrap_or(0)) } else { 1 };
    let held = tasks::held(view, &u.uid, t.kind);
    let held_rank = held.ranks.iter().flatten().max().copied();
    let state = if held.count < need {
        "missing"
    } else if t.kind == Kind::Mod && held.ranks.is_some() && held_rank.unwrap_or(0) < rank.unwrap_or(0) {
        "rank"
    } else {
        "have"
    };
    let mut drops: Vec<Drop> = view.cat.drops.for_name(&t.name, false).into_iter().cloned().collect();
    drops.sort_by(|a, b| chance(b).total_cmp(&chance(a)));
    let more_drops = drops.len().saturating_sub(DROPS_SHOWN);
    drops.truncate(DROPS_SHOWN);
    Some(BuildRow {
        vendors: vendors::sources(view, &u.uid, &t.name),
        uid: u.uid.clone(),
        name: t.name,
        image: t.image,
        kind: t.kind.name(),
        sub: t.sub,
        rank,
        state,
        have: held.count,
        need,
        held_rank,
        on_board: view.manual.has_task(&u.uid),
        drops,
        more_drops,
    })
}

fn build_view(view: &View, b: &Build) -> BuildView {
    let item = b.item.as_ref().and_then(|uid| {
        let it = view.cat.items.get(uid)?;
        Some(BuildItem {
            uid: uid.clone(),
            name: it.name.clone(),
            image: crate::gamedata::image_url(it.image.as_deref()),
            owned: view.owned(uid).map(|n| n > 0),
        })
    });
    let rows: Vec<BuildRow> = b.upgrades.iter().filter_map(|u| build_row(view, u)).collect();
    let missing = rows.iter().filter(|r| r.state == "missing").count();
    let to_add = rows.iter().filter(|r| r.state == "missing" && !r.on_board).count();
    BuildView { id: b.id.clone(), name: b.name.clone(), url: b.url.clone(), item, rows, missing, to_add }
}

/// The builds of the account shown, the newest first.
pub fn list(view: &View) -> Builds {
    Builds {
        builds: view.manual.builds.iter().rev().map(|b| build_view(view, b)).collect(),
        inventory_known: view.inv.is_some(),
        ranks_known: view.inv.as_ref().is_some_and(|i| i.upgrades.is_some()),
    }
}

/// What the farming board is to ask for so that `b` can be put together: each missing mod or
/// arcane, and how many copies.
pub fn wanted(view: &View, b: &Build) -> Vec<(String, i64)> {
    let rows = b.upgrades.iter().filter_map(|u| build_row(view, u));
    rows.filter(|r| r.state == "missing").map(|r| (r.uid, r.need)).collect()
}

// ------------------------------------------------------------------ reading a pasted build

/// What was pasted: the copied page as text, one name to a line, and its address when there is one.
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct PastedBuild {
    pub text: String,
    #[serde(default)]
    #[ts(optional)]
    pub url: Option<String>,
}

/// What reading a paste found, for the player to check before it is kept.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct BuildDraft {
    pub build: BuildView,
    pub upgrades: Vec<Upgrade>,
}

/// "Dante's Hawk-Tuah" and "dante-s-hawk-tuah" compare equal: letters and digits only.
fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// A line as names are compared: lower case, single spaces, one kind of apostrophe.
fn plain(line: &str) -> String {
    line.replace(['\u{2019}', '\u{2018}', '`'], "'").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The address of a build on overframe.gg, tidied: "https://overframe.gg/build/<number>/...";
/// `None` for any other address.
fn page(url: &str) -> Option<(String, Vec<String>)> {
    let rest = url.trim();
    let rest = rest.strip_prefix("https://").or_else(|| rest.strip_prefix("http://")).unwrap_or(rest);
    let rest = rest.strip_prefix("www.").unwrap_or(rest).strip_prefix("overframe.gg/build/")?;
    let path = rest.split(['?', '#']).next().unwrap_or("");
    let parts: Vec<String> = path.split('/').filter(|p| !p.is_empty()).map(str::to_owned).collect();
    let number = parts.first().is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
    let clean = path.chars().all(|c| c.is_alphanumeric() || "/-_%.".contains(c));
    (number && clean).then(|| (format!("https://overframe.gg/build/{}/", parts.join("/")), parts))
}

/// "dante-hawk-tuah" -> "Dante hawk tuah".
fn title(slug: &str) -> String {
    let words = slug.replace(['-', '_'], " ");
    let mut c = words.trim().chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// "Rank 5" -> 5; `None` for any other line. The export script and `pageLines` in the web part give
/// the rank of a mod or an arcane this way, below its name.
fn rank_line(line: &str) -> Option<i64> {
    let n = plain(line).strip_prefix("rank ")?.parse::<u8>().ok()?;
    Some(i64::from(n))
}

/// The build in what was pasted; an error says what to do instead.
pub fn read(view: &View, pasted: &PastedBuild) -> Result<BuildDraft, String> {
    let lines: Vec<&str> = pasted.text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let page = pasted.url.as_deref().and_then(page).or_else(|| lines.iter().find_map(|l| page(l)));

    let names = tasks::upgrade_names(view);
    let mut seen = HashSet::new();
    let mut upgrades: Vec<Upgrade> = Vec::new();
    // Set while the last name read can still take a rank.
    let mut unranked = false;
    for l in &lines {
        if let Some(uid) = names.get(&plain(l)) {
            if seen.insert(uid.to_string()) {
                unranked = true;
                upgrades.push(Upgrade { uid: uid.to_string(), rank: None });
            } else if upgrades.last().is_some_and(|u| u.uid != *uid) {
                unranked = false; // an earlier one named again: what follows is not about the last
            }
        } else if let (true, Some(rank), Some(u)) = (unranked, rank_line(l), upgrades.last_mut()) {
            u.rank = Some(rank);
            unranked = false;
        }
    }
    if upgrades.is_empty() {
        let only_address = page.is_some() && lines.len() <= 1;
        return Err(if only_address {
            "That is only the build's address. Open it in your browser, select the whole page with Ctrl+A, copy it with Ctrl+C and paste it here."
        } else {
            "No mods or arcanes found in that. Copy the whole build page (Ctrl+A, then Ctrl+C), or type one name per line."
        }
        .to_string());
    }
    if upgrades.len() > MAX_UPGRADES {
        return Err(format!(
            "That names {} mods and arcanes, more than one build takes. Copy the page of a single build.",
            upgrades.len()
        ));
    }

    // The address names the equipment; without one, the first equipment named does.
    let slug = page.as_ref().and_then(|(_, p)| p.get(1)).map(|s| squash(s));
    let by_name: HashMap<String, &str> =
        view.cat.items.values().map(|it| (squash(&it.name), it.uid.as_str())).collect();
    let item = slug
        .and_then(|s| by_name.get(&s))
        .or_else(|| lines.iter().find_map(|l| by_name.get(&squash(l))))
        .map(|u| u.to_string());
    let name = page
        .as_ref()
        .and_then(|(_, p)| p.get(2))
        .map(|s| title(s))
        .or_else(|| item.as_ref().map(|u| format!("{} build", view.cat.name_of(u))))
        .unwrap_or_else(|| "New build".to_string());
    let build = Build { name, url: page.map(|(u, _)| u), item, upgrades, ..Build::default() };
    Ok(BuildDraft { build: build_view(view, &build), upgrades: build.upgrades })
}

/// A build to keep, as the page sends it.
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SaveBuild {
    pub name: String,
    pub url: Option<String>,
    pub item: Option<String>,
    pub upgrades: Vec<Upgrade>,
    /// Put what is missing on the farming board.
    pub farm: bool,
}

/// `save` as it is kept, or what is wrong with it.
pub fn checked(view: &View, save: SaveBuild, now: f64) -> Result<Build, String> {
    let mut seen = HashSet::new();
    let upgrades: Vec<Upgrade> = save
        .upgrades
        .into_iter()
        .filter(|u| build_row(view, u).is_some() && seen.insert(u.uid.clone()))
        .take(MAX_UPGRADES)
        .collect();
    if upgrades.is_empty() {
        return Err("A build needs at least one mod or arcane.".to_string());
    }
    let name: String = save.name.trim().chars().take(MAX_NAME).collect();
    Ok(Build {
        id: format!("{:x}", (now * 1000.0) as u64),
        name: if name.is_empty() { "New build".to_string() } else { name },
        url: save.url.as_deref().and_then(page).map(|(u, _)| u),
        item: save.item.filter(|u| view.cat.items.contains_key(u)),
        upgrades,
        subsumed: None,
        added: now,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use indexmap::IndexMap;
    use serde_json::json;

    use super::*;
    use crate::accounts::{Manual, Task};
    use crate::gamedata;
    use crate::inventory::Entry;
    use crate::sources::Inventory;

    const DANTE: &str = "/Lotus/Dante";
    const FLOW: &str = "/Lotus/Upgrades/Mods/Warframe/Expert/AvatarPowerMaxModExpert";
    const FIBER: &str = "/Lotus/Upgrades/Mods/Warframe/AvatarArmourMod";
    const FLAWED: &str = "/Lotus/Upgrades/Mods/Warframe/Beginner/AvatarArmourModBeginner";
    const AUGMENT: &str = "/Lotus/Powersuits/Dante/Augment";
    const ENERGIZE: &str = "/Lotus/Upgrades/CosmeticEnhancers/Utility/EnergyOnKill";
    const HELL: &str = "/Lotus/Upgrades/Mods/Shotgun/HellMod";

    fn view(held: &[(&str, i64)], ranked: &[(&str, i64)], builds: Vec<Build>, tasks: &[(&str, i64)]) -> View {
        let mut cat = gamedata::build(&IndexMap::from([(
            "Warframes".to_string(),
            json!([{"uniqueName": DANTE, "name": "Dante", "masterable": true, "components": []}]),
        )]));
        let entry = |name: &str, kind: &'static str, rank: i64| Entry {
            name: Some(name.to_string()),
            icon: None,
            kind,
            result: None,
            rank: Some(rank),
            rarity: Some("Rare".into()),
            hidden: false,
        };
        cat.inventory = HashMap::from([
            (FLOW.to_string(), entry("Primed Flow", "Mods", 10)),
            (FIBER.to_string(), entry("Steel Fiber", "Mods", 10)),
            (FLAWED.to_string(), entry("Steel Fiber", "Mods", 3)),
            (AUGMENT.to_string(), entry("Noctua's Pact", "Mods", 3)),
            (HELL.to_string(), entry("Hell", "Mods", 5)),
            (ENERGIZE.to_string(), entry("Arcane Energize", "Arcanes", 5)),
        ]);
        let syndicate = json!({"CephalonSudaSyndicate": {"name": "/Suda", "dailyLimitBin": "STANDING_LIMIT_BIN_NORMAL",
            "titles": [{"level": 5, "name": "/Genius", "minStanding": 99000, "maxStanding": 132000}],
            "favours": [{"storeItem": "/Lotus/StoreItems/Powersuits/Dante/Augment", "standingCost": 25000, "requiredLevel": 5}]}});
        cat.syndicates = crate::standing::build(&syndicate, &json!({"/Suda": "Cephalon Suda", "/Genius": "Genius"}));
        let tables = json!({"modLocations": [{"modName": "Steel Fiber", "enemies": [
            {"enemyName": "Lancer", "enemyModDropChance": 3, "chance": 10},
            {"enemyName": "Bombard", "enemyModDropChance": 50, "chance": 10}]}]});
        cat.drops = crate::drops::Drops::from_tables(&[("modLocations", &tables)], 1);
        View {
            cat: Arc::new(cat),
            profile: None,
            inv: Some(Arc::new(Inventory {
                counts: held.iter().map(|(u, n)| (u.to_string(), *n)).collect(),
                upgrades: Some(ranked.iter().map(|(u, r)| (u.to_string(), vec![*r])).collect()),
                imported: 10.0,
                ..Inventory::default()
            })),
            manual: Arc::new(Manual {
                builds,
                tasks: tasks.iter().map(|(u, n)| Task { uid: u.to_string(), target: Some(*n), added: 1.0 }).collect(),
                ..Manual::default()
            }),
            market: crate::market::Market::for_tests(),
            foundry: HashSet::new(),
        }
    }

    fn build(uids: &[&str]) -> Build {
        let upgrades = uids.iter().map(|u| Upgrade { uid: u.to_string(), rank: None }).collect();
        Build { id: "1".into(), name: "Nuke".into(), upgrades, ..Build::default() }
    }

    fn paste(text: &str, url: Option<&str>) -> Result<BuildDraft, String> {
        read(&view(&[], &[], vec![], &[]), &PastedBuild { text: text.into(), url: url.map(str::to_owned) })
    }

    #[test]
    fn a_pasted_page_is_read_by_the_names_on_it() {
        let text = "Top Builds\nDante\nhttps://overframe.gg/build/853765/dante/dante-hawk-tuah/?x=1\nPrimed  Flow\n10\nNoctua\u{2019}s Pact\nprimed flow\nsteel fiber\nArcane Energize\nUse Hell for more damage.";
        let d = paste(text, None).unwrap();
        let uids: Vec<&str> = d.upgrades.iter().map(|u| u.uid.as_str()).collect();
        assert_eq!(uids, [FLOW, AUGMENT, FIBER, ENERGIZE], "each once, no Flawed copy, no word inside a sentence");
        assert_eq!(d.build.name, "Dante hawk tuah");
        assert_eq!(d.build.url.as_deref(), Some("https://overframe.gg/build/853765/dante/dante-hawk-tuah/"));
        assert_eq!(d.build.item.unwrap().uid, DANTE);
        // Ranks stand below the name, which a card says twice.
        let d = paste("Primed Flow\nPrimed Flow\n+275% Energy Max\nRank 8\nRank 3\nSteel Fiber\nPrimed Flow\nRank 2\nArcane Energize\nrank 3", None).unwrap();
        let ranks: Vec<_> = d.upgrades.iter().map(|u| (u.uid.as_str(), u.rank)).collect();
        assert_eq!(ranks, [(FLOW, Some(8)), (FIBER, None), (ENERGIZE, Some(3))]);
        assert_eq!(d.build.rows[2].need, tasks::arcane_copies(3), "an arcane takes the copies of its own rank");
        // A plain list, without an address.
        let d = paste("Steel Fiber", None).unwrap();
        assert_eq!((d.build.name.as_str(), d.build.url), ("New build", None));
    }

    #[test]
    fn a_paste_without_a_build_says_what_to_do() {
        assert!(
            paste("https://overframe.gg/build/853765/dante/", None).err().unwrap().contains("only the build's address")
        );
        assert!(paste("hello", None).err().unwrap().contains("No mods or arcanes"));
        assert!(page("https://overframe.gg.evil.example/build/1/x/").is_none());
        assert!(page("https://overframe.gg/user/1/x/").is_none());
        assert!(page("https://overframe.gg/build/1/\"onclick=/").is_none());
    }

    #[test]
    fn a_build_is_measured_against_what_is_held() {
        let b = build(&[FLOW, FIBER, AUGMENT, ENERGIZE]);
        let v = view(&[(AUGMENT, 1), (ENERGIZE, 4)], &[(FIBER, 8), (AUGMENT, 3)], vec![b.clone()], &[(FLOW, 1)]);
        let l = list(&v);
        let rows: Vec<(&str, i64, i64)> = l.builds[0].rows.iter().map(|r| (r.state, r.have, r.need)).collect();
        assert_eq!(rows, [("missing", 0, 1), ("rank", 1, 1), ("have", 2, 1), ("missing", 4, 21)]);
        assert_eq!((l.builds[0].missing, l.builds[0].to_add), (2, 1));
        assert_eq!(wanted(&v, &b), [(FLOW.to_string(), 1), (ENERGIZE.to_string(), 21)]);
        // A build that has the arcane at rank 1 takes three copies.
        let low = Build { upgrades: vec![Upgrade { uid: ENERGIZE.into(), rank: Some(1) }], ..b };
        assert!(wanted(&v, &low).is_empty());
    }

    #[test]
    fn every_kind_of_source_is_named() {
        let v = view(&[], &[], vec![], &[]);
        let from = |uid: &str, name: &str| {
            let s = vendors::sources(&v, uid, name);
            s.into_iter().map(|s| format!("{}: {}", s.from, s.cost.unwrap_or_default())).collect::<Vec<_>>()
        };
        assert_eq!(from(AUGMENT, "Noctua's Pact"), ["Cephalon Suda, rank Genius: 25,000 standing"]);
        assert_eq!(from(FLOW, "Primed Flow"), ["Baro Ki'Teer: Ducats and credits"]);
        assert_eq!(from("/x", "Primed Sure Footed"), ["Daily Tribute: "]);
        assert_eq!(
            from("/Lotus/Upgrades/Mods/Warframe/Kahl/KahlAvatarHealthMaxMod", "Archon Vitality"),
            ["Chipper, Drifter's Camp: 40 Stock"]
        );
        assert!(from(FIBER, "Steel Fiber").is_empty());
        // The likeliest enemy first, its chance to drop anything counted in.
        let row = build_row(&v, &Upgrade { uid: FIBER.into(), rank: None }).unwrap();
        assert_eq!(row.drops[0].location, "Bombard");
    }

    #[test]
    fn missing_mods_are_suggested_under_their_build() {
        let v = view(&[], &[], vec![build(&[FLOW, FIBER])], &[(FLOW, 1), (FIBER, 1), (ENERGIZE, 21)]);
        let s = crate::suggestions::suggest(&v);
        let goals: Vec<(&str, &str, usize)> =
            s.goals.iter().map(|g| (g.task.as_str(), g.name.as_str(), g.missing.len())).collect();
        assert_eq!(goals, [(ENERGIZE, "Arcane Energize", 1), ("build:1", "Nuke", 2)]);
        let notes: Vec<(&str, i64, Option<&str>)> =
            s.elsewhere.iter().map(|i| (i.name.as_str(), i.count, i.note.as_deref())).collect();
        assert_eq!(
            notes,
            [
                ("Arcane Energize", 21, None),
                ("Primed Flow", 1, Some("Baro Ki'Teer, Ducats and credits")),
                ("Steel Fiber", 1, Some("Bombard"))
            ]
        );
    }

    #[test]
    fn a_build_to_keep_is_checked() {
        let v = view(&[], &[], vec![], &[]);
        let save = |uids: &[&str], url: &str| SaveBuild {
            name: "  ".into(),
            url: Some(url.into()),
            item: Some("/Gone".into()),
            upgrades: build(uids).upgrades,
            farm: false,
        };
        let b = checked(&v, save(&[FLOW, FLOW, "/Gone"], "javascript:alert(1)"), 5.0).unwrap();
        assert_eq!((b.name.as_str(), b.upgrades.len(), b.url, b.item), ("New build", 1, None, None));
        assert!(checked(&v, save(&["/Gone"], ""), 5.0).is_err());
    }
}
