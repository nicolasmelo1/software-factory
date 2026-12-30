//! L5 — prove the checks fire.
//!
//! Every enabled rule is run against a mutation fixture that violates it. A
//! rule that reports nothing there is broken, and every green build it has
//! ever produced meant nothing.

use crate::catalog::{Catalog, CheckKind};
use crate::checks::{self, Ctx};
use crate::clock;
use crate::lang::Lang;
use crate::policy::{FIXTURES_DIR, Policy};
use crate::ratchet::Ratchet;
use crate::scan;
use anyhow::Result;
use std::path::Path;

pub struct Outcome {
    pub rule: String,
    pub fired: bool,
    pub detail: String,
}

pub fn run(
    root: &Path,
    policy: &Policy,
    catalog: &Catalog,
    only: Option<&str>,
    allow_commands: bool,
) -> Result<Vec<Outcome>> {
    let mut outcomes = Vec::new();
    for id in catalog.rules.keys() {
        if !policy.any_instance_enabled(id) {
            continue;
        }
        if only.is_some_and(|o| o != id) {
            continue;
        }
        let fixture_root = root.join(FIXTURES_DIR).join(id);
        if !fixture_root.is_dir() {
            outcomes.push(Outcome {
                rule: id.clone(),
                fired: false,
                detail: format!("no fixture at {FIXTURES_DIR}/{id}/"),
            });
            continue;
        }
        outcomes.push(run_fixture(&fixture_root, id, catalog, allow_commands)?);
    }
    Ok(outcomes)
}

fn run_fixture(
    fixture_root: &Path,
    rule_id: &str,
    catalog: &Catalog,
    allow_commands: bool,
) -> Result<Outcome> {
    let _ = catalog;
    let (findings, _, fixture_catalog, policy) =
        match fixture_findings(fixture_root, rule_id, allow_commands) {
            Ok(pair) => pair,
            Err(e) => {
                return Ok(Outcome {
                    rule: rule_id.to_string(),
                    fired: false,
                    detail: format!("fixture could not be evaluated: {e}"),
                });
            }
        };
    let hits: Vec<_> = findings.iter().filter(|f| f.rule == rule_id).collect();
    if hits.is_empty() {
        return Ok(Outcome {
            rule: rule_id.to_string(),
            fired: false,
            detail: gated_off(&policy, fixture_root, rule_id)?
                .unwrap_or_else(|| "the mutation did not trip the rule".to_string()),
        });
    }
    // A rule that carries a query per language passes here if *any* of them
    // fires, which would let three broken queries hide behind one working one.
    // Every language the rule claims has to be shown tripping it.
    if let Some(missing) = untested_languages(&fixture_catalog, rule_id, &hits) {
        return Ok(Outcome {
            rule: rule_id.to_string(),
            fired: false,
            detail: format!("fires in some languages but the fixture never trips it in: {missing}"),
        });
    }
    let (repair_cleared, failed_repair) = match repair_check(fixture_root, rule_id, allow_commands)?
    {
        RepairOutcome::NoRepair => (false, None),
        RepairOutcome::Cleared => (true, None),
        RepairOutcome::Failed(detail) => (false, Some(detail)),
    };
    if let Some(detail) = failed_repair {
        return Ok(Outcome {
            rule: rule_id.to_string(),
            fired: false,
            detail,
        });
    }
    let suffix = if repair_cleared { "; repair clears" } else { "" };
    Ok(Outcome {
        rule: rule_id.to_string(),
        fired: true,
        detail: format!("{} finding(s): {}{suffix}", hits.len(), hits[0].message),
    })
}

fn fixture_findings(
    fixture_root: &Path,
    rule_id: &str,
    allow_commands: bool,
) -> Result<(
    Vec<crate::finding::Finding>,
    std::collections::BTreeSet<String>,
    Catalog,
    Policy,
)> {
    let policy = Policy::load(fixture_root)?;
    let mut fixture_catalog = Catalog::builtin()?;
    fixture_catalog.extend_from_dir(&fixture_root.join(crate::policy::RULES_DIR))?;
    let files = scan::walk(fixture_root, &policy)?;
    // The ratchet is deliberately ignored here except where the fixture is
    // *about* the ratchet: a frozen entry must never hide a mutation.
    let ratchet = if rule_id == "L2.NO_PERMANENT_EXCEPTION" {
        Ratchet::load(fixture_root)?
    } else {
        Ratchet::default()
    };
    let ctx = Ctx {
        root: fixture_root,
        policy: &policy,
        catalog: &fixture_catalog,
        files: &files,
        ratchet: &ratchet,
        changed: None,
        base: None,
        today: clock::today(),
        allow_commands,
        overlay: None,
    };
    let (findings, evaluated) = checks::run_all_evaluated(&ctx)?;
    Ok((findings, evaluated, fixture_catalog, policy))
}

