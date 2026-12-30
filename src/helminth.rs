//! Helminth: which Warframes it has been fed, which ability each one gives, and what feeding the
//! next one takes.
//!
//! The game's recipes list one hidden recipe per ability a Warframe gives (`SIA_WARFRAME_ABILITY`):
//! its result is the ability, its secret ingredients are the Warframe and the secretions feeding it
//! takes, its ordinary ingredients what putting the ability on another Warframe takes.
//!
//! What has been fed is in the inventory's `InfestedFoundry` (`sources::Helminth`). Without it the
//! player ticks the Warframes off by hand. A tick newer than the last inventory read also stands
//! until the next one, which has the last word.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::accounts::Task;
use crate::gamedata::Catalog;
use crate::tasks;
use crate::views::View;

const SECRETIONS: &str = "/Lotus/Types/Items/InfestedFoundry/";
const OWN: &str = "/Lotus/Powersuits/PowersuitAbilities/";
const ICONS: &str = "https://browse.wf/Lotus/Interface/Icons/Abilities/Helminth/";

/// Helminth's own abilities: uid under `OWN`, name, picture under `ICONS`, and the Helminth rank
/// that unlocks it (wiki.warframe.com/w/Helminth, 2026-12-30).
const OWN_ABILITIES: [(&str, &str, &str, i64); 13] = [
    ("HelminthStrengthAbility", "Empower", "HelminthStrengthAbility.png", 0),
    ("HelminthSpeedAbility", "Infested Mobility", "HelminthSpeedAbility.png", 0),
    ("HelminthCompanionAbility", "Master's Summons", "HelminthCompanionAbility.png", 0),
    ("HelminthShieldsAbility", "Rebuild Shields", "HelmintShieldAbility.png", 2),
    ("HelminthHackAbility", "Perspicacity", "HelminthHackAbility.png", 3),
    ("HelminthEfficiencyAbility", "Energized Munitions", "HelminthEfficiencyAbility.png", 5),
    ("HelminthStunAbility", "Marked for Death", "HelminthStunAbility.png", 6),
    ("HelminthStatusAbility", "Expedite Suffering", "HelminthStatusAbility.png", 9),
    ("HelminthShieldArmorAbility", "Parasitic Armor", "HelminthAbilitiesRerouteShields.png", 11),
    ("HelminthProcBlockAbility", "Hideous Resistance", "HelminthAbilitiesUnstoppableForce.png", 12),
    ("HelminthEnergyShareAbility", "Voracious Metastasis", "HelminthAbilitiesEnergyTransfer.png", 13),
    ("HelminthMaxStatusAbility", "Sickening Pulse", "HelminthAbilitiesMaximizeStatus.png", 14),
    ("HelminthTreasureAbility", "Golden Instinct", "HelminthAbilitiesTreasureSeeker.png", 15),
];

/// An ability that can be put on a Warframe through Helminth.
#[derive(Clone, Debug, PartialEq)]
pub struct Ability {
    pub uid: String,
    pub name: String,
    pub icon: Option<String>,
    /// The Warframe that gives it once fed; `None` for one of Helminth's own.
    pub frame: Option<String>,
    /// The Helminth rank that unlocks one of its own.
    pub rank: Option<i64>,
}

/// A Warframe Helminth takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub uid: String,
    pub name: String,
    /// The uids of its abilities: one, or two for Sirius & Orion. Empty for a Warframe the game
    /// data has no recipe for yet.
    pub abilities: Vec<String>,
    /// Secretion -> how much feeding it takes, in tenths of a percent.
    pub cost: Vec<(String, i64)>,
}

/// What the catalog knows about Helminth. Empty until the game's export has been downloaded.
#[derive(Clone, Debug, Default)]
pub struct Table {
    /// By name.
    pub frames: Vec<Frame>,
    pub abilities: Vec<Ability>,
}

