//! Which held relic to take into a fissure: what one opening of each is worth on average, in
//! platinum and in ducats, at the refinement it is held in. `services::relic_screen` finds out when
//! the game asks for a relic, `overlay` draws the list.

use std::cmp::Ordering;

use crate::difflib::py_round;
use crate::gamedata;
use crate::views::View;
use crate::world;

/// The relics worth the most platinum, and how many more for the ducats.
const BY_PLATINUM: usize = 6;
const BY_DUCATS: usize = 2;

/// A held relic at one refinement. The values are for the player's own relic alone: what the
/// squad's relics add is the same whichever is taken.
#[derive(Clone, Debug, PartialEq)]
pub struct RelicChoice {
    pub name: String,
    pub refinement: String,
    pub held: i64,
    /// Chance times lowest listing, summed over the rewards; None while no price is known.
    pub platinum: Option<f64>,
    /// Some reward that can be sold has no price yet, so the platinum is at least that much.
    pub partial: bool,
    pub ducats: Option<f64>,
    /// How many of its rewards an unfinished set still needs.
    pub needs: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RelicAdvice {
    /// The tier the fissure takes; None when it takes any or could not be told.
    pub era: Option<String>,
    /// Most platinum first.
    pub best: Vec<RelicChoice>,
    /// Those worth more ducats than any relic in `best`.
    pub ducats: Vec<RelicChoice>,
    /// Said instead of a list.
    pub message: Option<String>,
}

/// Highest first, unknown last.
fn down(a: Option<f64>, b: Option<f64>) -> Ordering {
    b.unwrap_or(-1.0).total_cmp(&a.unwrap_or(-1.0))
}

/// The held relics a fissure of tier `era` takes (`Omnia`: any but Requiem; None: any at all),
/// best first. Missing and old prices are asked for on the way.
pub fn advise(view: &View, era: Option<&str>) -> RelicAdvice {
    let shown_era = era.filter(|e| *e != "Omnia").map(str::to_owned);
    let say = |text: String| RelicAdvice { era: shown_era.clone(), message: Some(text), ..Default::default() };
    if view.cat.loaded_at.is_none() {
        return say("The game data is still loading.".into());
    }
    let open = era.map(|e| std::collections::HashSet::from([e.to_string()]));
    let needed = view.needed_parts();
    let ducats_known = view.market.has_items();
    let mut choices = Vec::new();
    for (name, relic) in &view.cat.relics {
        if open.as_ref().is_some_and(|open| !world::fissure_takes(open, &relic.era)) {
            continue;
        }
        let held: Vec<(&String, i64)> =
            relic.uids.iter().map(|(r, uid)| (r, view.count(uid))).filter(|(_, n)| *n > 0).collect();
        if held.is_empty() {
            continue;
        }
        let rewards: Vec<_> = relic
            .rewards
            .iter()
            .map(|r| {
                let part = view.cat.parts.get(&r.uid);
                let slug = view.market.slug_for(
                    Some(&r.uid),
                    r.slug.as_deref().or_else(|| part.and_then(|p| p.slug.as_deref())),
                    Some(&r.name),
                );
                let price = slug.as_deref().map(|s| {
                    let cached = view.market.price(Some(s), true);
                    if cached.is_none() {
                        // The player is choosing now: ahead of the prices the pages wait for.
                        view.market.request(s, true);
                    }
                    cached
                });
                (r, price, view.market.ducats(slug.as_deref()))
            })
            .collect();
        let needs =
            relic.rewards.iter().filter(|r| needed.get(&r.uid).is_some_and(|n| *n > view.count(&r.uid))).count();
        for (refinement, held) in held {
            let (mut platinum, mut ducats, mut priced, mut partial) = (0.0, 0.0, false, false);
            let mut known = !rewards.is_empty();
            for (r, price, worth) in &rewards {
                let Some(chance) = r.chance.get(refinement).copied().flatten() else {
                    known = false;
                    break;
                };
                match price {
                    // Forma and the like cannot be sold.
                    None => {}
                    Some(Some(p)) => {
                        priced = true;
                        platinum += chance / 100.0 * p.sell.unwrap_or(0) as f64;
                    }
                    Some(None) => partial = true,
                }
                ducats += chance / 100.0 * worth.unwrap_or(0) as f64;
            }
            choices.push(RelicChoice {
                name: name.clone(),
                refinement: refinement.clone(),
                held,
                platinum: (known && priced).then(|| py_round(platinum, 1)),
                partial,
                ducats: (known && ducats_known).then(|| py_round(ducats, 1)),
                needs,
            });
        }
    }
    if choices.is_empty() {
        let kind = shown_era.as_deref().map_or(String::new(), |e| format!("{e} "));
        return say(if view.inv.is_some() {
            format!("You hold no {kind}relics.")
        } else {
            "Your relics are not known yet: turn on the memory scan in Settings or import an inventory.".into()
        });
    }
    let refined = |r: &str| gamedata::REFINEMENTS.iter().position(|x| *x == r).unwrap_or(0);
    // Of equal ones the least refined: it cost no Void Traces.
    let settle = |a: &RelicChoice, b: &RelicChoice| {
        a.name.cmp(&b.name).then_with(|| refined(&a.refinement).cmp(&refined(&b.refinement)))
    };
    choices
        .sort_by(|a, b| down(a.platinum, b.platinum).then_with(|| down(a.ducats, b.ducats)).then_with(|| settle(a, b)));
    let mut rest = choices.split_off(choices.len().min(BY_PLATINUM));
    let most = choices.iter().filter_map(|c| c.ducats).fold(0.0, f64::max);
    rest.retain(|c| c.ducats.is_some_and(|d| d > most));
    rest.sort_by(|a, b| down(a.ducats, b.ducats).then_with(|| down(a.platinum, b.platinum)).then_with(|| settle(a, b)));
    rest.truncate(BY_DUCATS);
    RelicAdvice { era: shown_era, best: choices, ducats: rest, message: None }
}

/// A list as a fissure might get it, for the tests and the screenshots.
#[cfg(test)]
pub fn sample() -> RelicAdvice {
    let choice = |name: &str, refinement: &str, held, platinum, ducats, needs| RelicChoice {
        name: name.into(),
        refinement: refinement.into(),
        held,
        platinum: Some(platinum),
        partial: false,
        ducats: Some(ducats),
        needs,
    };
    RelicAdvice {
        era: Some("Axi".into()),
        best: vec![
            choice("Axi L4", "Radiant", 2, 21.4, 46.5, 1),
            choice("Axi A13", "Intact", 5, 14.2, 27.0, 0),
            choice("Axi S8", "Flawless", 1, 11.8, 38.1, 2),
            choice("Axi N11", "Intact", 12, 9.6, 31.4, 0),
            RelicChoice { partial: true, ..choice("Axi K7", "Intact", 3, 7.9, 24.8, 0) },
            choice("Axi V9", "Exceptional", 4, 7.1, 29.9, 0),
        ],
        ducats: vec![choice("Axi E2", "Radiant", 1, 4.3, 52.7, 0)],
        message: None,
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
    use crate::market::Market;
    use crate::sources::Inventory;

    /// Axi A1 and Lith B2 drop a dear part and a cheap one worth more ducats, and Forma.
    fn view(held: &[(&str, i64)]) -> View {
        let relic = |uid: &str, name: &str, dear: f64, cheap: f64| {
            let reward = |uid: &str, name: &str, chance: f64| json!({"rarity": "Rare", "chance": chance, "item": {"uniqueName": uid, "name": name}});
            json!({"uniqueName": uid, "name": name, "vaulted": false, "rewards": [
                reward("/Dear", "Ash Prime Blueprint", dear), reward("/Cheap", "Bo Prime Handle", cheap),
                reward("/Forma", "Forma Blueprint", 100.0 - dear - cheap)]})
        };
        let mut cat = gamedata::build(&IndexMap::from([(
            "Relics".to_string(),
            json!([
                relic("/R/A1I", "Axi A1 Intact", 2.0, 11.0),
                relic("/R/A1R", "Axi A1 Radiant", 10.0, 20.0),
                relic("/R/A2I", "Axi A2 Intact", 1.0, 50.0),
                relic("/R/B2I", "Lith B2 Intact", 25.0, 25.0),
                relic("/R/C3I", "Requiem C3 Intact", 25.0, 25.0),
            ]),
        )]));
        cat.loaded_at = Some(1.0);
        let market = Market::for_tests();
        market.set_items(&json!({"data": [
            {"slug": "dear", "gameRef": "/Dear", "ducats": 15, "i18n": {"en": {"name": "Ash Prime Blueprint"}}},
            {"slug": "cheap", "gameRef": "/Cheap", "ducats": 100, "i18n": {"en": {"name": "Bo Prime Handle"}}},
        ]}));
        let counts = held.iter().map(|(u, n)| (u.to_string(), *n)).collect();
        View {
            cat: Arc::new(cat),
            profile: None,
            inv: Some(Arc::new(Inventory { counts, ..Inventory::default() })),
            manual: Arc::new(Manual::default()),
            market,
            foundry: HashSet::new(),
        }
    }

    fn lines(list: &[RelicChoice]) -> Vec<String> {
        let n = |v: Option<f64>| v.map_or("?".into(), |v| v.to_string());
        list.iter()
            .map(|c| format!("{} {} x{} {}p {}d", c.name, c.refinement, c.held, n(c.platinum), n(c.ducats)))
            .collect()
    }

    #[test]
    fn held_relics_are_valued_at_the_refinement_they_are_held_in() {
        let v = view(&[("/R/A1I", 3), ("/R/A1R", 1), ("/R/A2I", 2), ("/R/B2I", 9)]);
        v.market.set_price("dear", Some(50));
        v.market.set_price("cheap", Some(2));
        let a = advise(&v, Some("Axi"));
        // Radiant: 10% of 50 and 20% of 2; 10% of 15 ducats and 20% of 100. Forma adds nothing.
        assert_eq!(
            lines(&a.best),
            ["Axi A1 Radiant x1 5.4p 21.5d", "Axi A2 Intact x2 1.5p 50.1d", "Axi A1 Intact x3 1.2p 11.3d"]
        );
        assert!(a.ducats.is_empty() && a.best.iter().all(|c| !c.partial));
        assert_eq!((a.era.as_deref(), a.message), (Some("Axi"), None));
        // An Omnia fissure takes every tier but Requiem; without a tier nothing is left out.
        let v = view(&[("/R/A1I", 1), ("/R/B2I", 1), ("/R/C3I", 1)]);
        let names = |era| advise(&v, era).best.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(Some("Omnia")).len(), 2);
        assert_eq!(names(None).len(), 3);
        assert_eq!(advise(&v, Some("Omnia")).era, None);
    }

    #[test]
    fn a_price_still_missing_is_said_and_asked_for() {
        let v = view(&[("/R/A1R", 1)]);
        let a = advise(&v, None);
        assert_eq!(lines(&a.best), ["Axi A1 Radiant x1 ?p 21.5d"]);
        assert_eq!(v.market.pending(), 2);
        v.market.set_price("dear", Some(50));
        let a = advise(&v, None);
        assert_eq!((a.best[0].platinum, a.best[0].partial), (Some(5.0), true));
        // Nobody sells the other one: known, and worth nothing.
        v.market.set_price("cheap", None);
        assert!(!advise(&v, None).best[0].partial);
    }

    #[test]
    fn nothing_to_take_is_said() {
        let v = view(&[("/R/B2I", 1)]);
        assert_eq!(advise(&v, Some("Axi")).message.as_deref(), Some("You hold no Axi relics."));
        let none = View { inv: None, ..view(&[]) };
        assert!(advise(&none, Some("Axi")).message.unwrap().contains("memory scan"));
    }
}
