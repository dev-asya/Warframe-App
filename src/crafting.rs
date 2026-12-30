//! The crafting tree of one piece of equipment: everything its recipe takes, with the recipe of
//! every required item, crafted part and crafted resource below it, down to what is farmed.
//!
//! The tree is the recipe for one build from nothing; what is held is shown on each line but
//! takes nothing off the counts. What is still to spend after that is `CraftPlan::materials`,
//! added up by the rules of the farming board (`tasks::needs_of`), so the two always agree.

use std::collections::HashMap;

use serde::Serialize;
use ts_rs::TS;

use crate::gamedata::{self, ComponentKind, Item, PartRecipe};
use crate::tasks::{self, Credits};
use crate::views::{Ingredient, View};

/// One line of the tree, and what it is crafted from.
#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CraftNode {
    pub uid: String,
    pub name: String,
    /// "item" (equipment), "part" (a blueprint or part) or "resource".
    pub kind: &'static str,
    pub image: Option<String>,
    /// How many the whole build takes on this branch.
    pub count: i64,
    /// Null when nothing has counted it. A part's blueprint and crafted copies count together.
    pub have: Option<i64>,
    /// Of a part crafted from a blueprint: the copies crafted, or crafting in the foundry.
    pub crafted: Option<i64>,
    /// Equipment building in the foundry now.
    pub building: bool,
    /// What crafting `count` of it costs in credits; null when it is not crafted or not known.
    pub credits: Option<i64>,
    /// Seconds one run of its recipe takes.
    pub seconds: Option<i64>,
    /// It is crafted, but the game data has no recipe for it.
    pub recipe_unknown: bool,
    /// The drop tables know where it drops.
    pub sources: bool,
    pub children: Vec<CraftNode>,
}

/// How one piece of equipment is built, and what that still takes.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct CraftPlan {
    pub tree: CraftNode,
    /// What one build still consumes, the builds of required equipment included, after the parts
    /// and equipment already there.
    pub materials: Vec<Ingredient>,
    pub credits: Credits,
    /// Parts still to craft whose recipe is not known: what they take is missing above.
    pub unknown: Vec<String>,
}

/// The game's chains are four builds long at most; this stops bad data.
const MAX_DEPTH: usize = 8;

struct Builder<'a> {
    view: &'a View,
    /// What a recipe makes -> that recipe.
    by_result: HashMap<&'a str, &'a PartRecipe>,
    /// The builds above the line being made: a recipe never goes below itself.
    above: Vec<String>,
}

/// What a recipe makes -> that recipe.
fn recipes_by_result(view: &View) -> HashMap<&str, &PartRecipe> {
    // Two recipes for one thing: always the same one, whatever order the map is in.
    let mut recipes: Vec<_> = view.cat.part_recipes.iter().collect();
    recipes.sort_by(|a, b| b.0.cmp(a.0));
    recipes.into_iter().map(|(_, r)| (r.result.as_str(), r)).collect()
}

/// The resources players craft (`crafted_resource`) -> their recipe.
pub(crate) fn resource_recipes(view: &View) -> HashMap<&str, &PartRecipe> {
    let mut all = recipes_by_result(view);
    all.retain(|uid, _| {
        !view.cat.items.contains_key(*uid) && !view.cat.part_alias.contains_key(*uid) && crafted_resource(view, uid)
    });
    all
}

/// How `it` is built; `None` when nothing it takes is crafted itself, so that a plain list of
/// its resources says it all.
pub fn plan(view: &View, it: &Item) -> Option<CraftPlan> {
    let by_result = recipes_by_result(view);
    let tree = Builder { view, by_result, above: Vec::new() }.item(it, 1);
    if tree.children.iter().all(|c| c.children.is_empty() && c.kind != "item") {
        return None;
    }
    let needs = tasks::needs_of(view, it);
    Some(CraftPlan { tree, materials: needs.materials, credits: needs.credits, unknown: needs.unknown })
}

