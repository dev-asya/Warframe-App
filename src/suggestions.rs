//! What to farm next for the farming board (`tasks.rs`): how close each task is to having
//! everything it takes, and the places that bring the board closest to done.
//!
//! What is held goes to the task closest to done first, then to the next: so what the tasks
//! still miss adds up to what the board misses, and one task may be finished with what two
//! tasks want. A place is worth, for every task, the part of the task's missing things found
//! there; places that have everything a task still misses come first.
//!
//! Where a resource is found is what the game's own description of it says; it gives planets,
//! not rates, so no farming time is claimed anywhere.

use std::collections::{BTreeSet, HashMap};

use indexmap::IndexMap;
use serde::Serialize;
use ts_rs::TS;

use crate::builds::chance;
use crate::drops::Drop;
use crate::standing;
use crate::tasks;
use crate::vendors;
use crate::views::View;

/// Something a task still misses.
#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct Missing {
    pub uid: String,
    pub name: String,
    pub count: i64,
    /// A part or blueprint, not a material.
    pub part: bool,
    /// What it is crafted from is there: nothing to farm, only to craft.
    pub craft: bool,
}

/// A task that still misses something.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct GoalGap {
    /// The task's uid, or "build:" and its id for a build's mods and arcanes.
    pub task: String,
    pub name: String,
    pub missing: Vec<Missing>,
    /// A recipe on the way is not known, so more may be missing.
    pub incomplete: bool,
}

/// Something to farm, and the tasks that wait for it.
#[derive(Clone, Serialize, TS)]
#[ts(export)]
pub struct FarmItem {
    pub uid: String,
    pub name: String,
    pub count: i64,
    pub image: Option<String>,
    /// Where exactly, when there is more to say than the place.
    pub note: Option<String>,
    /// The drop tables know where it drops.
    pub sources: bool,
    /// A mod or an arcane: its task has details of its own.
    pub upgrade: bool,
    pub goals: Vec<String>,
}

/// A planet or region, and what the board misses that is found there.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct FarmPlace {
    pub place: String,
    /// Tasks that miss nothing found elsewhere.
    pub finishes: Vec<String>,
    pub items: Vec<FarmItem>,
}

#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct FarmSuggestions {
    /// Closest to done first.
    pub goals: Vec<GoalGap>,
    /// Most worth going to first.
    pub places: Vec<FarmPlace>,
    /// Missing things tied to no planet: from relics, clan research, Nightwave, vendors...
    pub elsewhere: Vec<FarmItem>,
    pub inventory_known: bool,
}