/// Letters and digits only, lower case: "Mind Control" and "mind-control" compare equal.
fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Reads the table from the merged recipes, the game's Warframe export and its English names.
pub fn table(cat: &Catalog, recipes: &Value, warframes: &Value, dict: &Value) -> Table {
    // Ability uid -> (name, picture), from the Warframes that have it.
    let mut known: HashMap<&str, (String, Option<String>)> = HashMap::new();
    for a in warframes.as_object().into_iter().flatten().flat_map(|(_, w)| w["abilities"].as_array()).flatten() {
        let (Some(uid), Some(key)) = (a["uniqueName"].as_str(), a["name"].as_str()) else { continue };
        let Some(name) = dict[key].as_str() else { continue };
        known.entry(uid).or_insert_with(|| {
            (crate::inventory::clean(name), a["icon"].as_str().map(|i| format!("https://browse.wf{i}")))
        });
    }
    let mut frames: Vec<Frame> = Vec::new();
    // Every Warframe that is not a Prime, whether its recipe is there yet or not. Umbra cannot be
    // fed; Necramechs and the Helminth's own entry are no Warframes.
    for it in cat.items.values().filter(|it| it.category == "Warframes" && !it.is_prime) {
        // A Warframe too new for the export is in WFCD's list only.
        let suit = warframes.get(&it.uid).is_none_or(|w| w["productCategory"] == "Suits") && !it.uid.starts_with(OWN);
        if suit && !it.name.contains("Prime") && !it.name.contains("Umbra") {
            frames.push(Frame { uid: it.uid.clone(), name: it.name.clone(), abilities: vec![], cost: vec![] });
        }
    }
    let mut abilities: Vec<Ability> = Vec::new();
    for r in recipes.as_object().into_iter().flatten().map(|(_, r)| r) {
        if r["secretIngredientAction"] != "SIA_WARFRAME_ABILITY" {
            continue;
        }
        let Some(uid) = r["resultType"].as_str() else { continue };
        let takes: Vec<(&str, i64)> = (r["secretIngredients"].as_array().into_iter().flatten())
            .filter_map(|i| Some((i["ItemType"].as_str()?, i["ItemCount"].as_i64()?)))
            .collect();
        let Some((suit, _)) = takes.iter().find(|(u, _)| !u.starts_with(SECRETIONS)) else { continue };
        let Some(frame) = frames.iter_mut().find(|f| f.uid == *suit) else { continue };
        let (name, icon) = known.get(uid).cloned().unwrap_or_else(|| (cat.name_of(uid), None));
        frame.abilities.push(uid.to_string());
        frame.cost =
            takes.iter().filter(|(u, _)| u.starts_with(SECRETIONS)).map(|(u, n)| (u.to_string(), *n)).collect();
        abilities.push(Ability { uid: uid.to_string(), name, icon, frame: Some(frame.uid.clone()), rank: None });
    }
    // Sirius and Orion are one Warframe under two uids: the one with the recipe stands for both.
    frames.sort_by(|a, b| (&a.name, a.abilities.is_empty()).cmp(&(&b.name, b.abilities.is_empty())));
    frames.dedup_by(|b, a| a.name == b.name);
    abilities.extend(OWN_ABILITIES.iter().map(|(uid, name, icon, rank)| Ability {
        uid: format!("{OWN}{uid}"),
        name: name.to_string(),
        icon: Some(format!("{ICONS}{icon}")),
        frame: None,
        rank: Some(*rank),
    }));
    Table { frames, abilities }
}

impl Table {
    /// The ability called `name` in English, however it is spaced or capitalised.
    pub fn named(&self, name: &str) -> Option<&Ability> {
        let wanted = squash(name);
        self.abilities.iter().find(|a| !wanted.is_empty() && squash(&a.name) == wanted)
    }

    pub fn ability(&self, uid: &str) -> Option<&Ability> {
        self.abilities.iter().find(|a| a.uid == uid)
    }

    /// The Warframe `uid` is, when it is one Helminth takes.
    pub fn frame(&self, uid: &str) -> Option<&Frame> {
        self.frames.iter().find(|f| f.uid == uid)
    }
}

/// Whether Helminth has been fed `frame`. `None` when neither an inventory nor a tick says.
pub fn fed(view: &View, frame: &Frame) -> Option<bool> {
    let tick = view.manual.fed.get(&frame.uid);
    match view.inv.as_deref().filter(|i| i.helminth.is_some()) {
        Some(inv) => Some(tick.is_some_and(|t| *t > inv.as_of()) || fed_as_read(view, frame)),
        None => tick.map(|_| true),
    }
}

/// Whether `uid` is a Warframe Helminth takes and is not known to have been fed.
pub fn still_to_feed(view: &View, uid: &str) -> bool {
    view.cat.helminth.frame(uid).is_some_and(|f| fed(view, f) != Some(true))
}