impl Builder<'_> {
    fn any(&mut self, uid: &str, name: &str, count: i64) -> CraftNode {
        let view = self.view;
        if let Some(it) = view.cat.items.get(uid) {
            return self.item(it, count);
        }
        match view.cat.part_alias.contains_key(uid) {
            true => self.part(uid, name, count, false),
            false => self.resource(uid, name, count),
        }
    }

    /// The lines below `uid`, unless it is below itself.
    fn below(&mut self, uid: &str, make: impl FnOnce(&mut Self) -> Vec<CraftNode>) -> Vec<CraftNode> {
        if self.above.len() >= MAX_DEPTH || self.above.iter().any(|a| a == uid) {
            return Vec::new();
        }
        self.above.push(uid.to_string());
        let children = make(self);
        self.above.pop();
        children
    }

    fn item(&mut self, it: &Item, count: i64) -> CraftNode {
        let recipe = tasks::final_recipe(self.view, it);
        let st = self.view.item_status(it);
        let children = self.below(&it.uid, |b| {
            // What takes a tree of its own comes first, plain resources last.
            let mut parts = it.components.iter().collect::<Vec<_>>();
            parts.sort_by_key(|c| match c.kind {
                ComponentKind::Item => 0,
                ComponentKind::Part => 1,
                ComponentKind::Resource => 2,
            });
            let main = format!("{} Blueprint", it.name);
            let line = |c: &gamedata::Component| match c.kind {
                ComponentKind::Part => b.part(&c.uid, &c.name, c.count * count, c.name.ends_with(&main)),
                _ => b.any(&c.uid, &c.name, c.count * count),
            };
            parts.into_iter().map(line).collect()
        });
        CraftNode {
            uid: it.uid.clone(),
            name: it.name.clone(),
            kind: "item",
            image: gamedata::image_url(it.image.as_deref()),
            count,
            have: st.owned,
            crafted: None,
            building: st.building,
            credits: recipe.and_then(|r| r.credits).map(|c| c * count),
            seconds: recipe.and_then(|r| r.seconds),
            recipe_unknown: false,
            sources: false,
            children,
        }
    }

    /// `main`: the blueprint of the equipment itself, which is not crafted.
    fn part(&mut self, uid: &str, name: &str, count: i64, main: bool) -> CraftNode {
        let view = self.view;
        let uid = view.twins(uid)[0];
        let recipe = view.recipe_for_part(uid);
        let state = tasks::part_state(view, uid, main);
        let known = view.inv.is_some() || view.hand_counted(uid);
        CraftNode {
            uid: uid.to_string(),
            name: name.to_string(),
            kind: "part",
            image: view.image_for(uid),
            have: known.then(|| view.count(uid) + state.crafting),
            crafted: (known && (recipe.is_some() || state.recipe_unknown)).then_some(state.crafted),
            recipe_unknown: state.recipe_unknown,
            ..self.made(uid, count, recipe)
        }
    }

    fn resource(&mut self, uid: &str, name: &str, count: i64) -> CraftNode {
        let view = self.view;
        let recipe = self.by_result.get(uid).copied().filter(|_| crafted_resource(view, uid));
        let known = view.inv.is_some() || view.hand_counted(uid);
        CraftNode {
            uid: uid.to_string(),
            name: name.to_string(),
            kind: "resource",
            image: view.icon_of(uid, name),
            have: known.then(|| view.count(uid)),
            sources: !view.cat.drops.for_name(name, false).is_empty(),
            ..self.made(uid, count, recipe)
        }
    }

    /// The recipe's half of a line: what `count` of it cost and what they are made from.
    fn made(&mut self, uid: &str, count: i64, recipe: Option<&PartRecipe>) -> CraftNode {
        let runs = recipe.map_or(0, |r| (count + r.quantity - 1) / r.quantity);
        let children = recipe.map_or_else(Vec::new, |r| {
            self.below(uid, |b| r.ingredients.iter().map(|n| b.any(&n.uid, &n.name, n.count * runs)).collect())
        });
        CraftNode {
            uid: String::new(),
            name: String::new(),
            kind: "",
            image: None,
            count,
            have: None,
            crafted: None,
            building: false,
            credits: recipe.and_then(|r| r.credits).map(|c| c * runs),
            seconds: recipe.and_then(|r| r.seconds),
            recipe_unknown: false,
            sources: false,
            children,
        }
    }
}