/// What a fixture's repair check found.
enum RepairOutcome {
    NoRepair,
    Cleared,
    Failed(String),
}

/// Prove the fixture's repair clears the rule. A rule with a built-in repair
/// must carry one on disk; a fixture with `.repair.json` is checked whether or
/// not its rule is built in.
fn repair_check(
    fixture_root: &Path,
    rule_id: &str,
    allow_commands: bool,
) -> Result<RepairOutcome> {
    let path = fixture_root.join(crate::fixtures::REPAIR_FILE);
    if !path.exists() {
        return Ok(missing_repair_outcome(rule_id));
    }
    let overlays: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let targets = match repair_targets(&overlays) {
        Ok(targets) => targets,
        Err(why) => return Ok(RepairOutcome::Failed(why)),
    };
    let before = Policy::load(fixture_root)?;
    let scratch = std::env::temp_dir().join(format!(
        "sf-repair-{}-{}",
        std::process::id(),
        rule_id.replace('.', "-")
    ));
    let _ = std::fs::remove_dir_all(&scratch);
    copy_tree(fixture_root, &scratch)?;
    let outcome = apply_repair(&scratch, &targets)
        .map(|()| evaluate_repair(&scratch, &before, rule_id, allow_commands));
    let _ = std::fs::remove_dir_all(&scratch);
    outcome
}

fn missing_repair_outcome(rule_id: &str) -> RepairOutcome {
    if crate::fixtures::repair_for(rule_id).is_some() {
        return RepairOutcome::Failed(format!(
            "the fixture carries no repair at {}/{}",
            crate::policy::FIXTURES_DIR,
            rule_id
        ));
    }
    RepairOutcome::NoRepair
}

fn repair_targets(
    overlays: &std::collections::BTreeMap<String, String>,
) -> std::result::Result<Vec<(std::path::PathBuf, String)>, String> {
    let mut targets = Vec::new();
    for (rel, body) in overlays {
        match safe_repair_path(rel) {
            Some(relative) => targets.push((relative, body.clone())),
            None => {
                return Err(format!(
                    "the repair path `{rel}` is not a relative path inside the fixture copy"
                ));
            }
        }
    }
    Ok(targets)
}

fn apply_repair(scratch: &Path, targets: &[(std::path::PathBuf, String)]) -> Result<()> {
    for (rel, body) in targets {
        let target = scratch.join(rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(target, body)?;
    }
    Ok(())
}

fn evaluate_repair(
    scratch: &Path,
    before: &Policy,
    rule_id: &str,
    allow_commands: bool,
) -> RepairOutcome {
    let (findings, evaluated, catalog, policy) =
        match fixture_findings(scratch, rule_id, allow_commands) {
            Ok(pair) => pair,
            Err(e) => {
                return RepairOutcome::Failed(format!(
                    "the repaired fixture could not be evaluated: {e}"
                ));
            }
        };
    if let Some(detail) = weakened_repair(before, &policy, &catalog, rule_id) {
        return RepairOutcome::Failed(detail);
    }
    if !evaluated.contains(rule_id) {
        return RepairOutcome::Failed(format!(
            "the repair stopped the rule from running: `{rule_id}` was not evaluated (a preflight or activation failure aborted the run)"
        ));
    }
    let hits: Vec<_> = findings.iter().filter(|f| f.rule == rule_id).collect();
    if hits.is_empty() {
        RepairOutcome::Cleared
    } else {
        RepairOutcome::Failed(format!(
            "the repair did not clear the rule: {} finding(s): {}",
            hits.len(),
            hits[0].message
        ))
    }
}

/// A repair path must stay inside the scratch copy: no absolute paths, no
/// parent traversal, no Windows prefixes.
fn safe_repair_path(rel: &str) -> Option<std::path::PathBuf> {
    let path = Path::new(rel);
    if rel.is_empty() {
        return None;
    }
    let mut normal = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::Normal(part) => normal.push(part),
            _ => return None,
        }
    }
    (!normal.is_empty()).then(|| normal.iter().copied().collect())
}

