//! Finds what would stop the mods that are on from loading or working together.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::epic_patch;
use crate::game::{Edition, Game};
use crate::library::{
    ALIEN_HUNTERS_HIGHLANDER, Declaration, Mod, WOTC_HIGHLANDER, highlander, highlander_workshop_id,
};
use crate::workshop::Needed;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Check {
    /// The Highlander is on in an Epic copy without its patch for that build.
    EpicPatch,
    Highlander,
    /// The Highlander is on without its part for the Alien Hunters DLC the game has.
    AlienHunters,
    /// A mod's cooked packages expect the game's textures where the Steam version keeps them.
    SteamTextures,
    /// Some of a mod's cooked packages could not be read, so their textures were not checked.
    UnreadPackages,
    MissingRequired,
    Incompatible,
    WrongGame,
    Duplicate,
    ClassClash,
    RunOrderCycle,
    MissingFlag,
}

impl Check {
    /// Whether the finding can stop mods from loading at all.
    fn blocking(self) -> bool {
        matches!(
            self,
            Self::EpicPatch
                | Self::Highlander
                | Self::AlienHunters
                | Self::SteamTextures
                | Self::MissingRequired
                | Self::Incompatible
                | Self::WrongGame
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModRef {
    pub key: String,
    pub dlc_name: String,
    pub title: String,
}

impl From<&Mod> for ModRef {
    fn from(found: &Mod) -> Self {
        Self { key: found.key.clone(), dlc_name: found.dlc_name.clone(), title: found.title.clone() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Fix {
    TurnOn {
        key: String,
        title: String,
    },
    TurnOff {
        key: String,
        title: String,
    },
    /// Get the Community Highlander from the Core mods tab.
    InstallCore {
        dlc_name: String,
    },
    /// Search the Workshop or Nexus for a mod that isn't installed.
    Find {
        name: String,
    },
    /// Look up a Workshop item that a mod's page lists as required.
    Workshop {
        workshop_id: u64,
        title: String,
    },
    /// Keep one folder of a duplicated mod and remove the others.
    KeepCopy {
        key: String,
        folder: String,
    },
    AddFlag {
        keys: Vec<String>,
    },
    /// Patch the Highlander for the Epic build from the game's own files.
    EpicPatch,
    /// Give a mod's cooked packages the places this game keeps its textures at.
    PatchTextures {
        key: String,
        title: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// Stable between runs, so an ignored finding stays ignored.
    pub id: String,
    pub check: Check,
    pub blocking: bool,
    pub mods: Vec<ModRef>,
    /// The other party: the required mod, the replaced class or the duplicated DLC name.
    pub target: Option<String>,
    /// For a required mod: it is installed and only needs turning on.
    pub target_installed: bool,
    /// Run-order rules inside a cycle, each "first runs before second".
    pub order: Vec<[String; 2]>,
    pub fixes: Vec<Fix>,
    pub ignored: bool,
}

impl Finding {
    fn new(check: Check, id_parts: &[&str], mods: Vec<ModRef>) -> Self {
        let id = std::iter::once(format!("{check:?}"))
            .chain(id_parts.iter().map(|part| part.to_lowercase()))
            .collect::<Vec<_>>()
            .join(":");
        Self {
            id,
            check,
            blocking: check.blocking(),
            mods,
            target: None,
            target_installed: false,
            order: Vec::new(),
            fixes: Vec::new(),
            ignored: false,
        }
    }
}

struct Context<'a> {
    game: &'a Game,
    edition: Edition,
    mods: &'a [Mod],
    on: Vec<&'a Mod>,
    declared: HashMap<String, Declaration>,
}

impl<'a> Context<'a> {
    fn new(game: &'a Game, mods: &'a [Mod]) -> Self {
        let on: Vec<&Mod> = mods.iter().filter(|found| found.enabled && found.error.is_none()).collect();
        let mut declared: HashMap<String, Declaration> = HashMap::new();
        for declaration in on.iter().flat_map(|found| &found.declarations) {
            let merged = declared.entry(declaration.subject.to_lowercase()).or_default();
            merged.subject.clone_from(&declaration.subject);
            merged.display_name = merged.display_name.take().or_else(|| declaration.display_name.clone());
            merged.required.extend(declaration.required.iter().cloned());
            merged.incompatible.extend(declaration.incompatible.iter().cloned());
            merged.ignore_required.extend(declaration.ignore_required.iter().cloned());
            merged.run_before.extend(declaration.run_before.iter().cloned());
            merged.run_after.extend(declaration.run_after.iter().cloned());
        }
        Self { game, edition: game.edition, mods, on, declared }
    }

    fn installed(&self, dlc_name: &str) -> Option<&'a Mod> {
        self.mods.iter().find(|found| found.is(dlc_name))
    }

    fn is_on(&self, dlc_name: &str) -> bool {
        self.on.iter().any(|found| found.is(dlc_name))
    }

    fn declared_for(&self, found: &Mod) -> Option<&Declaration> {
        self.declared.get(&found.dlc_name.to_lowercase())
    }

    fn turn_off(found: &Mod) -> Fix {
        Fix::TurnOff { key: found.key.clone(), title: found.title.clone() }
    }

    fn highlander(&self, findings: &mut Vec<Finding>) {
        let highlander = highlander(self.edition);
        if self.is_on(highlander) {
            return;
        }
        let requires = |found: &Mod| {
            self.declared_for(found).is_some_and(|declared| {
                declared.required.iter().any(|name| name.eq_ignore_ascii_case(highlander))
            })
        };
        let listed = highlander_workshop_id(self.edition);
        let lists = |found: &Mod| found.needs.iter().flatten().any(|need| Some(need.workshop_id) == listed);
        let needing: Vec<ModRef> = self
            .on
            .iter()
            .filter(|found| found.uses_highlander || requires(found) || lists(found))
            .map(|found| ModRef::from(*found))
            .collect();
        if needing.is_empty() {
            return;
        }
        let mut finding = Finding::new(Check::Highlander, &[], needing);
        finding.target = Some(highlander.to_owned());
        finding.fixes = match self.installed(highlander) {
            Some(copy) => {
                finding.target_installed = true;
                vec![Fix::TurnOn { key: copy.key.clone(), title: copy.title.clone() }]
            }
            None => vec![Fix::InstallCore { dlc_name: highlander.to_owned() }],
        };
        findings.push(finding);
    }

    /// The Highlander reports errors at the main menu when the game has the Alien Hunters DLC and
    /// its part for that DLC isn't loaded.
    fn alien_hunters(&self, findings: &mut Vec<Finding>) {
        let Some(base) = self.on.iter().find(|found| found.is(WOTC_HIGHLANDER)) else { return };
        if self.is_on(ALIEN_HUNTERS_HIGHLANDER) || !self.game.has_alien_hunters() {
            return;
        }
        let mut finding = Finding::new(Check::AlienHunters, &[], vec![ModRef::from(*base)]);
        finding.target = Some(ALIEN_HUNTERS_HIGHLANDER.to_owned());
        finding.fixes = match self.installed(ALIEN_HUNTERS_HIGHLANDER) {
            Some(copy) => {
                finding.target_installed = true;
                vec![Fix::TurnOn { key: copy.key.clone(), title: copy.title.clone() }]
            }
            None => vec![Fix::InstallCore { dlc_name: ALIEN_HUNTERS_HIGHLANDER.to_owned() }],
        };
        findings.push(finding);
    }

    /// The Epic build stops while loading the Highlander's packages until they are patched.
    fn epic(&self, findings: &mut Vec<Finding>) {
        if !self.game.needs_epic_patch() {
            return;
        }
        if let Some(base) = self.on.iter().find(|found| found.is(WOTC_HIGHLANDER))
            && !epic_patch::is_patched(&base.folder)
        {
            let mut finding = Finding::new(Check::EpicPatch, &[], vec![ModRef::from(*base)]);
            finding.fixes = vec![Fix::EpicPatch];
            findings.push(finding);
        }
    }

    /// The game stops when a mod's package sends it to the wrong place in a texture file.
    fn textures(&self, findings: &mut Vec<Finding>) {
        if !self.game.arranges_textures_anew() {
            return;
        }
        for found in self.on.iter().filter(|found| found.misplaced_textures > 0) {
            let mut finding =
                Finding::new(Check::SteamTextures, &[&found.dlc_name], vec![ModRef::from(*found)]);
            finding.fixes = vec![Fix::PatchTextures { key: found.key.clone(), title: found.title.clone() }];
            findings.push(finding);
        }
        for found in self.on.iter().filter(|found| !found.unread_packages.is_empty()) {
            findings.push(Finding::new(
                Check::UnreadPackages,
                &[&found.dlc_name],
                vec![ModRef::from(*found)],
            ));
        }
    }

    /// The items a mod's Workshop page requires that aren't on, each with its installed copy.
    /// The Highlander has a check of its own.
    fn unmet_listed(&self, found: &'a Mod) -> Vec<(&'a Needed, Option<&'a Mod>)> {
        let highlander = highlander_workshop_id(self.edition);
        let has = |other: &Mod, need: &Needed| other.workshop_id == Some(need.workshop_id);
        found
            .needs
            .iter()
            .flatten()
            .filter(|need| {
                Some(need.workshop_id) != highlander && found.workshop_id != Some(need.workshop_id)
            })
            .filter(|need| !self.on.iter().any(|other| has(other, need)))
            .map(|need| (need, self.mods.iter().find(|other| other.error.is_none() && has(other, need))))
            .collect()
    }

    fn required(&self, findings: &mut Vec<Finding>) {
        let covered: HashSet<String> = self
            .declared
            .values()
            .flat_map(|declared| &declared.ignore_required)
            .map(|name| name.to_lowercase())
            .collect();
        for found in &self.on {
            let listed = self.unmet_listed(found);
            let listed_missing = listed.iter().any(|(_, copy)| copy.is_none());
            let mut seen = HashSet::new();
            let turn_on = |copy: &Mod, id_part: &str| {
                let mut finding = Finding::new(
                    Check::MissingRequired,
                    &[&found.dlc_name, id_part],
                    vec![ModRef::from(*found)],
                );
                finding.target = Some(copy.title.clone());
                finding.target_installed = true;
                finding.fixes = vec![Fix::TurnOn { key: copy.key.clone(), title: copy.title.clone() }];
                finding
            };

            let named =
                self.declared_for(found).map(|declared| declared.required.as_slice()).unwrap_or_default();
            for name in named {
                let lowered = name.to_lowercase();
                let satisfied = self.is_on(name)
                    || covered.contains(&lowered)
                    || name.eq_ignore_ascii_case(highlander(self.edition));
                if satisfied || !seen.insert(lowered) {
                    continue;
                }
                match self.installed(name) {
                    Some(copy) => findings.push(turn_on(copy, name)),
                    // A name nobody can look up; the Workshop page's own list says it better.
                    None if listed_missing => {}
                    None => {
                        let mut finding = Finding::new(
                            Check::MissingRequired,
                            &[&found.dlc_name, name],
                            vec![ModRef::from(*found)],
                        );
                        finding.target = Some(name.clone());
                        finding.fixes = vec![Fix::Find { name: name.clone() }];
                        findings.push(finding);
                    }
                }
            }

            for (need, copy) in listed {
                let id = need.workshop_id.to_string();
                match copy {
                    Some(copy) => {
                        let lowered = copy.dlc_name.to_lowercase();
                        if !covered.contains(&lowered) && seen.insert(lowered) {
                            findings.push(turn_on(copy, &id));
                        }
                    }
                    None => {
                        let mut finding = Finding::new(
                            Check::MissingRequired,
                            &[&found.dlc_name, &id],
                            vec![ModRef::from(*found)],
                        );
                        finding.target = Some(need.title.clone());
                        finding.fixes =
                            vec![Fix::Workshop { workshop_id: need.workshop_id, title: need.title.clone() }];
                        findings.push(finding);
                    }
                }
            }
        }
    }

    fn incompatible(&self, findings: &mut Vec<Finding>) {
        let mut pairs = HashSet::new();
        for found in &self.on {
            let Some(declared) = self.declared_for(found) else { continue };
            for other in
                declared.incompatible.iter().filter_map(|name| self.on.iter().find(|other| other.is(name)))
            {
                let mut pair = [found.dlc_name.to_lowercase(), other.dlc_name.to_lowercase()];
                pair.sort();
                if found.is(&other.dlc_name) || !pairs.insert(pair) {
                    continue;
                }
                let mut finding = Finding::new(
                    Check::Incompatible,
                    &[&found.dlc_name, &other.dlc_name],
                    vec![ModRef::from(*found), ModRef::from(*other)],
                );
                finding.fixes = vec![Self::turn_off(found), Self::turn_off(other)];
                findings.push(finding);
            }
        }
    }

    fn wrong_game(&self, findings: &mut Vec<Finding>) {
        if self.edition != Edition::Base {
            return;
        }
        for found in self.on.iter().filter(|found| found.requires_xpack) {
            let mut finding = Finding::new(Check::WrongGame, &[&found.dlc_name], vec![ModRef::from(*found)]);
            finding.fixes = vec![Self::turn_off(found)];
            findings.push(finding);
        }
    }

    fn duplicates(&self, findings: &mut Vec<Finding>) {
        let mut copies: BTreeMap<String, Vec<&Mod>> = BTreeMap::new();
        for found in self.mods.iter().filter(|found| found.error.is_none()) {
            copies.entry(found.dlc_name.to_lowercase()).or_default().push(found);
        }
        for copies in copies.into_values().filter(|copies| copies.len() > 1) {
            let name = &copies[0].dlc_name;
            let mut finding = Finding::new(
                Check::Duplicate,
                &[name],
                copies.iter().map(|copy| ModRef::from(*copy)).collect(),
            );
            finding.target = Some(name.clone());
            finding.fixes = copies
                .iter()
                .map(|copy| Fix::KeepCopy {
                    key: copy.key.clone(),
                    folder: copy.folder.to_string_lossy().into_owned(),
                })
                .collect();
            findings.push(finding);
        }
    }

    fn class_clashes(&self, findings: &mut Vec<Finding>) {
        let mut replaced: BTreeMap<String, (String, Vec<&Mod>)> = BTreeMap::new();
        for found in &self.on {
            for class in &found.overrides {
                let (_, mods) = replaced
                    .entry(class.base_class.to_lowercase())
                    .or_insert_with(|| (class.base_class.clone(), Vec::new()));
                if !mods.iter().any(|known| known.is(&found.dlc_name)) {
                    mods.push(found);
                }
            }
        }
        for (class, mods) in replaced.into_values().filter(|(_, mods)| mods.len() > 1) {
            let mut finding = Finding::new(
                Check::ClassClash,
                &[&class],
                mods.iter().map(|found| ModRef::from(*found)).collect(),
            );
            finding.fixes = mods.iter().map(|found| Self::turn_off(found)).collect();
            finding.target = Some(class);
            findings.push(finding);
        }
    }

    fn run_order_cycles(&self, findings: &mut Vec<Finding>) {
        let index_of = |name: &str| self.on.iter().position(|found| found.is(name));
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for (index, found) in self.on.iter().enumerate() {
            let Some(declared) = self.declared_for(found) else { continue };
            edges.extend(
                declared.run_before.iter().filter_map(|name| index_of(name)).map(|later| (index, later)),
            );
            edges.extend(
                declared.run_after.iter().filter_map(|name| index_of(name)).map(|earlier| (earlier, index)),
            );
        }
        edges.sort_unstable();
        edges.dedup();

        for cycle in cycles(self.on.len(), &edges) {
            let members: Vec<&Mod> = cycle.iter().map(|index| self.on[*index]).collect();
            let names: Vec<&str> = members.iter().map(|found| found.dlc_name.as_str()).collect();
            let mut finding = Finding::new(
                Check::RunOrderCycle,
                &names,
                members.iter().map(|found| ModRef::from(*found)).collect(),
            );
            finding.order = edges
                .iter()
                .filter(|(first, second)| cycle.contains(first) && cycle.contains(second))
                .map(|(first, second)| [self.on[*first].title.clone(), self.on[*second].title.clone()])
                .collect();
            findings.push(finding);
        }
    }

    fn missing_flag(&self, findings: &mut Vec<Finding>) {
        if self.edition != Edition::Wotc {
            return;
        }
        let lacking: Vec<&Mod> =
            self.on.iter().filter(|found| !found.requires_xpack && found.removable()).copied().collect();
        if lacking.is_empty() {
            return;
        }
        let mut finding =
            Finding::new(Check::MissingFlag, &[], lacking.iter().map(|found| ModRef::from(*found)).collect());
        finding.fixes = vec![Fix::AddFlag { keys: lacking.iter().map(|found| found.key.clone()).collect() }];
        findings.push(finding);
    }
}

/// Groups of nodes that can each reach the others, in node order (Tarjan's algorithm).
fn cycles(nodes: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    struct State<'a> {
        edges: &'a [(usize, usize)],
        counter: usize,
        index: Vec<Option<usize>>,
        low: Vec<usize>,
        stack: Vec<usize>,
        on_stack: Vec<bool>,
        found: Vec<Vec<usize>>,
    }

    fn visit(node: usize, state: &mut State<'_>) {
        state.index[node] = Some(state.counter);
        state.low[node] = state.counter;
        state.counter += 1;
        state.stack.push(node);
        state.on_stack[node] = true;
        let edges = state.edges;
        for &(_, next) in edges.iter().filter(|(from, _)| *from == node) {
            match state.index[next] {
                None => {
                    visit(next, state);
                    state.low[node] = state.low[node].min(state.low[next]);
                }
                Some(index) if state.on_stack[next] => state.low[node] = state.low[node].min(index),
                Some(_) => {}
            }
        }
        if Some(state.low[node]) == state.index[node] {
            let start = state.stack.iter().rposition(|member| *member == node).expect("node is on the stack");
            let mut group: Vec<usize> = state.stack.drain(start..).collect();
            group.iter().for_each(|member| state.on_stack[*member] = false);
            let loops_on_itself = group.len() == 1 && edges.contains(&(node, node));
            if group.len() > 1 || loops_on_itself {
                group.sort_unstable();
                state.found.push(group);
            }
        }
    }

    let mut state = State {
        edges,
        counter: 0,
        index: vec![None; nodes],
        low: vec![0; nodes],
        stack: Vec::new(),
        on_stack: vec![false; nodes],
        found: Vec::new(),
    };
    for node in 0..nodes {
        if state.index[node].is_none() {
            visit(node, &mut state);
        }
    }
    state.found.sort();
    state.found
}

/// Every finding for one game, worst first.
pub fn run(game: &Game, mods: &[Mod], ignored: &[String]) -> Vec<Finding> {
    let context = Context::new(game, mods);
    let mut findings = Vec::new();
    context.epic(&mut findings);
    context.highlander(&mut findings);
    context.alien_hunters(&mut findings);
    context.textures(&mut findings);
    context.required(&mut findings);
    context.incompatible(&mut findings);
    context.wrong_game(&mut findings);
    context.duplicates(&mut findings);
    context.class_clashes(&mut findings);
    context.run_order_cycles(&mut findings);
    context.missing_flag(&mut findings);
    for finding in &mut findings {
        finding.ignored = ignored.contains(&finding.id);
    }
    findings.sort_by_key(|finding| (finding.ignored, !finding.blocking, finding.check));
    findings
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::game::Store;
    use crate::library::WOTC_HIGHLANDER;
    use crate::library::fixtures::FakeGame;

    fn config(fake: &FakeGame, dlc_name: &str, file: &str, contents: &str) {
        fs::write(fake.game.default_mods_dir().join(dlc_name).join("Config").join(file), contents).unwrap();
    }

    fn of(findings: &[Finding], check: Check) -> Vec<&Finding> {
        findings.iter().filter(|finding| finding.check == check).collect()
    }

    #[test]
    fn a_missing_highlander_is_one_finding_with_the_right_fix() {
        let fake = FakeGame::new(Edition::Wotc);
        fake.add_mod("A", "RequiresXPACK=true");
        fake.add_mod("B", "RequiresXPACK=true");
        config(
            &fake,
            "A",
            "XComGame.ini",
            "[A CHModDependency]\n+RequiredMods=\"X2WOTCCommunityHighlander\"\n",
        );
        config(&fake, "B", "XComGame.ini", "[XComGame.CHHelpers]\n+Something=1\n");

        let findings = run(&fake.game, &fake.scan(&["A", "B"]), &[]);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].mods.len(), 2);
        assert!(findings[0].blocking);
        assert_eq!(findings[0].fixes, [Fix::InstallCore { dlc_name: WOTC_HIGHLANDER.into() }]);

        let highlander = fake.add_mod(WOTC_HIGHLANDER, "Title=Highlander\r\nRequiresXPACK=true");
        let findings = run(&fake.game, &fake.scan(&["A", "B"]), &[]);
        assert_eq!(
            findings[0].fixes,
            [Fix::TurnOn { key: highlander.to_string_lossy().into(), title: "Highlander".into() }]
        );
        assert!(run(&fake.game, &fake.scan(&["A", "B", WOTC_HIGHLANDER]), &[]).is_empty());
    }

    #[test]
    fn items_a_workshop_page_requires_have_to_be_on() {
        let fake = FakeGame::new(Edition::Wotc);
        fake.add_mod("A", "publishedFileId=1\r\nRequiresXPACK=true");
        fake.add_mod("Lib", "Title=Library\r\npublishedFileId=2\r\nRequiresXPACK=true");
        config(
            &fake,
            "A",
            "XComGame.ini",
            "[A CHModDependency]\n+RequiredMods=\"Lib\"\n+RequiredMods=\"Gone\"\n",
        );
        let listed = |ids: &[u64]| {
            Some(ids.iter().map(|id| Needed { workshop_id: *id, title: format!("Item {id}") }).collect())
        };
        let scan = |on: &[&str], needs: Option<Vec<Needed>>| {
            let mut mods = fake.scan(on);
            mods.iter_mut().find(|found| found.is("A")).unwrap().needs = needs;
            mods
        };

        let findings = run(&fake.game, &scan(&["A"], listed(&[1_134_256_495])), &[]);
        assert_eq!(of(&findings, Check::Highlander).len(), 1);

        let findings = run(&fake.game, &scan(&["A"], listed(&[2, 3])), &[]);
        let missing = of(&findings, Check::MissingRequired);
        assert_eq!(missing.len(), 2);
        assert!(matches!(&missing[0].fixes[0], Fix::TurnOn { title, .. } if title == "Library"));
        assert_eq!(missing[1].target.as_deref(), Some("Item 3"));
        assert_eq!(missing[1].fixes, [Fix::Workshop { workshop_id: 3, title: "Item 3".into() }]);

        let findings = run(&fake.game, &scan(&["A", "Lib"], listed(&[2])), &[]);
        assert_eq!(of(&findings, Check::MissingRequired)[0].fixes, [Fix::Find { name: "Gone".into() }]);
    }

    #[test]
    fn required_mods_can_be_off_missing_or_covered_by_another_mod() {
        let fake = FakeGame::new(Edition::Wotc);
        for name in ["A", "Lib", "Replacement", WOTC_HIGHLANDER] {
            fake.add_mod(name, "RequiresXPACK=true");
        }
        config(
            &fake,
            "A",
            "XComGame.ini",
            "[A CHModDependency]\n+RequiredMods=\"Lib\"\n+RequiredMods=\"Gone\"\n",
        );
        config(
            &fake,
            "Replacement",
            "XComGame.ini",
            "[Replacement CHModDependency]\n+IgnoreRequiredMods=\"Gone\"\n",
        );

        let findings = run(&fake.game, &fake.scan(&["A", WOTC_HIGHLANDER]), &[]);
        let missing = of(&findings, Check::MissingRequired);
        assert_eq!(missing.len(), 2);
        assert!(missing[0].target_installed);
        assert!(matches!(&missing[0].fixes[0], Fix::TurnOn { title, .. } if title == "Lib"));
        assert_eq!(missing[1].fixes, [Fix::Find { name: "Gone".into() }]);

        let findings = run(&fake.game, &fake.scan(&["A", "Lib", "Replacement", WOTC_HIGHLANDER]), &[]);
        assert!(of(&findings, Check::MissingRequired).is_empty());
    }

    #[test]
    fn incompatible_pairs_and_class_clashes_are_reported_once() {
        let fake = FakeGame::new(Edition::Wotc);
        for name in ["A", "B", WOTC_HIGHLANDER] {
            fake.add_mod(name, "RequiresXPACK=true");
            config(
                &fake,
                name,
                "XComEngine.ini",
                "[Engine.Engine]\n+ModClassOverrides=(BaseGameClass=\"UIArmory\",ModClass=\"X\")\n",
            );
        }
        config(&fake, "A", "XComGame.ini", "[A CHModDependency]\n+IncompatibleMods=\"B\"\n");
        config(&fake, "B", "XComGame.ini", "[B CHModDependency]\n+IncompatibleMods=\"A\"\n");

        let findings = run(&fake.game, &fake.scan(&["A", "B", WOTC_HIGHLANDER]), &[]);
        assert_eq!(of(&findings, Check::Incompatible).len(), 1);
        let clash = of(&findings, Check::ClassClash);
        assert_eq!(clash.len(), 1);
        assert_eq!(clash[0].target.as_deref(), Some("UIArmory"));
        assert_eq!(clash[0].mods.len(), 3);
        assert!(findings[0].blocking && !findings.last().unwrap().blocking);
    }

    #[test]
    fn the_highlander_needs_its_part_for_the_alien_hunters_the_game_has() {
        let fake = FakeGame::new(Edition::Wotc);
        fake.add_mod(WOTC_HIGHLANDER, "Title=Highlander\r\nRequiresXPACK=true");
        assert!(run(&fake.game, &fake.scan(&[WOTC_HIGHLANDER]), &[]).is_empty());

        fs::create_dir_all(fake.game.game_dir().join("XComGame/DLC/DLC_2")).unwrap();
        let findings = run(&fake.game, &fake.scan(&[WOTC_HIGHLANDER]), &[]);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].check == Check::AlienHunters && findings[0].blocking);
        assert_eq!(findings[0].fixes, [Fix::InstallCore { dlc_name: ALIEN_HUNTERS_HIGHLANDER.into() }]);

        let part = fake.add_mod(ALIEN_HUNTERS_HIGHLANDER, "Title=Part\r\nRequiresXPACK=true");
        let findings = run(&fake.game, &fake.scan(&[WOTC_HIGHLANDER]), &[]);
        assert_eq!(
            findings[0].fixes,
            [Fix::TurnOn { key: part.to_string_lossy().into(), title: "Part".into() }]
        );
        let both = fake.scan(&[WOTC_HIGHLANDER, ALIEN_HUNTERS_HIGHLANDER]);
        assert!(run(&fake.game, &both, &[]).is_empty());
        assert!(run(&fake.game, &fake.scan(&[]), &[]).is_empty());
    }

