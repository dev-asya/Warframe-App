//! What an inventory holds that nothing needs any more: blueprints and parts of equipment that is
//! mastered (and, for a Warframe, fed to Helminth), and arcanes below their top rank once a copy
//! at that rank is held.
//!
//! Selling cannot be undone, so whatever the data does not settle is not marked: mastery that was
//! not read, a use that gives no mastery (the ephemera made from Ash Systems), a recipe or a
//! market list that is not there.

use std::collections::{HashMap, HashSet};

use crate::standing;
use crate::views::View;

pub struct Selling<'a> {
    view: &'a View,
    /// Anything -> what is made with it: a blueprint's result, and whatever consumes it.
    uses: HashMap<&'a str, HashSet<&'a str>>,
    /// What a recipe makes -> its blueprints.
    blueprints: HashMap<&'a str, Vec<&'a str>>,
    /// On the farming board, pinned to the Overview, or taken by a syndicate rank still ahead.
    wanted: HashSet<&'a str>,
    /// Everything that can rule a part out is loaded: recipes, syndicates, the market's items.
    parts_known: bool,
}

impl<'a> Selling<'a> {
    pub fn new(view: &'a View) -> Selling<'a> {
        let cat = &*view.cat;
        let mut uses: HashMap<&str, HashSet<&str>> = HashMap::new();
        let mut blueprints: HashMap<&str, Vec<&str>> = HashMap::new();
        for (blueprint, r) in &cat.part_recipes {
            blueprints.entry(&r.result).or_default().push(blueprint);
            for uid in r.ingredients.iter().map(|n| n.uid.as_str()).chain([blueprint.as_str()]) {
                uses.entry(uid).or_default().insert(&r.result);
            }
        }
        for it in cat.items.values() {
            for c in &it.components {
                uses.entry(&c.uid).or_default().insert(&it.uid);
            }
        }
        for craft in &cat.crafts {
            for n in &craft.needs {
                uses.entry(&n.uid).or_default().insert(&craft.uid);
            }
        }
        let manual = &view.manual;
        let mut wanted: HashSet<&str> =
            manual.tasks.iter().map(|t| t.uid.as_str()).chain(manual.pinned.iter().map(String::as_str)).collect();
        for (tag, s) in &cat.syndicates.list {
            let Some(climb) = standing::climb(view, tag) else { continue };
            let ahead = s.ranks.iter().filter(|r| !climb.known || r.level > climb.title);
            wanted.extend(ahead.flat_map(|r| &r.items).map(|(uid, _)| uid.as_str()));
        }
        let parts_known = cat.recipes_available && !cat.syndicates.list.is_empty() && view.market.has_items();
        Selling { view, uses, blueprints, wanted, parts_known }
    }

    /// How many of the `count` held of `uid` are safe to sell.
    pub fn safe(&self, uid: &str, count: i64) -> i64 {
        if self.view.cat.inventory.get(uid).is_some_and(|e| e.kind == "Arcanes") {
            self.spare_arcanes(uid)
        } else if self.spare_part(uid) {
            count
        } else {
            0
        }
    }

    /// The copies below the top rank, once one at the top rank is held. Every copy at the top
    /// rank stays: two can be in use at once.
    fn spare_arcanes(&self, uid: &str) -> i64 {
        let view = self.view;
        let Some(top) = view.cat.inventory.get(uid).filter(|e| !e.hidden).and_then(|e| e.rank).filter(|r| *r > 0)
        else {
            return 0;
        };
        if self.wanted.contains(uid) || view.hand_counted(uid) {
            return 0;
        }
        let Some(ranks) = view.inv.as_ref().and_then(|i| i.upgrades.as_ref()).and_then(|u| u.get(uid)) else {
            return 0;
        };
        let below = ranks.iter().filter(|r| **r < top).count();
        if below == ranks.len() { 0 } else { view.held_stack(uid) + below as i64 }
    }

    /// Whether `uid` is a blueprint or part that cannot be traded and is not of prime equipment,
    /// with everything it goes into, down the chains, mastered and not wanted.
    fn spare_part(&self, uid: &str) -> bool {
        let cat = &self.view.cat;
        let part = |u: &str| cat.part_alias.contains_key(u);
        let recipe = cat.part_recipes.get(uid);
        let is_part = part(uid) || recipe.is_some_and(|r| cat.items.contains_key(&r.result) || part(&r.result));
        self.parts_known
            && is_part
            && !cat.items.contains_key(uid)
            && !self.view.hand_counted(uid)
            && !self.tradable(uid)
            && self.all_mastered(uid)
    }

    /// Whether it can be traded, or may be: a recipe that does not say counts as one that can. A
    /// crafted part goes by its blueprint, one that drops ready-made by the blueprint of what it
    /// is for (the stock of a Strun Wraith).
    fn tradable(&self, uid: &str) -> bool {
        let (cat, market) = (&self.view.cat, &self.view.market);
        let recipes = |made: &str| self.blueprints.get(made).into_iter().flatten().copied().collect::<Vec<_>>();
        let mut same = self.view.twins(uid);
        same.push(uid);
        same.extend(recipes(uid));
        let name = cat.part_alias.get(uid).and_then(|c| cat.parts.get(c)).map(|p| p.name.as_str());
        if same.iter().any(|u| market.slug_for(Some(u), None, name).is_some()) {
            return true;
        }
        if !same.iter().any(|u| cat.part_recipes.contains_key(*u)) {
            same = same.iter().filter_map(|u| self.uses.get(u)).flatten().flat_map(|made| recipes(made)).collect();
        }
        same.iter().any(|u| cat.part_recipes.get(*u).is_some_and(|r| r.tradable != Some(false)))
    }

    fn all_mastered(&self, uid: &str) -> bool {
        let cat = &self.view.cat;
        let mut seen: HashSet<&str> = HashSet::new();
        // What is still to look at, and whether only parts lie between it and `uid`.
        let mut todo = vec![(uid, true)];
        let mut mastered = false;
        while let Some((uid, direct)) = todo.pop() {
            if !seen.insert(uid) {
                continue;
            }
            if self.wanted.contains(uid) {
                return false;
            }
            if let Some(it) = cat.items.get(uid) {
                if (direct && (it.is_prime || it.name.contains("Prime")))
                    || self.view.item_status(it).status != "mastered"
                    || crate::helminth::still_to_feed(self.view, uid)
                {
                    return false;
                }
                mastered = true;
                todo.extend(self.uses.get(uid).into_iter().flatten().map(|u| (*u, false)));
                continue;
            }
            // A blueprint and its crafted part go the same way.
            let mut same = self.view.twins(uid);
            same.push(uid);
            if same.iter().any(|u| self.wanted.contains(u)) {
                return false;
            }
            let next: Vec<&str> =
                same.iter().filter_map(|u| self.uses.get(u)).flatten().copied().filter(|u| !same.contains(u)).collect();
            // Made for something that gives no mastery, so nothing says it is done with.
            if next.is_empty() {
                return false;
            }
            todo.extend(next.into_iter().map(|u| (u, direct)));
        }
        mastered
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use indexmap::IndexMap;
    use serde_json::json;

    use super::*;
    use crate::accounts::{Manual, Task};
    use crate::gamedata;
    use crate::market::Market;
    use crate::sources::{Affiliation, Inventory, Standing};

    const ENERGIZE: &str = "/Lotus/Upgrades/CosmeticEnhancers/Utility/EnergyOnKill";

    fn bp(name: &str) -> String {
        format!("/Lotus/Types/Recipes/Weapons/{name}Blueprint")
    }
    fn part(name: &str) -> String {
        format!("/Lotus/Types/Recipes/Weapons/WeaponParts/{name}")
    }

    /// Lato goes into Bolto, Bolto into Akbolto. Ash's Systems also make an ephemera. The Bolto's
    /// barrel is crafted from a blueprint; a rank of the Necraloid takes the Lato's barrel.
    fn view(mastered: &[&str]) -> View {
        let weapon = |name: &str, parts: Vec<(String, i64)>| {
            let parts: Vec<_> = parts.iter().map(|(u, n)| json!({"uniqueName": u, "itemCount": n})).collect();
            json!({"uniqueName": format!("/{}", name.replace(' ', "")), "name": name, "masterable": true,
                   "isPrime": name == "Lex Prime", "components": parts})
        };
        let recipe = |result: &str, needs: &[&str], tradable: serde_json::Value| {
            let needs: Vec<_> = needs.iter().map(|u| json!({"ItemType": u, "ItemCount": 1})).collect();
            json!({"resultType": result, "ingredients": needs, "tradable": tradable})
        };
        let (barrel, systems) = (part("BoltoBarrelComponent"), part("AshSystemsComponent"));
        let mut cat = gamedata::build(&IndexMap::from([
            (
                "Secondary".to_string(),
                json!([
                    weapon("Lato", vec![(bp("Lato"), 1), (part("LatoBarrel"), 1)]),
                    weapon("Bolto", vec![(bp("Bolto"), 1), (barrel.clone(), 1), ("/Lato".into(), 1)]),
                    weapon("Akbolto", vec![(bp("Akbolto"), 1), ("/Bolto".into(), 2)]),
                    weapon("Ash", vec![(bp("Ash"), 1), (systems.clone(), 1)]),
                    weapon("Lex Prime", vec![(bp("LexPrime"), 1)]),
                    // Some new prime weapons lack the flag.
                    weapon("Sagek Prime", vec![(bp("SagekPrime"), 1)]),
                    weapon("Karak Wraith", vec![(bp("KarakWraith"), 1), (part("KarakWraithStock"), 1)]),
                    weapon("Brysko", vec![(bp("Brysko"), 1)]),
                ]),
            ),
            (
                "ExportRecipes".to_string(),
                json!({
                    bp("Lato"): recipe("/Lato", &[], json!(false)),
                    bp("Bolto"): recipe("/Bolto", &["/Lato", &barrel], json!(false)),
                    part("BoltoBarrelBlueprint"): recipe(&barrel, &[], json!(false)),
                    bp("Akbolto"): recipe("/Akbolto", &["/Bolto"], json!(false)),
                    bp("Ash"): recipe("/Ash", &[&systems], json!(false)),
                    bp("Smoke"): recipe("/Ephemera", &[&systems], json!(false)),
                    bp("LexPrime"): recipe("/LexPrime", &[], json!(false)),
                    bp("SagekPrime"): recipe("/SagekPrime", &[], json!(false)),
                    bp("KarakWraith"): recipe("/KarakWraith", &[], json!(true)),
                    bp("Brysko"): recipe("/Brysko", &[], json!(null)),
                    bp("Forma"): recipe("/Forma", &[], json!(false)),
                }),
            ),
        ]));
        let syndicate = json!({"NecraloidSyndicate": {"titles": [
            {"level": 1, "sacrifice": {"credits": 1, "items": [{"ItemType": part("LatoBarrel"), "ItemCount": 1}]}}]}});
        cat.syndicates = standing::build(&syndicate, &json!({}));
        let arcanes = json!({ENERGIZE: {"name": "/Lang/Arc", "fusionLimit": 5}});
        cat.inventory = crate::inventory::index(
            &[("ExportArcanes.json", &arcanes)],
            None,
            &json!({"/Lang/Arc": "Arcane Energize"}),
        );
        let market = Market::for_tests();
        market.set_items(&json!({"data": [{"slug": "lex_prime_set", "i18n": {"en": {"name": "Lex Prime Set"}}}]}));
        View {
            cat: Arc::new(cat),
            profile: None,
            inv: Some(Arc::new(Inventory { imported: 10.0, ..Inventory::default() })),
            manual: Arc::new(Manual {
                mastered: mastered.iter().map(|u| (u.to_string(), 1.0)).collect(),
                ..Manual::default()
            }),
            market,
            foundry: HashSet::new(),
        }
    }

    fn safe(v: &View, uid: &str) -> i64 {
        Selling::new(v).safe(uid, 3)
    }

    const ALL: [&str; 8] =
        ["/SagekPrime", "/Lato", "/Bolto", "/Akbolto", "/Ash", "/LexPrime", "/KarakWraith", "/Brysko"];

    #[test]
    fn a_blueprint_goes_once_everything_down_its_chain_is_mastered() {
        assert_eq!(safe(&view(&[]), &bp("Akbolto")), 0, "not mastered, or not known");
        assert_eq!(safe(&view(&["/Akbolto"]), &bp("Akbolto")), 3);
        assert_eq!(safe(&view(&["/Lato"]), &bp("Lato")), 0);
        assert_eq!(safe(&view(&["/Lato", "/Bolto"]), &bp("Lato")), 0, "the Akbolto takes a Bolto, that a Lato");
        assert_eq!(safe(&view(&["/Lato", "/Akbolto"]), &bp("Lato")), 0);
        let v = view(&ALL);
        for uid in [bp("Lato"), bp("Bolto"), part("BoltoBarrelBlueprint"), part("BoltoBarrelComponent"), bp("Ash")] {
            assert_eq!(safe(&v, &uid), 3, "{uid}");
        }
    }

    #[test]
    fn what_the_data_does_not_settle_stays() {
        let v = view(&ALL);
        assert_eq!(safe(&v, &part("AshSystemsComponent")), 0, "an ephemera takes it too");
        assert_eq!(safe(&v, &bp("LexPrime")), 0, "prime");
        assert_eq!(safe(&v, &bp("SagekPrime")), 0, "prime by name");
        assert_eq!(safe(&v, &bp("KarakWraith")), 0, "can be traded");
        assert_eq!(safe(&v, &part("KarakWraithStock")), 0, "drops ready-made, for something traded");
        assert_eq!(safe(&v, &bp("Brysko")), 0, "the recipe does not say whether it can be traded");
        assert_eq!(safe(&v, &bp("Forma")), 0, "gives no mastery");
        assert_eq!(safe(&v, "/Lato"), 0, "equipment itself");
        assert_eq!(safe(&v, "/Unknown"), 0);
        let mut v = view(&ALL);
        v.market.set_items(&json!({"data": [{"slug": "bolto_blueprint", "gameRef": bp("Bolto")}]}));
        assert_eq!(safe(&v, &bp("Bolto")), 0, "on the market");
        v.market.set_items(&json!({"data": [{"slug": "ash_blueprint", "i18n": {"en": {"name": "Ash Blueprint"}}}]}));
        assert_eq!(safe(&v, &bp("Ash")), 0, "on the market, by name");
        v.market = Market::for_tests();
        assert_eq!(safe(&v, &bp("Lato")), 0, "the market's items are not loaded");
        let mut v = view(&ALL);
        Arc::get_mut(&mut v.cat).unwrap().recipes_available = false;
        assert_eq!(safe(&v, &bp("Lato")), 0);
    }

    #[test]
    fn a_warframes_parts_stay_until_helminth_was_fed_it() {
        let mut v = view(&ALL);
        let ash = crate::helminth::Frame { uid: "/Ash".into(), name: "Ash".into(), abilities: vec![], cost: vec![] };
        Arc::get_mut(&mut v.cat).unwrap().helminth.frames.push(ash);
        assert_eq!(safe(&v, &bp("Ash")), 0, "mastered, but not known to be fed");
        assert_eq!(safe(&v, &bp("Bolto")), 3, "no Warframe");
        Arc::make_mut(&mut v.manual).fed.insert("/Ash".into(), 20.0);
        assert_eq!(safe(&v, &bp("Ash")), 3);
    }

    #[test]
    fn what_is_pinned_or_a_rank_takes_stays() {
        let task = |uid: &str| {
            let mut v = view(&ALL);
            Arc::make_mut(&mut v.manual).tasks.push(Task { uid: uid.into(), ..Task::default() });
            v
        };
        assert_eq!(safe(&task("/Akbolto"), &bp("Lato")), 0);
        assert_eq!(safe(&task("/Akbolto"), &bp("Ash")), 3);
        let mut v = view(&ALL);
        Arc::make_mut(&mut v.manual).pinned.push(part("BoltoBarrelComponent"));
        assert_eq!(safe(&v, &part("BoltoBarrelBlueprint")), 0);

        let mut v = view(&ALL);
        assert_eq!(safe(&v, &part("LatoBarrel")), 0, "the rank is ahead, or not known");
        let at = |title| Standing {
            syndicates: IndexMap::from([("NecraloidSyndicate".to_string(), Affiliation { standing: 0, title })]),
            ..Standing::default()
        };
        Arc::make_mut(v.inv.as_mut().unwrap()).standing = Some(at(0));
        assert_eq!(safe(&v, &part("LatoBarrel")), 0);
        Arc::make_mut(v.inv.as_mut().unwrap()).standing = Some(at(1));
        assert_eq!(safe(&v, &part("LatoBarrel")), 3, "the rank is reached");
    }

    #[test]
    fn arcanes_below_the_top_rank_go_once_one_is_there() {
        let mut v = view(&[]);
        let mut hold = |unranked: i64, ranks: Option<Vec<i64>>| {
            let inv = Arc::make_mut(v.inv.as_mut().unwrap());
            inv.counts.insert(ENERGIZE.into(), unranked);
            inv.upgrades = ranks.map(|r| IndexMap::from([(ENERGIZE.to_string(), r)]));
            safe(&v, ENERGIZE)
        };
        assert_eq!(hold(7, None), 0, "ranks were not read");
        assert_eq!(hold(30, Some(vec![])), 0);
        assert_eq!(hold(7, Some(vec![4, 0])), 0, "no copy at the top rank");
        assert_eq!(hold(7, Some(vec![5])), 7);
        assert_eq!(hold(7, Some(vec![5, 2, 5])), 8, "both copies at the top rank stay");
        assert_eq!(hold(0, Some(vec![5])), 0);
        assert_eq!(hold(7, Some(vec![5])), 7);
        Arc::make_mut(&mut v.manual).tasks.push(Task { uid: ENERGIZE.into(), ..Task::default() });
        assert_eq!(safe(&v, ENERGIZE), 0, "on the farming board");
    }
}