/// A repair that disables or weakens the rule proves silence, not a fix.
fn weakened_repair(
    before: &Policy,
    after: &Policy,
    catalog: &Catalog,
    rule_id: &str,
) -> Option<String> {
    if !after.any_instance_enabled(rule_id) {
        return Some(format!(
            "the repair disabled rule `{rule_id}` instead of clearing its finding"
        ));
    }
    let before_keys: std::collections::BTreeSet<&String> = before
        .rules
        .keys()
        .filter(|key| crate::policy::base_rule_id(key) == rule_id)
        .collect();
    let after_keys: std::collections::BTreeSet<&String> = after
        .rules
        .keys()
        .filter(|key| crate::policy::base_rule_id(key) == rule_id)
        .collect();
    if before_keys != after_keys {
        return Some(format!(
            "the repair changed the policy instances of rule `{rule_id}` instead of clearing its finding"
        ));
    }
    for key in before_keys {
        let previous = before.rules.get(key)?;
        let current = after.rules.get(key)?;
        if !same_when(&previous.when, &current.when) {
            return Some(format!(
                "the repair changed the activation condition of `{key}` instead of clearing its finding"
            ));
        }
        let weakenings =
            checks::tightening::rule_weakenings(catalog, key, previous, current);
        if let Some(finding) = weakenings.first() {
            return Some(format!(
                "the repair weakened the rule instead of clearing its finding: {}",
                finding.message
            ));
        }
    }
    None
}

fn same_when(
    before: &Option<crate::policy::When>,
    after: &Option<crate::policy::When>,
) -> bool {
    match (before, after) {
        (None, None) => true,
        (Some(before), Some(after)) => {
            before.dependency == after.dependency
                && before.manifest == after.manifest
                && before.version == after.version
        }
        _ => false,
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if entry.file_type()?.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Why nothing fired, when the reason is that every enabled instance of the
/// rule was gated off by a `when` the fixture does not satisfy.
///
/// A fixture for a conditional rule has to carry the manifest that satisfies
/// its condition, or the run proves nothing about it. Saying "the mutation did
/// not trip the rule" there sends whoever reads it to the query, which is not
/// where the problem is. `None` means the gate is not the explanation: either
/// the rule has no condition, or one of its instances ran and found nothing.
fn gated_off(policy: &Policy, root: &Path, rule_id: &str) -> Result<Option<String>> {
    let instances: Vec<String> = policy
        .instances()
        .into_iter()
        .filter(|(_, base)| base == rule_id)
        .map(|(instance, _)| instance)
        .collect();
    let mut reasons = Vec::new();
    for instance in &instances {
        let activation = policy.activation_of(root, instance)?;
        match activation.stale_reason() {
            Some(reason) => reasons.push(format!("{instance} — {reason}")),
            None => return Ok(None),
        }
    }
    if reasons.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "nothing ran: the fixture does not satisfy the condition on {}",
        reasons.join("; ")
    )))
}

/// Languages a rule declares a query for but whose fixture files never fired.
fn untested_languages(
    catalog: &Catalog,
    rule_id: &str,
    hits: &[&crate::finding::Finding],
) -> Option<String> {
    let declared: Vec<String> = match catalog.get(rule_id).map(|r| &r.check) {
        Some(CheckKind::Shape { languages }) => languages.keys().cloned().collect(),
        Some(CheckKind::Nested { languages }) => languages.keys().cloned().collect(),
        _ => return None,
    };
    let fired: Vec<&str> = hits
        .iter()
        .filter_map(|f| {
            let path = f.location.split(':').next().unwrap_or("");
            Lang::from_path(Path::new(path)).map(|l| l.name())
        })
        .collect();
    let missing: Vec<String> = declared
        .into_iter()
        .filter(|name| !fired.contains(&name.as_str()))
        .collect();
    if missing.is_empty() {
        return None;
    }
    Some(missing.join(", "))
}

#[cfg(test)]
mod conditional_fixtures {
    use super::*;
    use crate::policy::FIXTURES_DIR;