    #[test]
    fn an_epic_copy_needs_the_highlander_patched() {
        let fake = FakeGame::new(Edition::Wotc);
        let epic = Game { store: Store::Epic, ..fake.game.clone() };
        let highlander = fake.add_mod(WOTC_HIGHLANDER, "Title=Highlander\r\nRequiresXPACK=true");
        let cooked = highlander.join(epic_patch::COOKED);
        fs::create_dir_all(&cooked).unwrap();
        let plain = [0xC1, 0x83, 0x2A, 0x9E, 0x4D, 0x03, 0x78, 0x00];
        fs::write(cooked.join("Engine.upk"), plain).unwrap();
        fs::write(cooked.join("XComGame.upk"), [0xC1, 0x83, 0x2A, 0x9E, 0, 0, 2, 0]).unwrap();
        assert!(run(&fake.game, &fake.scan(&[WOTC_HIGHLANDER]), &[]).is_empty());
        assert!(run(&epic, &fake.scan(&[]), &[]).is_empty());

        let findings = run(&epic, &fake.scan(&[WOTC_HIGHLANDER]), &[]);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].check == Check::EpicPatch && findings[0].blocking);
        assert_eq!(findings[0].fixes, [Fix::EpicPatch]);

        fs::write(cooked.join("XComGame.upk"), plain).unwrap();
        assert!(run(&epic, &fake.scan(&[WOTC_HIGHLANDER]), &[]).is_empty());
    }

    #[test]
    fn run_order_cycles_name_their_members_and_rules() {
        let fake = FakeGame::new(Edition::Wotc);
        for name in ["A", "B", "C", "D", WOTC_HIGHLANDER] {
            fake.add_mod(name, "RequiresXPACK=true");
        }
        config(&fake, "A", "XComGame.ini", "[A CHDLCRunOrder]\n+RunAfter=\"B\"\n");
        config(&fake, "B", "XComGame.ini", "[B CHDLCRunOrder]\n+RunAfter=\"C\"\n");
        config(&fake, "C", "XComGame.ini", "[C CHDLCRunOrder]\n+RunAfter=\"A\"\n+RunBefore=\"D\"\n");

        let findings = run(&fake.game, &fake.scan(&["A", "B", "C", "D", WOTC_HIGHLANDER]), &[]);
        let cycle = of(&findings, Check::RunOrderCycle);
        assert_eq!(cycle.len(), 1);
        assert_eq!(
            cycle[0].mods.iter().map(|member| member.dlc_name.as_str()).collect::<Vec<_>>(),
            ["A", "B", "C"]
        );
        assert_eq!(cycle[0].order.len(), 3);
        assert!(cycle[0].fixes.is_empty());
    }

    #[test]
    fn duplicates_wrong_game_and_missing_flags() {
        let fake = FakeGame::new(Edition::Base);
        fake.add_mod("Wotc", "RequiresXPACK=true");
        fake.add_mod("Plain", "Title=Plain");
        fake.add_mod_in(&fake.game.default_mods_dir(), "Plain copy", "Plain", "Title=Plain");

        let mods = fake.scan(&["Wotc", "Plain"]);
        let base = run(&fake.game, &mods, &[]);
        assert_eq!(of(&base, Check::WrongGame).len(), 1);
        assert_eq!(of(&base, Check::Duplicate)[0].fixes.len(), 2);
        assert!(of(&base, Check::MissingFlag).is_empty());

        let wotc = Game { edition: Edition::Wotc, ..fake.game.clone() };
        let wotc = run(&wotc, &mods, &["MissingFlag".into()]);
        let flag = of(&wotc, Check::MissingFlag);
        assert_eq!(flag[0].mods.len(), 2);
        assert!(flag[0].ignored);
        assert!(of(&wotc, Check::WrongGame).is_empty());
    }
}
