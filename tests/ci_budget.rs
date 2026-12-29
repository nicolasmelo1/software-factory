//! CI time budgets stay deterministic and offline: the rule reads a committed
//! timing snapshot and the policy's static suite manifest, names the job or
//! shard that crossed a ceiling, and clears when the fixture is repaired.

use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const RULE: &str = "L6.CI_JOBS_STAY_WITHIN_TIME_BUDGET";

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_sf")
}

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sf-ci-budget-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("scratch repo is created");
    root
}

fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent directory is created");
    }
    fs::write(path, body).expect("file is written");
}

fn policy(options: &str) -> String {
    format!(
        "version: 1\nproject:\n  name: ci-budget\n  languages: [rust]\nrules:\n  {RULE}:\n    enabled: true\n{options}"
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(binary())
        .args(args)
        .output()
        .expect("sf runs")
}

fn check(root: &Path) -> Output {
    run(&["check", "--root", root.to_str().expect("path is utf-8")])
}

fn verify(root: &Path) -> Output {
    run(&["verify", "--root", root.to_str().expect("path is utf-8")])
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// A1/A2: a committed p50 snapshot over the declared job ceiling fails `sf
/// check`, names the job, its p50 and the budget, and clears when repaired.
#[test]
fn a_job_over_its_p50_budget_fails_check_and_names_the_job() {
    let root = scratch("p50");
    write(
        &root,
        ".software-factory/policy.yaml",
        &policy("    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 900\n"),
    );
    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({"schema_version": 1, "jobs": {"e2e": {"p50_seconds": 1100}}}).to_string(),
    );

    let failed = check(&root);
    let output = text(&failed);
    assert_eq!(failed.status.code(), Some(1), "{output}");
    assert!(output.contains("e2e"), "names the job: {output}");
    assert!(output.contains("1100s"), "names its p50: {output}");
    assert!(output.contains("900s"), "names the budget: {output}");

    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({"schema_version": 1, "jobs": {"e2e": {"p50_seconds": 850}}}).to_string(),
    );
    let repaired = check(&root);
    assert!(
        repaired.status.success(),
        "the repair clears the finding: {}",
        text(&repaired)
    );
    let _ = fs::remove_dir_all(&root);
}

/// A2: an imbalanced shard is named with its p50 and the median multiplier.
#[test]
fn an_imbalanced_shard_fails_check_and_names_the_shard() {
    let root = scratch("shards");
    write(
        &root,
        ".software-factory/policy.yaml",
        &policy(
            "    options:\n      ci_budgets:\n        e2e:\n          max_shard_imbalance: 1.5\n",
        ),
    );
    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({
            "schema_version": 1,
            "jobs": {"e2e": {"p50_seconds": 500, "shards": {
                "shard-1": 900, "shard-2": 300, "shard-3": 300
            }}}
        })
        .to_string(),
    );

    let failed = check(&root);
    let output = text(&failed);
    assert_eq!(failed.status.code(), Some(1), "{output}");
    assert!(output.contains("shard-1"), "names the shard: {output}");
    assert!(output.contains("900s"), "names its p50: {output}");
    assert!(output.contains("1.5"), "names the multiplier: {output}");
    assert!(output.contains("median"), "says what it is compared to: {output}");

    // The declared override makes an intentionally long shard explicit.
    write(
        &root,
        ".software-factory/policy.yaml",
        &policy(
            "    options:\n      ci_budgets:\n        e2e:\n          max_shard_imbalance: 1.5\n          overrides:\n            shard-1:\n              allow_imbalance: true\n",
        ),
    );
    let allowed = check(&root);
    assert!(
        allowed.status.success(),
        "the explicit override clears the intentional shard: {}",
        text(&allowed)
    );
    let _ = fs::remove_dir_all(&root);
}