    fn fixture_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(FIXTURES_DIR)
            .join("L5.NO_INERT_RULE")
    }

    /// The `L5.NO_INERT_RULE` fixture is the one carrying `when` conditions,
    /// and it still has to trip the rule it is a fixture for. A conditional
    /// instance that stops a fixture firing would make `sf verify` green on a
    /// rule nothing proved.
    #[test]
    fn a_fixture_holding_conditional_instances_still_trips_its_own_rule() {
        let catalog = Catalog::builtin().expect("the built-in catalog loads");
        let outcome = run_fixture(&fixture_root(), "L5.NO_INERT_RULE", &catalog, false)
            .expect("the fixture runs");
        assert!(outcome.fired, "{}", outcome.detail);
    }

    /// And the failure this makes legible: a fixture whose manifest does not
    /// satisfy the rule's own condition. The fixture pins `tailwindcss
    /// ^4.0.2`, so a policy whose only instances are written for `^3` proves
    /// nothing, and has to say that rather than blaming the mutation.
    #[test]
    fn a_fixture_that_does_not_satisfy_the_condition_says_so_instead_of_blaming_the_mutation() {
        let policy: Policy = serde_yaml::from_str(
            "version: 1\nproject:\n  name: gated\n  languages: [python]\nrules:\n  L1.NO_BLANKET_SUPPRESSION@tailwind3:\n    enabled: true\n    when:\n      dependency: tailwindcss\n      manifest: package.json\n      version: \"^3\"\n",
        )
        .expect("the policy parses");
        let detail = gated_off(&policy, &fixture_root(), "L1.NO_BLANKET_SUPPRESSION")
            .expect("the condition is decidable")
            .expect("every instance is gated off");
        assert!(
            detail.contains("^3"),
            "names the range the fixture was written for: {detail}"
        );
        assert!(
            detail.contains("^4.0.2"),
            "names what the fixture actually pins: {detail}"
        );

        // A rule with no condition at all is not explained by this: the
        // fixture is simply not tripping it.
        let unconditional: Policy = serde_yaml::from_str(
            "version: 1\nproject:\n  name: plain\n  languages: [python]\nrules:\n  L1.NO_BLANKET_SUPPRESSION:\n    enabled: true\n",
        )
        .expect("the policy parses");
        assert_eq!(
            gated_off(&unconditional, &fixture_root(), "L1.NO_BLANKET_SUPPRESSION")
                .expect("the condition is decidable"),
            None
        );
    }
}

/// Governing from outside cannot ship rules nothing trips: `sf verify`
/// run in the repository the overlay lives in proves the overlay's own
/// rules fire there. The synthetic governed repository below carries a
/// local rule — the half of an overlay the catalog does not ship — and a
/// mutation fixture for it, the way `sf init` scaffolds one.
#[cfg(test)]
mod the_overlay_s_own_repository {
    use super::{Outcome, run};
    use crate::catalog::Catalog;
    use crate::policy::{FIXTURES_DIR, Policy, RULES_DIR};

    /// A local rule an overlay can carry and the catalog does not ship.
    /// Written as a raw string so the YAML reads exactly as it lands on
    /// disk: a fixture's shape is easier to audit as the bytes it is.
    const LOCAL_RULE: &str = r#"id: L1.ODD_NUMBERS_ONLY
layer: L1
title: Odd numbers only
severity: medium
statement: >-
  Every line with `even` is a finding.
why: >-
  The synthetic rule needs one, and the catalog refuses to load a rule
  without it.
fix: >-
  Say `odd` instead.
check:
  kind: text_pattern
defaults:
  forbidden:
    - regex: "even"
      message: Say odd.
"#;

    fn governed_repo() -> std::path::PathBuf {
        let root = std::env::temp_dir()
            .join(format!("sf-overlay-home-{}", std::process::id()))
            .join("governing-repo");
        std::fs::create_dir_all(root.join(RULES_DIR))
            .expect("the local rules directory is created");
        std::fs::create_dir_all(root.join(".software-factory"))
            .expect("the factory directory is created");
        std::fs::write(root.join(RULES_DIR).join("odd.yaml"), LOCAL_RULE)
            .expect("the local rule is written");
        std::fs::write(
            root.join(".software-factory").join("policy.yaml"),
            "version: 1\nproject:\n  name: governing\n  languages: [python]\nrules:\n  L1.ODD_NUMBERS_ONLY:\n    enabled: true\n",
        )
        .expect("the policy is written");
        // The mutation fixture `sf init` would scaffold for the local rule,
        // carrying the rule's own definition under its `rules/` the way a
        // fixture for a local rule must: `run_fixture` reads the catalog
        // out of the fixture's own tree, not the repository's.
        let fixture = root.join(FIXTURES_DIR).join("L1.ODD_NUMBERS_ONLY");
        std::fs::create_dir_all(fixture.join(RULES_DIR))
            .expect("the fixture's rules directory is created");
        std::fs::create_dir_all(fixture.join("src")).expect("the fixture's source is created");
        std::fs::write(fixture.join(".software-factory").join("policy.yaml"),
            "version: 1\nproject:\n  name: mutation\n  languages: [python]\nrules:\n  L1.ODD_NUMBERS_ONLY:\n    enabled: true\n")
            .expect("the fixture policy is written");
        std::fs::write(fixture.join(RULES_DIR).join("odd.yaml"), LOCAL_RULE)
            .expect("the fixture carries the local rule it mutates against");
        std::fs::write(fixture.join("src").join("app.py"), "count = 2  # even\n")
            .expect("the fixture source is written");
        root
    }

