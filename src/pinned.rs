//! The farming board over the game: what the tasks closest to done still miss, and where to go
//! for it. Put up and taken down with a hotkey; `overlay` draws it.

use crate::suggestions;
use crate::tasks;
use crate::views::View;

/// More would cover too much of the game.
const GOALS: usize = 5;
const MISSING: usize = 4;

/// Something still missing, and how many.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub count: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub name: String,
    pub missing: Vec<Line>,
    /// Missing things not listed.
    pub more: usize,
}

/// Where to go next, and what is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Next {
    pub place: String,
    pub items: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PinnedList {
    pub goals: Vec<Goal>,
    /// Unfinished tasks not listed.
    pub more: usize,
    /// Tasks that are done.
    pub ready: Vec<String>,
    pub next: Option<Next>,
    /// Said instead of a list.
    pub message: Option<&'static str>,
}

fn cut<T>(mut list: Vec<T>, max: usize) -> (Vec<T>, usize) {
    let more = list.len().saturating_sub(max);
    list.truncate(max);
    (list, more)
}

pub fn list(view: &View) -> PinnedList {
    let say = |text| PinnedList { message: Some(text), ..PinnedList::default() };
    if view.cat.loaded_at.is_none() {
        return say("The game data is still loading.");
    }
    if view.manual.tasks.is_empty() {
        return say("Nothing is pinned yet: add tasks on the Farming page.");
    }
    let s = suggestions::suggest(view);
    let mut goals: Vec<Goal> = s
        .goals
        .into_iter()
        .map(|g| {
            let missing = g
                .missing
                .into_iter()
                .map(|m| Line { name: if m.craft { format!("Craft {}", m.name) } else { m.name }, count: m.count })
                .collect();
            let (missing, more) = cut(missing, MISSING);
            Goal { name: g.name, missing, more }
        })
        .collect();
    let mut ready = Vec::new();
    for t in tasks::board(view).tasks {
        if t.state == "done" {
            ready.push(t.name);
        } else if matches!(t.kind, "mod" | "arcane") {
            // Copies are no material of anything: the suggestions leave these out.
            let copies = Line { name: "Copies".into(), count: (t.need - t.have).max(1) };
            goals.push(Goal { name: t.name, missing: vec![copies], more: 0 });
        }
    }
    let (goals, more) = cut(goals, GOALS);
    let next = s
        .places
        .into_iter()
        .next()
        .map(|p| Next { place: p.place, items: cut(p.items.into_iter().map(|i| i.name).collect(), MISSING).0 });
    PinnedList { goals, more, ready, next, message: None }
}

/// A list as a board might give it, for the tests and the screenshots.
#[cfg(test)]
pub fn sample() -> PinnedList {
    let goal = |name: &str, missing: &[(&str, i64)], more| Goal {
        name: name.into(),
        missing: missing.iter().map(|(n, c)| Line { name: n.to_string(), count: *c }).collect(),
        more,
    };
    PinnedList {
        goals: vec![
            goal("The Holdfasts, Guardian", &[("Voidplume Crest", 3), ("Entrati Lanthorn", 10)], 0),
            goal("Necraloid, Clearance: Agnesis", &[("Orokin Orientation Matrix", 4), ("Father Token", 20)], 0),
            goal("Rhino", &[("Rhino Chassis", 1), ("Circuits", 700), ("Neurodes", 2), ("Polymer Bundle", 1250)], 3),
        ],
        more: 2,
        ready: vec!["Cavia".into()],
        next: Some(Next { place: "Zariman".into(), items: vec!["Voidplume Crest".into(), "Entrati Lanthorn".into()] }),
        message: None,
    }
}