/// Whether a resource with a recipe is one players craft. The game also sells blueprints that
/// turn common resources into rare ones (50,000 Alloy Plate for an Orokin Cell); nobody means
/// those, and the resource's description says where it is farmed instead. Clan research names the
/// lab there. Without the descriptions nothing tells the two apart, so none counts as crafted.
fn crafted_resource(view: &View, uid: &str) -> bool {
    let found = &view.cat.found_in;
    !found.is_empty() && found.get(uid).is_none_or(|place| place.starts_with("Clan Research"))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Arc;

    use indexmap::IndexMap;
    use serde_json::json;

    use super::*;
    use crate::accounts::Manual;
    use crate::sources::{Equipment, Inventory};

    const PLATE: &str = "/Lotus/Types/Items/MiscItems/AlloyPlate";
    const CELL: &str = "/Lotus/Types/Items/MiscItems/OrokinCell";
    const FIELDRON: &str = "/Lotus/Types/Items/Research/EnergyComponent";
    const SAMPLE: &str = "/Lotus/Types/Items/Research/EnergyFragment";
    const BLADE: &str = "/Lotus/Types/Recipes/Weapons/WeaponParts/SkanaBladeComponent";
    const BLADE_BP: &str = "/Lotus/Types/Recipes/Weapons/WeaponParts/SkanaBladeBlueprint";

    /// Dark Split-Sword from Dual Skana, from two Skana, each from a crafted blade and Alloy
    /// Plate; Fieldron from clan research, and an Orokin Cell that is farmed but has a recipe.
    fn view(inv: Option<Inventory>) -> View {
        let bp = |n: &str| format!("/Lotus/Types/Recipes/Weapons/{n}Blueprint");
        let mut cat = gamedata::build(&IndexMap::from([
            (
                "Melee".to_string(),
                json!([
                    {"uniqueName": "/Split", "name": "Dark Split-Sword", "masterable": true, "components": [
                        {"uniqueName": bp("Split")}, {"uniqueName": CELL, "itemCount": 2},
                        {"uniqueName": FIELDRON, "itemCount": 3}, {"uniqueName": "/DualSkana"}]},
                    {"uniqueName": "/DualSkana", "name": "Dual Skana", "masterable": true, "components": [
                        {"uniqueName": bp("DualSkana")}, {"uniqueName": "/Skana", "itemCount": 2}]},
                    {"uniqueName": "/Skana", "name": "Skana", "masterable": true, "components": [
                        {"uniqueName": bp("Skana")}, {"uniqueName": BLADE},
                        {"uniqueName": PLATE, "itemCount": 100}]},
                    {"uniqueName": "/Plain", "name": "Plain", "masterable": true, "components": [
                        {"uniqueName": bp("Plain")}, {"uniqueName": CELL}]},
                    {"uniqueName": "/Loop", "name": "Loop", "masterable": true, "components": [
                        {"uniqueName": "/Loop"}]},
                ]),
            ),
            (
                "Resources".to_string(),
                json!([{"uniqueName": CELL, "name": "Orokin Cell"}, {"uniqueName": PLATE, "name": "Alloy Plate"},
                       {"uniqueName": FIELDRON, "name": "Fieldron"}, {"uniqueName": SAMPLE, "name": "Fieldron Sample"}]),
            ),
            (
                "ExportRecipes".to_string(),
                json!({
                    bp("Split"): {"resultType": "/Split", "buildPrice": 1000, "ingredients": []},
                    bp("DualSkana"): {"resultType": "/DualSkana", "buildPrice": 200, "ingredients": []},
                    bp("Skana"): {"resultType": "/Skana", "buildPrice": 30, "ingredients": []},
                    BLADE_BP: {"resultType": BLADE, "buildPrice": 4,
                               "ingredients": [{"ItemType": PLATE, "ItemCount": 7}]},
                    "/CellBlueprint": {"resultType": CELL, "ingredients": [{"ItemType": PLATE, "ItemCount": 50_000}]},
                    "/FieldronBlueprint": {"resultType": FIELDRON, "num": 2, "buildPrice": 5,
                                           "ingredients": [{"ItemType": SAMPLE, "ItemCount": 10}]},
                }),
            ),
        ]));
        cat.found_in.insert(CELL.into(), "Ceres, Saturn, and Deimos".into());
        cat.found_in.insert(FIELDRON.into(), "Clan Research (Energy Lab in the Dojo)".into());
        View {
            cat: Arc::new(cat),
            profile: None,
            inv: inv.map(Arc::new),
            manual: Arc::new(Manual::default()),
            market: crate::market::Market::for_tests(),
            foundry: HashSet::new(),
        }
    }

    fn plan_for(v: &View, uid: &str) -> Option<CraftPlan> {
        plan(v, &v.cat.items[uid])
    }

    /// The tree as indented "count name" lines.
    fn lines(n: &CraftNode, depth: usize, out: &mut Vec<String>) {
        out.push(format!("{}{} {}", "  ".repeat(depth), n.count, n.name));
        n.children.iter().for_each(|c| lines(c, depth + 1, out));
    }

    fn needs(p: &CraftPlan) -> Vec<String> {
        p.materials.iter().map(|m| format!("{} {}", m.count, m.name)).collect()
    }

    #[test]
    fn the_tree_goes_down_to_what_is_farmed() {
        let p = plan_for(&view(None), "/Split").unwrap();
        let mut out = Vec::new();
        lines(&p.tree, 0, &mut out);
        assert_eq!(
            out,
            [
                "1 Dark Split-Sword",
                "  1 Dual Skana",
                "    2 Skana",
                "      2 Skana Blueprint",
                "      2 Skana Blade",
                "        14 Alloy Plate",
                "      200 Alloy Plate",
                "    1 Dual Skana Blueprint",
                "  1 Dark Split-Sword Blueprint",
                "  2 Orokin Cell",
                "  3 Fieldron",
                "    20 Fieldron Sample",
            ],
            "two runs make three Fieldron; an Orokin Cell is farmed, whatever its recipe says"
        );
        assert_eq!(needs(&p), ["214 Alloy Plate", "3 Fieldron", "20 Fieldron Sample", "2 Orokin Cell"]);
        assert_eq!(p.credits.need, 1000 + 200 + 2 * (30 + 4) + 2 * 5);
        assert!(p.tree.children[0].have.is_none(), "nothing has been counted");
    }

    #[test]
    fn what_is_held_comes_off_the_total_but_not_off_the_recipe() {
        // One Skana, and a blueprint and a crafted blade for the other.
        let inv = Inventory {
            counts: [(BLADE, 1), (BLADE_BP, 1)].map(|(u, n)| (u.to_string(), n)).into_iter().collect(),
            equipment: [("/Skana".to_string(), Equipment { count: 1, xp: 0 })].into_iter().collect(),
            imported: 10.0,
            ..Inventory::default()
        };
        let p = plan_for(&view(Some(inv)), "/Split").unwrap();
        let skana = &p.tree.children[0].children[0];
        assert_eq!((skana.count, skana.have), (2, Some(1)));
        let blade = &skana.children[1];
        assert_eq!((blade.count, blade.have, blade.crafted), (2, Some(2), Some(1)), "a blueprint is not crafted");
        assert_eq!(needs(&p), ["100 Alloy Plate", "3 Fieldron", "20 Fieldron Sample", "2 Orokin Cell"]);
        assert_eq!(p.credits.need, 1000 + 200 + 30 + 2 * 5);
        // The Farming page's details say the same.
        let v = view(None);
        let task = tasks::detail(&v, "/Split", &HashSet::new()).unwrap();
        assert_eq!(task.credits.unwrap().need, plan_for(&v, "/Split").unwrap().credits.need);
        assert_eq!(task.materials.unwrap().len(), 4);
    }

    #[test]
    fn the_board_shares_crafted_resources_between_tasks() {
        // Two Fieldron held: the first task takes them and crafts its third, two to a run.
        let inv = Inventory {
            counts: [(FIELDRON.to_string(), 2)].into_iter().collect(),
            imported: 10.0,
            ..Inventory::default()
        };
        let mut v = view(Some(inv));
        let task = |uid: &str, target| crate::accounts::Task { uid: uid.into(), target, added: 1.0 };
        let goal = |n| Manual { tasks: vec![task("/Split", None), task(FIELDRON, Some(n))], ..Manual::default() };
        let samples = |v: &View| {
            let t = tasks::totals(v);
            let m = t.materials.into_iter().find(|m| m.uid == SAMPLE).unwrap();
            (m.need, m.uses.iter().map(|u| format!("{} {}", u.name, u.count)).collect::<Vec<_>>())
        };
        v.manual = Arc::new(goal(1));
        assert_eq!(samples(&v), (10, vec!["Dark Split-Sword 10".to_string()]), "one run makes two");
        v.manual = Arc::new(goal(2));
        assert_eq!(samples(&v), (20, vec!["Dark Split-Sword 10".to_string(), "Fieldron 10".to_string()]));
        let t = tasks::totals(&v);
        assert!(t.materials.iter().all(|m| m.crafted == (m.uid == FIELDRON)));
    }

    #[test]
    fn a_plain_recipe_has_no_tree_and_a_cycle_ends() {
        assert!(plan_for(&view(None), "/Plain").is_none());
        let p = plan_for(&view(None), "/Loop").unwrap();
        assert!(p.tree.children[0].children.is_empty());
        // Without the descriptions an Orokin Cell must not read as 50,000 Alloy Plate.
        let mut v = view(None);
        Arc::get_mut(&mut v.cat).unwrap().found_in.clear();
        assert!(plan_for(&v, "/Plain").is_none());
    }
}