    #[test]
    fn the_overlay_s_own_rules_fire_where_the_overlay_lives() {
        let root = governed_repo();
        let policy = Policy::load(&root).expect("the governed policy loads");
        let mut catalog = Catalog::builtin().expect("the built-in catalog loads");
        catalog
            .extend_from_dir(&root.join(RULES_DIR))
            .expect("the local rule loads");

        let outcomes =
            run(&root, &policy, &catalog, None, false).expect("verify runs in the overlay's home");
        let local = outcomes
            .iter()
            .find(|o| o.rule == "L1.ODD_NUMBERS_ONLY")
            .expect("the local rule is enabled, so verify owes it an outcome");
        assert!(
            local.fired,
            "the local rule fires on its mutation fixture: {}",
            local.detail
        );

        // The negative half: delete the fixture and the same rule is
        // reported unproven, naming the path that is missing — never a
        // silent skip. Governing from outside cannot ship rules nothing
        // trips, and a rule nothing trips is named, not passed.
        let missing = root.join(FIXTURES_DIR).join("L1.ODD_NUMBERS_ONLY");
        std::fs::remove_dir_all(&missing).expect("the fixture is removed");
        let outcomes = run(&root, &policy, &catalog, None, false).expect("verify runs again");
        let unproven = outcomes
            .iter()
            .find(|o| o.rule == "L1.ODD_NUMBERS_ONLY")
            .expect("the rule still owes an outcome");
        assert!(!unproven.fired, "with no fixture, nothing proved the rule");
        assert!(
            unproven.detail.contains("no fixture"),
            "names what is missing: {}",
            unproven.detail
        );
        let Outcome { rule, .. } = unproven;
        assert_eq!(rule, "L1.ODD_NUMBERS_ONLY");

        let _ = std::fs::remove_dir_all(root.parent().expect("the scratch base holds the repo"));
    }
}

/// The CI budget fixture proves both halves of its contract: the over-budget
/// mutation trips the rule through `sf verify`, and the repaired snapshot
/// clears the finding.
#[cfg(test)]
mod ci_budget_fixture {
    use super::*;
    use crate::checks::Ctx;
    use crate::policy::FIXTURES_DIR;

    const RULE: &str = "L6.CI_JOBS_STAY_WITHIN_TIME_BUDGET";

    fn fixture_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(FIXTURES_DIR)
            .join(RULE)
    }

    fn live_findings(root: &Path) -> Vec<crate::finding::Finding> {
        let policy = Policy::load(root).expect("the fixture policy loads");
        let catalog = Catalog::builtin().expect("the built-in catalog loads");
        let files = scan::walk(root, &policy).expect("the fixture repo scans");
        let ratchet = Ratchet::default();
        let ctx = Ctx {
            root,
            policy: &policy,
            catalog: &catalog,
            files: &files,
            ratchet: &ratchet,
            changed: None,
            base: None,
            today: clock::today(),
            allow_commands: false,
            overlay: None,
        };
        checks::run_all(&ctx).expect("the fixture checks run")
    }

    #[test]
    fn the_fixture_fires_and_its_repair_clears() {
        let catalog = Catalog::builtin().expect("the built-in catalog loads");
        let outcome = run_fixture(&fixture_root(), RULE, &catalog, false).expect("the fixture runs");
        assert!(outcome.fired, "{}", outcome.detail);

        let root = std::env::temp_dir().join(format!("sf-ci-budget-repair-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let factory = root.join(".software-factory");
        std::fs::create_dir_all(&factory).expect("the repaired fixture directory is created");
        std::fs::copy(
            fixture_root().join(".software-factory/policy.yaml"),
            factory.join("policy.yaml"),
        )
        .expect("the fixture policy is copied");
        std::fs::write(
            factory.join("ci-timings.json"),
            r#"{"schema_version":1,"jobs":{"e2e":{"p50_seconds":850}}}"#,
        )
        .expect("the repaired snapshot is written");
        let live: Vec<_> = live_findings(&root)
            .into_iter()
            .filter(|finding| finding.rule == RULE)
            .collect();
        assert!(live.is_empty(), "the repaired fixture clears: {live:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