/// A3: static item-to-shard density is checked even with no snapshot yet.
#[test]
fn static_fan_out_debt_fails_check_before_telemetry_exists() {
    let root = scratch("density");
    write(
        &root,
        ".software-factory/policy.yaml",
        &policy(
            "    options:\n      ci_budgets:\n        e2e:\n          max_items_per_shard: 4\n          shards: 2\n          items: [a, b, c, d, e, f, g, h, i]\n",
        ),
    );

    let failed = check(&root);
    let output = text(&failed);
    assert_eq!(failed.status.code(), Some(1), "{output}");
    assert!(output.contains("e2e"), "names the job: {output}");
    assert!(output.contains("4.5"), "names the item-to-shard ratio: {output}");
    assert!(output.contains("4"), "names the ceiling: {output}");

    write(
        &root,
        ".software-factory/policy.yaml",
        &policy(
            "    options:\n      ci_budgets:\n        e2e:\n          max_items_per_shard: 4\n          shards: 2\n          items: [a, b, c, d, e, f, g, h]\n",
        ),
    );
    let repaired = check(&root);
    assert!(
        repaired.status.success(),
        "the repaired density passes without any snapshot: {}",
        text(&repaired)
    );
    let _ = fs::remove_dir_all(&root);
}

/// A1: the rule is opt-in. Omitting `ci_budgets` leaves the merged defaults
/// inert and silent rather than inventing a ceiling.
#[test]
fn omitted_budget_fields_merge_with_defaults_without_findings() {
    let root = scratch("defaults");
    write(&root, ".software-factory/policy.yaml", &policy(""));
    let silent = check(&root);
    assert!(
        silent.status.success(),
        "an unconfigured opt-in rule is silent: {}",
        text(&silent)
    );

    // Omitting `timing_snapshot` uses the committed default path.
    write(
        &root,
        ".software-factory/policy.yaml",
        &policy("    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 60\n"),
    );
    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({"schema_version": 1, "jobs": {"e2e": {"p50_seconds": 120}}}).to_string(),
    );
    let failed = check(&root);
    assert_eq!(failed.status.code(), Some(1), "{}", text(&failed));
    let _ = fs::remove_dir_all(&root);
}

/// A4: `sf verify` proves the rule fires on its over-budget fixture, and the
/// repaired fixture clears on `sf check`.
#[test]
fn verify_proves_the_fixture_fires_and_the_repair_clears() {
    let root = scratch("verify");
    write(
        &root,
        ".software-factory/policy.yaml",
        &policy("    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 900\n"),
    );
    let fixture = root.join(".software-factory/mutations").join(RULE);
    write(
        &fixture,
        ".software-factory/policy.yaml",
        &policy("    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 900\n"),
    );
    write(
        &fixture,
        ".software-factory/ci-timings.json",
        &json!({"schema_version": 1, "jobs": {"e2e": {"p50_seconds": 1100}}}).to_string(),
    );

    let verified = verify(&root);
    let output = text(&verified);
    assert!(verified.status.success(), "{output}");
    assert!(output.contains("1/1 enabled rules proven to fire"), "{output}");
    assert!(
        output.contains(&format!("✓ {RULE}")),
        "names the rule it proved: {output}"
    );

    let mutation = check(&fixture);
    assert_eq!(
        mutation.status.code(),
        Some(1),
        "the mutation itself earns the finding: {}",
        text(&mutation)
    );

    write(
        &fixture,
        ".software-factory/ci-timings.json",
        &json!({"schema_version": 1, "jobs": {"e2e": {"p50_seconds": 850}}}).to_string(),
    );
    let repaired = check(&fixture);
    assert!(
        repaired.status.success(),
        "the repaired fixture clears: {}",
        text(&repaired)
    );
    let _ = fs::remove_dir_all(&root);
}

/// A1: an opt-in rule with no budgets is not silently enabled by `sf init`.
#[test]
fn init_does_not_enable_an_unconfigured_opt_in_rule() {
    let root = scratch("init");
    let initialized = run(&[
        "init",
        "--root",
        root.to_str().expect("path is utf-8"),
        "--name",
        "probe",
        "--language",
        "rust",
        "--layer",
        "L6",
    ]);
    assert!(
        initialized.status.success(),
        "init succeeds: {}",
        text(&initialized)
    );
    let generated = fs::read_to_string(root.join(".software-factory/policy.yaml"))
        .expect("generated policy is readable");
    assert!(
        !generated.contains(RULE),
        "init cannot invent ceilings, so it must leave the opt-in rule off: {generated}"
    );
    let _ = fs::remove_dir_all(&root);
}