/// Whether `uid` is a Warframe that has been fed.
pub fn is_fed(view: &View, uid: &str) -> bool {
    view.cat.helminth.frame(uid).is_some_and(|f| fed(view, f) == Some(true))
}

/// An ability as a build that takes it shows it.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct AbilityView {
    pub uid: String,
    pub name: String,
    pub image: Option<String>,
    /// The Warframe to feed for it, and its name; null for one of Helminth's own.
    pub frame: Option<String>,
    pub frame_name: Option<String>,
    /// The Helminth rank that unlocks one of its own.
    pub rank: Option<i64>,
    /// Null when it is not known: no inventory read has it, or it hangs on the Helminth's rank.
    pub unlocked: Option<bool>,
}

fn ability_view(view: &View, a: &Ability) -> AbilityView {
    let frame = a.frame.as_deref().and_then(|u| view.cat.helminth.frame(u));
    AbilityView {
        uid: a.uid.clone(),
        name: a.name.clone(),
        image: a.icon.clone(),
        frame: frame.map(|f| f.uid.clone()),
        frame_name: frame.map(|f| f.name.clone()),
        rank: a.rank,
        unlocked: frame.and_then(|f| fed(view, f)),
    }
}

/// The ability `uid`, for a build to show. `None` for one Helminth cannot give.
pub fn ability(view: &View, uid: &str) -> Option<AbilityView> {
    view.cat.helminth.ability(uid).map(|a| ability_view(view, a))
}

/// The uid of the ability called `name`, for reading a build.
#[allow(dead_code)] // The Builds page takes it up once it reads a build's subsumed ability.
pub fn ability_named<'a>(view: &'a View, name: &str) -> Option<&'a str> {
    view.cat.helminth.named(name).map(|a| a.uid.as_str())
}

/// A secretion feeding takes. Amounts are in tenths of a percent, as the game counts them.
#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct Secretion {
    pub uid: String,
    pub name: String,
    pub image: Option<String>,
    pub need: i64,
    /// Null when no inventory read has it.
    pub have: Option<i64>,
}

#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct HelminthRow {
    pub uid: String,
    pub name: String,
    pub image: Option<String>,
    pub abilities: Vec<AbilityView>,
    /// "fed", "owned" (it can be fed), "building" or "missing".
    pub state: &'static str,
    /// Ticked by hand, so the tick can be taken back.
    pub by_hand: bool,
    pub mastered: bool,
    /// How far getting one is, as the Farming page counts it.
    pub note: String,
    pub have: i64,
    pub need: i64,
    pub on_board: bool,
    /// The names of the builds that take one of its abilities.
    pub builds: Vec<String>,
    pub cost: Vec<Secretion>,
}

#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct HelminthView {
    pub rows: Vec<HelminthRow>,
    pub fed: usize,
    /// The last inventory read says what has been fed; without it only the ticks do.
    pub read: bool,
    pub inventory_known: bool,
}

fn row(view: &View, f: &Frame) -> HelminthRow {
    let it = &view.cat.items[&f.uid];
    let status = view.item_status(it);
    let is_fed = fed(view, f) == Some(true);
    let progress = tasks::row(view, &Task { uid: f.uid.clone(), target: None, added: 0.0 });
    let held = view.inv.as_deref().and_then(|i| i.helminth.as_ref());
    let state = match () {
        () if is_fed => "fed",
        () if status.owned.unwrap_or(0) > 0 => "owned",
        () if status.building => "building",
        () => "missing",
    };
    HelminthRow {
        uid: f.uid.clone(),
        name: f.name.clone(),
        image: crate::gamedata::image_url(it.image.as_deref()),
        abilities: f.abilities.iter().filter_map(|u| ability(view, u)).collect(),
        state,
        by_hand: is_fed && !fed_as_read(view, f),
        mastered: status.status == "mastered",
        note: progress.note,
        have: progress.have,
        need: progress.need,
        on_board: view.manual.has_task(&f.uid),
        builds: (view.manual.builds.iter())
            .filter(|b| b.subsumed.as_ref().is_some_and(|s| f.abilities.contains(&s.ability)))
            .map(|b| b.name.clone())
            .collect(),
        cost: (f.cost.iter())
            .map(|(uid, need)| {
                let entry = view.cat.inventory.get(uid);
                Secretion {
                    uid: uid.clone(),
                    name: entry.and_then(|e| e.name.clone()).unwrap_or_else(|| view.cat.name_of(uid)),
                    image: entry.and_then(|e| e.icon.clone()),
                    need: *need,
                    have: held.map(|h| h.secretions.get(uid).copied().unwrap_or(0)),
                }
            })
            .collect(),
    }
}