/// Gives what is held to the tasks, the one that then misses the fewest things first.
fn gaps(view: &View) -> Vec<GoalGap> {
    let demand = tasks::demand(view);
    let recipes = crate::crafting::resource_recipes(view);
    // What there is of a material, with what the foundry is making of it.
    let mut coming: HashMap<&str, i64> = HashMap::new();
    for f in view.inv.iter().flat_map(|i| &i.foundry) {
        if let Some(r) = f.recipe.as_deref().and_then(|u| view.cat.part_recipes.get(u)) {
            *coming.entry(r.result.as_str()).or_insert(0) += r.quantity;
        }
    }
    let material = |uid: &str| {
        let crafting = coming.get(uid).filter(|_| recipes.contains_key(uid)).copied().unwrap_or(0);
        standing::held(view, uid) + crafting
    };
    // What each task takes, and what there is of it. A part is not the material of the same uid:
    // held, it counts blueprint and crafted half together.
    let mut pool: HashMap<(bool, String), i64> = HashMap::new();
    let mut open: IndexMap<String, (GoalGap, Vec<Missing>)> = IndexMap::new();
    for (task, goal) in demand.goals {
        let mut wants = Vec::new();
        for p in goal.parts {
            pool.insert((true, p.uid.clone()), p.have);
            wants.push(Missing { uid: p.uid, name: p.name, count: p.need, part: true, craft: false });
        }
        let gap = GoalGap { task: task.clone(), name: goal.name, missing: Vec::new(), incomplete: goal.incomplete };
        open.insert(task, (gap, wants));
    }
    for (uid, (name, uses)) in demand.materials {
        pool.insert((false, uid.clone()), material(&uid));
        for u in uses {
            if let Some((_, wants)) = open.get_mut(&u.task) {
                wants.push(Missing { uid: uid.clone(), name: name.clone(), count: u.count, part: false, craft: false });
            }
        }
    }

    let mut out = Vec::new();
    while !open.is_empty() {
        let left = |m: &Missing| pool.get(&(m.part, m.uid.clone())).copied().unwrap_or(0).max(0);
        let short = |wants: &[Missing]| wants.iter().filter(|m| left(m) < m.count).count();
        // `min_by_key` keeps the first of equals: the order of the board.
        let Some(next) = open.iter().min_by_key(|(_, (_, wants))| short(wants)).map(|(task, _)| task.clone()) else {
            break;
        };
        let Some((mut gap, wants)) = open.shift_remove(&next) else { break };
        for mut m in wants {
            let have = pool.entry((m.part, m.uid.clone())).or_default();
            let taken = m.count.min((*have).max(0));
            *have -= taken;
            m.count -= taken;
            if m.count > 0 {
                gap.missing.push(m);
            }
        }
        // A crafted material (Fieldron, an alloy) is farmed as what it is made of, down to what
        // drops: the limit only stops a cycle in bad data.
        for _ in 0..200 {
            let is_crafted = |m: &Missing| !m.part && !m.craft && recipes.contains_key(m.uid.as_str());
            let Some(at) = gap.missing.iter().position(is_crafted) else { break };
            let mut m = gap.missing.remove(at);
            let recipe = recipes[m.uid.as_str()];
            let runs = (m.count + recipe.quantity - 1) / recipe.quantity;
            let mut short = false;
            for n in &recipe.ingredients {
                let have = pool.entry((false, n.uid.clone())).or_insert_with(|| material(&n.uid));
                let need = n.count * runs;
                let taken = need.min((*have).max(0));
                *have -= taken;
                if need == taken {
                    continue;
                }
                short = true;
                match gap.missing.iter_mut().find(|x| !x.part && !x.craft && x.uid == n.uid) {
                    Some(x) => x.count += need - taken,
                    None => gap.missing.push(Missing {
                        uid: n.uid.clone(),
                        name: n.name.clone(),
                        count: need - taken,
                        part: false,
                        craft: false,
                    }),
                }
            }
            if !short {
                m.craft = true;
                gap.missing.push(m);
            }
        }
        if !gap.missing.is_empty() {
            out.push(gap);
        }
    }
    out.extend(upgrade_gaps(view));
    out.sort_by_key(|g| g.missing.len());
    out
}

/// The mods and arcanes on the board that are still missing, under the first build that takes
/// them, or on their own.
fn upgrade_gaps(view: &View) -> Vec<GoalGap> {
    let mut out: IndexMap<String, GoalGap> = IndexMap::new();
    for task in &view.manual.tasks {
        let Some((name, count)) = tasks::copies_short(view, task) else { continue };
        let build = view.manual.builds.iter().find(|b| b.upgrades.iter().any(|u| u.uid == task.uid));
        let (key, title) =
            build.map_or_else(|| (task.uid.clone(), name.clone()), |b| (format!("build:{}", b.id), b.name.clone()));
        let gap = out.entry(key.clone()).or_insert_with(|| GoalGap {
            task: key,
            name: title,
            missing: Vec::new(),
            incomplete: false,
        });
        gap.missing.push(Missing { uid: task.uid.clone(), name, count, part: false, craft: false });
    }
    out.into_values().collect()
}

fn is_upgrade(view: &View, uid: &str) -> bool {
    view.cat.inventory.get(uid).is_some_and(|e| matches!(e.kind, "Mods" | "Arcanes"))
}

/// A mod many missions reward is listed on this many planets, the likeliest.
const UPGRADE_PLANETS: usize = 3;

/// The planets and regions a description names, and the description itself when it says more than
/// that. Railjack's Proximas are no planets, and neither are fissures or the Granum Void.
fn planets(text: &str, known: &BTreeSet<&str>) -> (Vec<String>, Option<String>) {
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let railjack = words.iter().any(|w| w.starts_with("Proxima") || *w == "Railjack");
    let mut places = Vec::new();
    let mut plain = true;
    let mut i = 0;
    while i < words.len() {
        // The longest name first: "Kuva Fortress" is two words.
        let hit = known.iter().filter_map(|p| {
            let name: Vec<&str> = p.split(' ').collect();
            words[i..].starts_with(&name).then_some((*p, name.len()))
        });
        match hit.max_by_key(|(_, n)| *n) {
            Some((p, n)) if p != "Void" || (i > 0 && words[i - 1] == "the") => {
                if !places.iter().any(|x| x == p) {
                    places.push(p.to_string());
                }
                i += n;
            }
            _ => {
                plain &= matches!(words[i], "and" | "the");
                i += 1;
            }
        }
    }
    if railjack {
        places.clear();
    }
    let note = (!plain || places.is_empty()).then(|| text.to_string());
    (places, note)
}

