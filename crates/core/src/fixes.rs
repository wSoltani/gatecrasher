//! Guided fixes from the community's troubleshooting guide: resetting the game's settings,
//! verifying its files in the store, and finding a problem mod by switching mods off in halves.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::game::{Edition, Store};
use crate::library::{ALIEN_HUNTERS_HIGHLANDER, Mod, highlander};

/// A fix in progress. Each game has at most one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GuidedFix {
    Reset(Reset),
    #[serde(rename_all = "camelCase")]
    Verify {
        store: Store,
    },
    Search(Search),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reset {
    pub step: ResetStep,
    /// The mods that were on; they go back on for the last start.
    pub saved: Vec<String>,
    /// Where the old settings folder was moved to; `None` when there was none.
    pub backup: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResetStep {
    /// Start once with no mods, so the game makes its settings anew.
    NoMods,
    /// Start again with no mods and set the game's options.
    Options,
    /// Start with the mods back on.
    WithMods,
    Done,
}

impl ResetStep {
    /// The step after a game session ended during this one.
    pub fn next(self) -> Self {
        match self {
            Self::NoMods => Self::Options,
            Self::Options => Self::WithMods,
            Self::WithMods | Self::Done => Self::Done,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Search {
    /// The mods that were on; they go back on at the end.
    pub saved: Vec<String>,
    /// Mods that stay on in every round: the Highlander and its parts.
    pub kept: Vec<String>,
    /// Mods one of which causes the problem.
    pub suspects: Vec<String>,
    /// The suspects that are on in this round.
    pub testing: Vec<String>,
    /// What each mod needs on, by lower-cased DLC name.
    pub needs: HashMap<String, Vec<String>>,
    pub round: u32,
    pub rounds: u32,
    /// Where the saves and the character pool were copied to.
    pub backup: Option<PathBuf>,
}

impl Search {
    /// Starts a search over the mods that are on. `None` when fewer than two can be switched off.
    pub fn start(
        edition: Edition,
        saved: Vec<String>,
        mods: &[Mod],
        backup: Option<PathBuf>,
    ) -> Option<Self> {
        let core = [highlander(edition), ALIEN_HUNTERS_HIGHLANDER];
        let (kept, suspects): (Vec<String>, Vec<String>) =
            saved.iter().cloned().partition(|name| core.iter().any(|core| core.eq_ignore_ascii_case(name)));
        if suspects.len() < 2 {
            return None;
        }
        let mut search = Self {
            needs: needs(&saved, mods),
            saved,
            kept,
            suspects,
            testing: Vec::new(),
            round: 0,
            rounds: 0,
            backup,
        };
        search.next_round();
        Some(search)
    }

    /// The one mod left, once the search has found it.
    pub fn found(&self) -> Option<&str> {
        (self.suspects.len() == 1).then(|| self.suspects[0].as_str())
    }

    /// Narrows the suspects with what the last start showed.
    pub fn answer(&mut self, still_happens: bool) {
        if self.found().is_some() {
            return;
        }
        let testing: HashSet<String> = self.testing.iter().map(|name| name.to_lowercase()).collect();
        self.suspects.retain(|name| testing.contains(&name.to_lowercase()) == still_happens);
        self.next_round();
    }

    /// The mods to turn on for this round: the tested suspects, the kept mods and what they need.
    pub fn enabled(&self) -> Vec<String> {
        if self.found().is_some() {
            return self.saved.clone();
        }
        let wanted = self.closure(self.kept.iter().chain(&self.testing));
        self.saved.iter().filter(|name| wanted.contains(&name.to_lowercase())).cloned().collect()
    }

    fn next_round(&mut self) {
        self.round += 1;
        self.rounds = self.round + rounds_for(self.suspects.len()) - 1;
        if self.found().is_some() {
            self.testing.clear();
            return;
        }
        self.testing = self.half();
    }

    /// About half of the suspects, so that what they need doesn't pull in all the others.
    fn half(&self) -> Vec<String> {
        let target = self.suspects.len().div_ceil(2);
        let mut order: Vec<(usize, &String)> =
            self.suspects.iter().map(|name| (self.closure(std::iter::once(name)).len(), name)).collect();
        order.sort_by_key(|(size, _)| *size);

        let suspects: HashSet<String> = self.suspects.iter().map(|name| name.to_lowercase()).collect();
        let mut picked: Vec<&String> = Vec::new();
        let mut testing: HashSet<String> = HashSet::new();
        for (_, name) in order {
            if testing.contains(&name.to_lowercase()) {
                continue;
            }
            let with: HashSet<String> = self
                .closure(picked.iter().copied().chain(std::iter::once(name)))
                .into_iter()
                .filter(|lowered| suspects.contains(lowered))
                .collect();
            if with.len() == suspects.len() {
                continue;
            }
            picked.push(name);
            testing = with;
            if testing.len() >= target {
                break;
            }
        }
        if testing.is_empty() {
            // Mods that need each other all round: test half of them, needs or not.
            return self.suspects[..target].to_vec();
        }
        self.suspects.iter().filter(|name| testing.contains(&name.to_lowercase())).cloned().collect()
    }

    /// The given mods and everything they need, lower-cased.
    fn closure<'a>(&self, names: impl IntoIterator<Item = &'a String>) -> HashSet<String> {
        let mut found = HashSet::new();
        let mut queue: Vec<String> = names.into_iter().map(|name| name.to_lowercase()).collect();
        while let Some(name) = queue.pop() {
            if found.insert(name.clone()) {
                queue.extend(self.needs.get(&name).into_iter().flatten().cloned());
            }
        }
        found
    }
}

/// How many more starts it takes to narrow `suspects` mods down to one.
fn rounds_for(suspects: usize) -> u32 {
    suspects.max(1).next_power_of_two().trailing_zeros()
}

/// What each mod that is on needs on with it, among the mods that are on, by lower-cased name.
fn needs(saved: &[String], mods: &[Mod]) -> HashMap<String, Vec<String>> {
    let on: HashSet<String> = saved.iter().map(|name| name.to_lowercase()).collect();
    let on_mods: Vec<&Mod> =
        mods.iter().filter(|found| on.contains(&found.dlc_name.to_lowercase())).collect();
    let mut needs: HashMap<String, Vec<String>> = HashMap::new();
    for declaration in on_mods.iter().flat_map(|found| &found.declarations) {
        let required =
            declaration.required.iter().map(|name| name.to_lowercase()).filter(|name| on.contains(name));
        needs.entry(declaration.subject.to_lowercase()).or_default().extend(required);
    }
    for found in &on_mods {
        for need in found.needs.iter().flatten() {
            let listed = on_mods.iter().find(|other| other.workshop_id == Some(need.workshop_id));
            if let Some(listed) = listed.filter(|listed| !listed.is(&found.dlc_name)) {
                needs.entry(found.dlc_name.to_lowercase()).or_default().push(listed.dlc_name.to_lowercase());
            }
        }
    }
    needs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::WOTC_HIGHLANDER;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    fn search(on: &[&str], needs: &[(&str, &[&str])]) -> Search {
        let mut search = Search::start(Edition::Wotc, names(on), &[], None).unwrap();
        search.needs = needs
            .iter()
            .map(|(name, needed)| {
                (name.to_lowercase(), needed.iter().map(|each| each.to_lowercase()).collect())
            })
            .collect();
        search.testing = search.half();
        search
    }

    /// Answers each round as a game would that breaks whenever `culprit` is on.
    fn run(search: &mut Search, culprit: &str) -> u32 {
        let mut starts = 0;
        while search.found().is_none() {
            let on = search.enabled();
            for name in &search.kept {
                assert!(on.contains(name), "{name} stays on");
            }
            for (name, needed) in &search.needs {
                if on.iter().any(|each| each.eq_ignore_ascii_case(name)) {
                    for need in needed {
                        assert!(on.iter().any(|each| each.eq_ignore_ascii_case(need)), "{name} has {need}");
                    }
                }
            }
            starts += 1;
            search.answer(on.iter().any(|name| name == culprit));
            assert!(starts < 20);
        }
        starts
    }

    #[test]
    fn halving_finds_any_mod_in_as_many_starts_as_it_says() {
        let on: Vec<String> = (0..13).map(|index| format!("Mod{index}")).collect();
        let on: Vec<&str> = on.iter().map(String::as_str).collect();
        for culprit in &on {
            let mut search = search(&on, &[]);
            assert_eq!(search.rounds, 4);
            let starts = run(&mut search, culprit);
            assert_eq!(search.found(), Some(*culprit));
            assert!(starts <= 4, "{culprit} took {starts} starts");
            assert_eq!(search.enabled(), names(&on), "everything goes back on");
        }
    }

    #[test]
    fn the_highlander_stays_on_and_mods_keep_what_they_need() {
        let on = [WOTC_HIGHLANDER, "A", "B", "C", "D", "E", "F"];
        let needs: &[(&str, &[&str])] = &[("A", &["B"]), ("C", &["B", "D"]), ("E", &["F"])];
        for culprit in &on[1..] {
            let mut search = search(&on, needs);
            assert_eq!(search.kept, [WOTC_HIGHLANDER]);
            run(&mut search, culprit);
            assert_eq!(search.found(), Some(*culprit));
        }
    }

    #[test]
    fn a_mod_that_needs_every_other_one_is_still_tested_without_them() {
        let on = ["Big", "A", "B"];
        for culprit in on {
            let mut search = search(&on, &[("Big", &["A", "B"])]);
            run(&mut search, culprit);
            assert_eq!(search.found(), Some(culprit));
        }
    }

    #[test]
    fn a_search_needs_two_mods_besides_the_highlander() {
        assert!(Search::start(Edition::Wotc, names(&[WOTC_HIGHLANDER, "A"]), &[], None).is_none());
        assert!(Search::start(Edition::Wotc, names(&["A", "B"]), &[], None).is_some());
    }

    #[test]
    fn a_reset_walks_its_three_starts() {
        let steps: Vec<ResetStep> = std::iter::successors(Some(ResetStep::NoMods), |step| {
            (*step != ResetStep::Done).then(|| step.next())
        })
        .collect();
        assert_eq!(steps, [ResetStep::NoMods, ResetStep::Options, ResetStep::WithMods, ResetStep::Done]);
    }
}