/// Whether the inventory itself says it was fed, whatever is ticked. Two uids can be one Warframe
/// (Sirius & Orion), so they are compared by name too.
fn fed_as_read(view: &View, f: &Frame) -> bool {
    let read = view.inv.as_deref().and_then(|i| i.helminth.as_ref());
    read.is_some_and(|h| h.fed.iter().any(|u| *u == f.uid || view.cat.items.get(u).is_some_and(|i| i.name == f.name)))
}

/// The Helminth page: every Warframe it takes, by name.
pub fn page(view: &View) -> HelminthView {
    let rows: Vec<HelminthRow> = view.cat.helminth.frames.iter().map(|f| row(view, f)).collect();
    HelminthView {
        fed: rows.iter().filter(|r| r.state == "fed").count(),
        read: view.inv.as_deref().is_some_and(|i| i.helminth.is_some()),
        inventory_known: view.inv.is_some(),
        rows,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Arc;

    use indexmap::IndexMap;
    use serde_json::json;

    use super::*;
    use crate::accounts::Manual;
    use crate::gamedata;
    use crate::sources::{self, Equipment, Inventory};

    const ROAR: &str = "/Rhino/Roar";
    const OXIDES: &str = "/Lotus/Types/Items/InfestedFoundry/HelminthOxides";

    fn catalog() -> Catalog {
        let frame = |uid: &str, name: &str| json!({"uniqueName": uid, "name": name, "masterable": true, "isPrime": name.ends_with("Prime"), "components": []});
        let mut cat = gamedata::build(&IndexMap::from([(
            "Warframes".to_string(),
            json!([
                frame("/Rhino", "Rhino"),
                frame("/RhinoPrime", "Rhino Prime"),
                frame("/Umbra", "Excalibur Umbra"),
                frame("/Orion", "Orion & Sirius"),
                frame("/Sirius", "Orion & Sirius"),
                frame("/New", "Newest"),
                frame("/Mech", "Voidrig")
            ]),
        )]));
        let recipe = |frame: &str, ability: &str| {
            json!({"resultType": ability, "secretIngredientAction": "SIA_WARFRAME_ABILITY",
                "ingredients": [{"ItemType": OXIDES, "ItemCount": 370}],
                "secretIngredients": [{"ItemType": frame, "ItemCount": 1}, {"ItemType": OXIDES, "ItemCount": 800}]})
        };
        let recipes = json!({"/A": recipe("/Rhino", ROAR), "/B": recipe("/Sirius", "/S"), "/C": recipe("/Sirius", "/O"),
            "/D": {"resultType": "/Forma", "ingredients": []}});
        let suit = |abilities: Value| json!({"productCategory": "Suits", "abilities": abilities});
        let exports = json!({
            "/Rhino": suit(json!([{"uniqueName": ROAR, "name": "/Lang/Roar", "icon": "/Roar.png"}])),
            "/RhinoPrime": suit(json!([])), "/Umbra": suit(json!([])), "/Orion": suit(json!([])),
            "/Sirius": suit(json!([])), "/Mech": {"productCategory": "MechSuits"},
        });
        cat.helminth = table(&cat, &recipes, &exports, &json!({"/Lang/Roar": "ROAR"}));
        cat
    }

    fn view(inv: Option<Inventory>, ticks: &[(&str, f64)]) -> View {
        View {
            cat: Arc::new(catalog()),
            profile: None,
            inv: inv.map(Arc::new),
            manual: Arc::new(Manual {
                fed: ticks.iter().map(|(u, t)| (u.to_string(), *t)).collect(),
                ..Manual::default()
            }),
            market: crate::market::Market::for_tests(),
            foundry: HashSet::new(),
        }
    }

    fn read(fed: &[&str]) -> Inventory {
        Inventory {
            helminth: Some(sources::Helminth {
                fed: fed.iter().map(|u| u.to_string()).collect(),
                secretions: IndexMap::from([(OXIDES.to_string(), 500)]),
            }),
            equipment: IndexMap::from([("/Rhino".to_string(), Equipment { count: 1, xp: 0 })]),
            imported: 100.0,
            ..Inventory::default()
        }
    }

    #[test]
    fn the_table_has_every_warframe_that_can_be_fed() {
        let t = catalog().helminth;
        let frames: Vec<(&str, usize)> = t.frames.iter().map(|f| (f.name.as_str(), f.abilities.len())).collect();
        assert_eq!(
            frames,
            [("Newest", 0), ("Orion & Sirius", 2), ("Rhino", 1)],
            "no Prime, no Umbra, no Necramech; Sirius & Orion once, by the uid with the recipes"
        );
        assert_eq!(t.frame("/Rhino").unwrap().cost, [(OXIDES.to_string(), 800)], "what feeding takes, not infusing");
        let roar = t.named("roar").unwrap();
        assert_eq!((roar.uid.as_str(), roar.name.as_str(), roar.frame.as_deref()), (ROAR, "Roar", Some("/Rhino")));
        assert_eq!(t.named("Marked For Death").unwrap().rank, Some(6), "Helminth's own, however capitalised");
        assert!(t.named("").is_none());
    }

    #[test]
    fn the_inventory_says_what_was_fed_and_a_newer_tick_adds_to_it() {
        let fed_of = |v: &View, uid: &str| fed(v, v.cat.helminth.frame(uid).unwrap());
        assert_eq!(fed_of(&view(None, &[]), "/Rhino"), None, "nothing says");
        assert_eq!(fed_of(&view(None, &[("/Rhino", 5.0)]), "/Rhino"), Some(true));
        assert_eq!(fed_of(&view(Some(read(&["/Rhino"])), &[]), "/Rhino"), Some(true));
        assert_eq!(fed_of(&view(Some(read(&[])), &[("/Rhino", 50.0)]), "/Rhino"), Some(false), "the read is newer");
        assert_eq!(fed_of(&view(Some(read(&[])), &[("/Rhino", 150.0)]), "/Rhino"), Some(true), "fed since the read");
        assert_eq!(fed_of(&view(Some(read(&["/Orion"])), &[]), "/Sirius"), Some(true), "the same Warframe");
    }

    #[test]
    fn the_page_says_what_can_be_fed_and_what_it_takes() {
        let p = page(&view(Some(read(&["/New"])), &[]));
        let rhino = p.rows.iter().find(|r| r.name == "Rhino").unwrap();
        assert_eq!((p.fed, p.read, rhino.state, rhino.mastered), (1, true, "owned", false));
        assert_eq!((rhino.cost[0].need, rhino.cost[0].have), (800, Some(500)));
        assert_eq!(rhino.abilities[0].unlocked, Some(false));
        let blank = page(&view(None, &[("/Rhino", 1.0)]));
        let rhino = blank.rows.iter().find(|r| r.name == "Rhino").unwrap();
        assert_eq!((blank.read, rhino.state, rhino.by_hand, rhino.cost[0].have), (false, "fed", true, None));
    }

    #[test]
    fn a_build_names_itself_on_the_warframe_whose_ability_it_takes() {
        let mut v = view(None, &[]);
        let subsumed = Some(crate::builds::Subsumed { ability: ROAR.into(), replaces: Some(0) });
        let build = crate::builds::Build { name: "Nuke".into(), subsumed, ..Default::default() };
        Arc::get_mut(&mut v.manual).unwrap().builds.push(build);
        let wanted: Vec<(String, Vec<String>)> =
            page(&v).rows.into_iter().filter(|r| !r.builds.is_empty()).map(|r| (r.name, r.builds)).collect();
        assert_eq!(wanted, [("Rhino".to_string(), vec!["Nuke".to_string()])]);
    }

    #[test]
    fn a_fed_and_mastered_warframe_is_not_farmed_again() {
        let task = Task { uid: "/Rhino".into(), target: None, added: 0.0 };
        let mut inv = read(&["/Rhino"]);
        inv.equipment.clear();
        let mut v = view(Some(inv), &[]);
        assert_eq!(tasks::row(&v, &task).state, "missing", "still to be levelled");
        Arc::get_mut(&mut v.manual).unwrap().mastered.insert("/Rhino".into(), 1.0);
        let r = tasks::row(&v, &task);
        assert_eq!((r.state, r.note.as_str()), ("done", "Fed to Helminth"));
    }
}