/// "Fossa, Assassination, rotation A, 38.72%".
fn drop_note(at: &str, d: &Drop) -> String {
    let rotation = d.rotation.as_ref().map(|r| format!("rotation {r}"));
    let chance = Some(format!("{}%", d.chance));
    [Some(at.to_string()), d.mode.clone(), rotation, chance].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// Where to get something: by planet, with a note each; or a note alone.
fn sources(view: &View, m: &Missing, known: &BTreeSet<&str>) -> (Vec<(String, Option<String>)>, Option<String>) {
    if m.craft {
        return (Vec::new(), Some("Craft it: you hold what it takes".to_string()));
    }
    if let Some(text) = view.cat.found_in.get(&m.uid) {
        let (places, note) = planets(text, known);
        return if places.is_empty() {
            (Vec::new(), note)
        } else {
            (places.into_iter().map(|p| (p, note.clone())).collect(), None)
        };
    }
    if m.part && view.cat.parts.get(&m.uid).is_some_and(|p| !p.relics.is_empty()) {
        return (Vec::new(), Some("Void relics: see Relics to run".to_string()));
    }
    // The likeliest mission on each planet, for what the tables list by mission.
    let drops = view.cat.drops.for_name(&m.name, m.part);
    let mut best: IndexMap<&str, (&str, &Drop)> = IndexMap::new();
    for d in drops.iter().filter(|d| d.enemy_drop_chance.is_none()) {
        let Some((planet, node)) = d.location.split_once(" · ").filter(|(p, _)| known.contains(p)) else { continue };
        let slot = best.entry(planet).or_insert((node, d));
        if d.chance > slot.1.chance {
            *slot = (node, d);
        }
    }
    let upgrade = is_upgrade(view, &m.uid);
    if upgrade {
        best.sort_by(|_, a, _, b| b.1.chance.total_cmp(&a.1.chance));
        best.truncate(UPGRADE_PLANETS);
    }
    if !best.is_empty() {
        return (best.into_iter().map(|(p, (node, d))| (p.to_string(), Some(drop_note(node, d)))).collect(), None);
    }
    if upgrade {
        if let Some(v) = vendors::sources(view, &m.uid, &m.name).into_iter().next() {
            return (Vec::new(), Some([Some(v.from), v.cost].into_iter().flatten().collect::<Vec<_>>().join(", ")));
        }
    }
    let any = drops.into_iter().max_by(|a, b| chance(a).total_cmp(&chance(b)));
    (Vec::new(), any.map(|d| d.location.clone()))
}

pub fn suggest(view: &View) -> FarmSuggestions {
    let goals = gaps(view);
    // Railjack regions ("Earth Proxima") and quest regions ("Dark Refractory, Deimos") are not
    // what descriptions name.
    let known: BTreeSet<&str> = view
        .cat
        .nodes
        .values()
        .map(|n| n.planet.as_str())
        .filter(|p| !p.is_empty() && !p.contains("Proxima") && !p.contains(','))
        .collect();

    let mut places: IndexMap<String, (f64, FarmPlace)> = IndexMap::new();
    let mut elsewhere: IndexMap<(bool, String), FarmItem> = IndexMap::new();
    for g in &goals {
        let mut here: IndexMap<String, usize> = IndexMap::new();
        for m in &g.missing {
            let (found, hint) = sources(view, m, &known);
            let item = |note: Option<String>| FarmItem {
                uid: m.uid.clone(),
                name: m.name.clone(),
                count: 0,
                image: view.icon_of(&m.uid, &m.name),
                note,
                upgrade: is_upgrade(view, &m.uid),
                sources: !view.cat.drops.for_name(&m.name, m.part).is_empty(),
                goals: Vec::new(),
            };
            let add = |x: &mut FarmItem| {
                x.count += m.count;
                x.goals.push(g.name.clone());
            };
            if found.is_empty() {
                add(elsewhere.entry((m.part, m.uid.clone())).or_insert_with(|| item(hint)));
            }
            for (place, note) in found {
                *here.entry(place.clone()).or_default() += 1;
                let (_, p) = places
                    .entry(place.clone())
                    .or_insert_with(|| (0.0, FarmPlace { place, finishes: Vec::new(), items: Vec::new() }));
                match p.items.iter_mut().find(|x| x.uid == m.uid) {
                    Some(x) => add(x),
                    None => {
                        let mut x = item(note);
                        add(&mut x);
                        p.items.push(x);
                    }
                }
            }
        }
        let farmed = g.missing.iter().filter(|m| !m.craft).count();
        for (place, n) in here {
            if let Some((worth, p)) = places.get_mut(&place) {
                *worth += n as f64 / farmed as f64;
                if n == farmed && !g.incomplete {
                    p.finishes.push(g.name.clone());
                }
            }
        }
    }
    let mut places: Vec<(f64, FarmPlace)> = places.into_values().collect();
    places.sort_by(|(a, x), (b, y)| {
        y.finishes.len().cmp(&x.finishes.len()).then_with(|| b.total_cmp(a)).then_with(|| x.place.cmp(&y.place))
    });
    FarmSuggestions {
        goals,
        places: places.into_iter().map(|(_, p)| p).collect(),
        elsewhere: elsewhere.into_values().collect(),
        inventory_known: view.inv.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::accounts::{Manual, Task};
    use crate::gamedata::{self, Node};
    use crate::sources::Inventory;

    const CELL: &str = "/Lotus/OrokinCell";
    const RUBEDO: &str = "/Lotus/Rubedo";
    const NITAIN: &str = "/Lotus/Nitain";

    fn gun(name: &str, needs: &[(&str, i64)]) -> serde_json::Value {
        let mut parts = vec![json!({"uniqueName": format!("/Lotus/Types/Recipes/Weapons/{name}Blueprint")})];
        parts.extend(needs.iter().map(|(u, n)| json!({"uniqueName": u, "itemCount": n})));
        json!({"uniqueName": format!("/Lotus/Weapons/{name}"), "name": name, "masterable": true, "components": parts})
    }

    fn view(counts: &[(&str, i64)], tasks: &[&str]) -> View {
        let mut cat = gamedata::build(&IndexMap::from([
            (
                "Primary".to_string(),
                json!([
                    gun("Far", &[(CELL, 5), (RUBEDO, 100), (NITAIN, 1)]),
                    gun("Near", &[(CELL, 3)]),
                    gun("Drops", &[(RUBEDO, 10)])
                ]),
            ),
            (
                "Misc".to_string(),
                json!([{"uniqueName": CELL, "name": "Orokin Cell"}, {"uniqueName": RUBEDO, "name": "Rubedo"},
                       {"uniqueName": NITAIN, "name": "Nitain Extract"}]),
            ),
        ]));
        cat.found_in = HashMap::from([
            (CELL.to_string(), "Ceres, Saturn, and Deimos".to_string()),
            (RUBEDO.to_string(), "Earth, Saturn, and the Void".to_string()),
            (NITAIN.to_string(), "Nightwave Cred Offerings".to_string()),
        ]);
        cat.nodes = ["Ceres", "Saturn", "Deimos", "Earth", "Void", "Saturn Proxima"]
            .map(|p| (p.to_string(), Node { planet: p.to_string(), ..Node::default() }))
            .into();
        let tables = json!({"missionRewards": {"Earth": {"Everest": {"gameMode": "Excavation",
            "rewards": {"A": [{"itemName": "Drops Blueprint", "chance": 5.0}],
                        "B": [{"itemName": "Drops Blueprint", "chance": 12.5}]}}}}});
        cat.drops = crate::drops::Drops::from_tables(&[("missionRewards", &tables)], 1);
        let blueprint = |n: &str| (format!("/Lotus/Types/Recipes/Weapons/{n}Blueprint"), 1);
        let mut held: IndexMap<String, i64> = counts.iter().map(|(u, n)| (u.to_string(), *n)).collect();
        held.extend([blueprint("Far"), blueprint("Near")]);
        View {
            cat: Arc::new(cat),
            profile: None,
            inv: Some(Arc::new(Inventory {
                counts: held.into_iter().collect(),
                upgrades: Some(IndexMap::new()),
                imported: 10.0,
                ..Inventory::default()
            })),
            manual: Arc::new(Manual {
                tasks: tasks
                    .iter()
                    .map(|n| Task { uid: format!("/Lotus/Weapons/{n}"), target: None, added: 1.0 })
                    .collect(),
                ..Manual::default()
            }),
            market: crate::market::Market::for_tests(),
            foundry: HashSet::new(),
        }
    }

    fn goals(s: &FarmSuggestions) -> Vec<String> {
        let list = |g: &GoalGap| g.missing.iter().map(|m| format!("{} {}", m.count, m.name)).collect::<Vec<_>>();
        s.goals.iter().map(|g| format!("{}: {}", g.name, list(g).join(", "))).collect()
    }

    #[test]
    fn what_is_held_goes_to_the_task_closest_to_done() {
        // Three cells: enough for Near, not for Far, although Far is first on the board.
        let s = suggest(&view(&[(CELL, 3), (RUBEDO, 40)], &["Far", "Near"]));
        assert_eq!(goals(&s), ["Far: 1 Nitain Extract, 5 Orokin Cell, 60 Rubedo"]);
        // What the tasks miss adds up to what the board misses: 8 cells wanted, 1 held.
        let s = suggest(&view(&[(CELL, 1), (RUBEDO, 100)], &["Far", "Near"]));
        assert_eq!(goals(&s), ["Near: 2 Orokin Cell", "Far: 1 Nitain Extract, 5 Orokin Cell"]);
        assert!(suggest(&view(&[], &[])).goals.is_empty());
    }

    #[test]
    fn a_place_that_finishes_a_task_comes_first() {
        let s = suggest(&view(&[], &["Far", "Near"]));
        let named: Vec<(&str, Vec<&str>)> =
            s.places.iter().map(|p| (p.place.as_str(), p.finishes.iter().map(String::as_str).collect())).collect();
        // Saturn has the cells and the Rubedo; Ceres and Deimos finish Near just as well.
        assert_eq!(
            named,
            [
                ("Saturn", vec!["Near"]),
                ("Ceres", vec!["Near"]),
                ("Deimos", vec!["Near"]),
                ("Earth", vec![]),
                ("Void", vec![])
            ]
        );
        let cell = &s.places[0].items[0];
        assert_eq!((cell.name.as_str(), cell.count, cell.goals.len()), ("Orokin Cell", 8, 2));
        assert_eq!(cell.note, None, "nothing to add to a list of planets");
        assert_eq!(s.elsewhere.len(), 1);
        assert_eq!(s.elsewhere[0].note.as_deref(), Some("Nightwave Cred Offerings"));
    }

    #[test]
    fn a_missing_blueprint_is_farmed_where_it_drops_best() {
        let s = suggest(&view(&[(RUBEDO, 10)], &["Drops"]));
        assert_eq!(goals(&s), ["Drops: 1 Drops Blueprint"]);
        assert_eq!(s.places[0].place, "Earth");
        assert_eq!(s.places[0].finishes, ["Drops"]);
        assert_eq!(s.places[0].items[0].note.as_deref(), Some("Everest, Excavation, rotation B, 12.5%"));
    }

    #[test]
    fn a_crafted_material_is_farmed_as_what_it_is_made_of() {
        // Near takes three cells, crafted two at a time from fifty Rubedo.
        let with = |counts| {
            let mut v = view(counts, &["Near"]);
            let mut cat = Arc::into_inner(v.cat).unwrap();
            cat.found_in.insert(CELL.to_string(), "Clan Research (Energy Lab in the Dojo)".to_string());
            let rubedo =
                gamedata::CraftNeed { uid: RUBEDO.to_string(), name: "Rubedo".to_string(), count: 50, image: None };
            cat.part_recipes.insert(
                "/Lotus/OrokinCellBlueprint".to_string(),
                gamedata::PartRecipe {
                    result: CELL.to_string(),
                    quantity: 2,
                    credits: None,
                    seconds: None,
                    tradable: None,
                    ingredients: vec![rubedo],
                },
            );
            v.cat = Arc::new(cat);
            suggest(&v)
        };
        let s = with(&[(RUBEDO, 30)]);
        assert_eq!(goals(&s), ["Near: 70 Rubedo"], "two runs");
        assert!(s.places.iter().all(|p| p.finishes == ["Near"]));
        let s = with(&[(RUBEDO, 100), (CELL, 1)]);
        assert_eq!(goals(&s), ["Near: 2 Orokin Cell"]);
        assert!(s.goals[0].missing[0].craft && s.places.is_empty(), "only to craft");
        assert_eq!(s.elsewhere[0].note.as_deref(), Some("Craft it: you hold what it takes"));
    }

    #[test]
    fn descriptions_name_planets() {
        let known = BTreeSet::from(["Earth", "Saturn", "Deimos", "Void", "Kuva Fortress", "Venus"]);
        let read = |t: &str| {
            let (p, note) = planets(t, &known);
            (p.join("|"), note.is_some())
        };
        assert_eq!(read("Venus, Earth, and the Kuva Fortress"), ("Venus|Earth|Kuva Fortress".into(), false));
        assert_eq!(read("Earth, and the Void"), ("Earth|Void".into(), false));
        assert_eq!(read("Albrecht's Laboratories (Deimos)"), ("Deimos".into(), true));
        assert_eq!(read("Void Fissure Missions"), (String::new(), true));
        assert_eq!(read("Errant Specters in the Granum Void (Corpus Ship Tileset)"), (String::new(), true));
        assert_eq!(read("Railjack missions in Earth, Saturn, and Veil Proximas"), (String::new(), true));
    }
}
