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

/// A1: declared ceilings require the telemetry that measures them; an empty or
/// misnamed snapshot cannot silently switch the measurement off.
#[test]
fn missing_telemetry_for_a_declared_budget_is_a_finding() {
    let root = scratch("missing");
    write(
        &root,
        ".software-factory/policy.yaml",
        &policy("    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 900\n"),
    );
    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({"schema_version": 1, "jobs": {}}).to_string(),
    );
    let missing_job = check(&root);
    let output = text(&missing_job);
    assert_eq!(missing_job.status.code(), Some(1), "{output}");
    assert!(output.contains("e2e"), "names the job: {output}");
    assert!(output.contains("no p50"), "names the missing measurement: {output}");
    assert!(output.contains("900s"), "names the budget: {output}");

    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({"schema_version": 1, "jobs": {"e2ee": {"p50_seconds": 100}}}).to_string(),
    );
    let typo = check(&root);
    let output = text(&typo);
    assert_eq!(typo.status.code(), Some(1), "{output}");
    assert!(output.contains("no p50"), "a misnamed job stays red: {output}");

    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({"schema_version": 1, "jobs": {"e2e": {"p50_seconds": 100}}}).to_string(),
    );
    let repaired = check(&root);
    assert!(
        repaired.status.success(),
        "the named job with its p50 clears: {}",
        text(&repaired)
    );

    fs::remove_file(root.join(".software-factory/ci-timings.json")).expect("snapshot is removed");
    let absent = check(&root);
    assert_eq!(
        absent.status.code(),
        Some(1),
        "a missing snapshot cannot hide a declared budget: {}",
        text(&absent)
    );
    let _ = fs::remove_dir_all(&root);
}

/// A2: a declared shard budget also requires at least two shard timings.
#[test]
fn missing_shard_telemetry_for_a_declared_budget_is_a_finding() {
    let root = scratch("missing-shards");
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
        &json!({"schema_version": 1, "jobs": {"e2e": {"p50_seconds": 500, "shards": {"only": 500}}}})
            .to_string(),
    );
    let failed = check(&root);
    let output = text(&failed);
    assert_eq!(failed.status.code(), Some(1), "{output}");
    assert!(
        output.contains("fewer than 2 shard"),
        "names the missing shard data: {output}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// A2: a shard's duration override is a ceiling of its own, separate from
/// `allow_imbalance`; crossing it fails even when the imbalance is exempt.
#[test]
fn a_shard_override_ceiling_is_applied_separately_from_imbalance() {
    let root = scratch("shard-override");
    write(
        &root,
        ".software-factory/policy.yaml",
        &policy(
            "    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 900\n          max_shard_imbalance: 1.5\n          overrides:\n            shard-1:\n              max_p50_seconds: 600\n              allow_imbalance: true\n",
        ),
    );
    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({
            "schema_version": 1,
            "jobs": {"e2e": {"p50_seconds": 500, "shards": {
                "shard-1": 700, "shard-2": 300, "shard-3": 300
            }}}
        })
        .to_string(),
    );
    let failed = check(&root);
    let output = text(&failed);
    assert_eq!(failed.status.code(), Some(1), "{output}");
    assert!(output.contains("shard-1"), "names the shard: {output}");
    assert!(output.contains("700s"), "names its p50: {output}");
    assert!(output.contains("600s"), "names the override ceiling: {output}");

    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({
            "schema_version": 1,
            "jobs": {"e2e": {"p50_seconds": 500, "shards": {
                "shard-1": 550, "shard-2": 300, "shard-3": 300
            }}}
        })
        .to_string(),
    );
    let repaired = check(&root);
    assert!(
        repaired.status.success(),
        "the shard under its override clears: {}",
        text(&repaired)
    );
    let _ = fs::remove_dir_all(&root);
}

/// A declared override is a budget too: its target must have a measurement in
/// the snapshot, and an allow_imbalance exception needs a real shard target.
#[test]
fn a_declared_override_requires_its_target_measurement() {
    let root = scratch("override-missing");
    write(
        &root,
        ".software-factory/policy.yaml",
        &policy(
            "    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 900\n          overrides:\n            shard-1:\n              max_p50_seconds: 600\n",
        ),
    );
    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({
            "schema_version": 1,
            "jobs": {"e2e": {"p50_seconds": 500, "shards": {"shard-2": 300, "shard-3": 300}}}
        })
        .to_string(),
    );
    let missing = check(&root);
    let output = text(&missing);
    assert_eq!(missing.status.code(), Some(1), "{output}");
    assert!(output.contains("shard-1"), "names the override target: {output}");
    assert!(output.contains("600s"), "names the override ceiling: {output}");
    assert!(
        output.contains("no measurement"),
        "names the missing measurement: {output}"
    );

    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({
            "schema_version": 1,
            "jobs": {"e2e": {"p50_seconds": 500, "shards": {
                "shard-1": 550, "shard-2": 300, "shard-3": 300
            }}}
        })
        .to_string(),
    );
    let repaired = check(&root);
    assert!(
        repaired.status.success(),
        "the measured override target clears: {}",
        text(&repaired)
    );

    write(
        &root,
        ".software-factory/policy.yaml",
        &policy(
            "    options:\n      ci_budgets:\n        e2e:\n          max_shard_imbalance: 1.5\n          overrides:\n            shard-9:\n              allow_imbalance: true\n",
        ),
    );
    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({
            "schema_version": 1,
            "jobs": {"e2e": {"p50_seconds": 500, "shards": {"shard-2": 300, "shard-3": 300}}}
        })
        .to_string(),
    );
    let unknown = check(&root);
    let output = text(&unknown);
    assert_eq!(unknown.status.code(), Some(1), "{output}");
    assert!(
        output.contains("shard-9") && output.contains("allow_imbalance"),
        "an exception with no target is named: {output}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// A repair cannot escape the scratch copy through absolute or `..` paths.
#[test]
fn a_repair_cannot_write_outside_the_fixture_copy() {
    let root = scratch("escape");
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
    let outside = root.join(".software-factory/mutations/outside.txt");
    write(&root, ".software-factory/mutations/outside.txt", "untouched");
    let escape = json!({"../outside.txt": "tampered"}).to_string();
    write(&fixture, ".repair.json", &escape);
    let verified = verify(&root);
    let output = text(&verified);
    assert_eq!(verified.status.code(), Some(1), "{output}");
    assert!(
        output.contains("not a relative path"),
        "names the unsafe repair path: {output}"
    );
    assert_eq!(
        fs::read_to_string(&outside).expect("outside sentinel is readable"),
        "untouched",
        "the escape path left the external file alone"
    );

    let absolute = root.join("absolute.txt");
    let absolute_repair = json!({
        absolute.to_string_lossy().to_string(): "tampered"
    })
    .to_string();
    write(&fixture, ".repair.json", &absolute_repair);
    let verified = verify(&root);
    let output = text(&verified);
    assert_eq!(verified.status.code(), Some(1), "{output}");
    assert!(
        output.contains("not a relative path"),
        "rejects an absolute repair path: {output}"
    );
    assert!(!absolute.exists(), "the absolute path was never written");
    let _ = fs::remove_dir_all(&root);
}

/// The refresh procedure is reproducible: the script computes p50 durations
/// from recent runs and records the sampling window instead of a bare number.
#[cfg(unix)]
#[test]
fn the_refresh_script_computes_p50_and_records_its_window() {
    use std::os::unix::fs::PermissionsExt;

    let root = scratch("refresh");
    let bin = root.join("bin");
    fs::create_dir_all(&bin).expect("fake bin directory is created");
    let fake = bin.join("gh");
    fs::write(
        &fake,
        "#!/bin/sh\ncase \"$*\" in\n  *\"run list\"*) printf '%s' \"$FAKE_RUNS\" ;;\n  *\"api\"*) printf '%s' \"$FAKE_JOBS\" ;;\nesac\n",
    )
    .expect("fake gh is written");
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).expect("fake gh is executable");
    let runs = json!([{
        "databaseId": 1,
        "createdAt": "2099-01-01T00:00:00Z",
        "status": "completed",
        "conclusion": "success"
    }])
    .to_string();
    let jobs = json!({"jobs": [{
        "name": "factory",
        "started_at": "2099-01-01T00:00:00Z",
        "completed_at": "2099-01-01T00:01:40Z"
    }]})
    .to_string();
    let out = root.join("ci-timings.json");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/refresh-ci-timings.sh");
    let output = Command::new("sh")
        .arg(script)
        .args(["owner/repo", "ci.yml", "5", "30"])
        .env("PATH", path)
        .env("CI_TIMINGS_OUT", &out)
        .env("FAKE_RUNS", runs)
        .env("FAKE_JOBS", jobs)
        .output()
        .expect("refresh script runs");
    assert!(output.status.success(), "{}", text(&output));
    let snapshot: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&out).expect("snapshot is written"))
            .expect("snapshot is JSON");
    assert_eq!(snapshot["schema_version"], 1);
    assert_eq!(snapshot["jobs"]["factory"]["p50_seconds"], 100);
    assert_eq!(snapshot["window"]["runs_considered"], 1);
    assert_eq!(snapshot["window"]["sample_size"], 5);
    assert!(snapshot["generated_at"].is_string());
    let _ = fs::remove_dir_all(&root);
}

/// A2: a zero median cannot turn shard imbalance detection green silently.
#[test]
fn a_zero_median_is_not_silently_green() {
    let root = scratch("zero-median");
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
            "jobs": {"e2e": {"shards": {"a": 0, "b": 0, "c": 900}}}
        })
        .to_string(),
    );
    let failed = check(&root);
    let output = text(&failed);
    assert_eq!(failed.status.code(), Some(1), "{output}");
    assert!(output.contains("e2e"), "names the job: {output}");
    assert!(
        output.contains("non-positive median"),
        "names the invalid median: {output}"
    );
    assert!(output.contains("0s"), "names the measured median: {output}");

    write(
        &root,
        ".software-factory/ci-timings.json",
        &json!({
            "schema_version": 1,
            "jobs": {"e2e": {"shards": {"a": 300, "b": 300, "c": 300}}}
        })
        .to_string(),
    );
    let repaired = check(&root);
    assert!(
        repaired.status.success(),
        "balanced positive shards clear: {}",
        text(&repaired)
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
    let bad_repair = json!({
        ".software-factory/ci-timings.json":
            json!({"schema_version": 1, "jobs": {"e2e": {"p50_seconds": 1200}}}).to_string()
    })
    .to_string();
    write(&fixture, ".repair.json", &bad_repair);
    let failed_verify = verify(&root);
    let output = text(&failed_verify);
    assert_eq!(failed_verify.status.code(), Some(1), "{output}");
    assert!(
        output.contains("repair did not clear"),
        "verify proves the repair clears too: {output}"
    );

    let budget_policy = policy(
        "    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 900\n",
    );
    let disabled_repair = json!({
        ".software-factory/policy.yaml": budget_policy.replace("enabled: true", "enabled: false")
    })
    .to_string();
    write(&fixture, ".repair.json", &disabled_repair);
    let disabled_verify = verify(&root);
    let output = text(&disabled_verify);
    assert_eq!(disabled_verify.status.code(), Some(1), "{output}");
    assert!(
        output.contains("disabled rule"),
        "disabling the rule is not a repair: {output}"
    );

    let raised_repair = json!({
        ".software-factory/policy.yaml": policy(
            "    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 9000\n"
        )
    })
    .to_string();
    write(&fixture, ".repair.json", &raised_repair);
    let raised_verify = verify(&root);
    let output = text(&raised_verify);
    assert_eq!(raised_verify.status.code(), Some(1), "{output}");
    assert!(
        output.contains("max_p50_seconds"),
        "raising the budget is not a repair: {output}"
    );

    let runtime_policy = format!(
        "{}  L2.RUNNING_TOOLCHAIN_MATCHES_THE_PIN:\n    enabled: true\n",
        policy("    options:\n      ci_budgets:\n        e2e:\n          max_p50_seconds: 900\n")
    );
    let abort_repair = json!({
        ".software-factory/policy.yaml": runtime_policy,
        ".nvmrc": "99.99.99\n"
    })
    .to_string();
    write(&fixture, ".repair.json", &abort_repair);
    let aborted_verify = verify(&root);
    let output = text(&aborted_verify);
    assert_eq!(aborted_verify.status.code(), Some(1), "{output}");
    assert!(
        output.contains("stopped the rule from running"),
        "a preflight abort cannot pass as a repaired rule: {output}"
    );

    let good_repair = json!({
        ".software-factory/ci-timings.json":
            json!({"schema_version": 1, "jobs": {"e2e": {"p50_seconds": 850}}}).to_string()
    })
    .to_string();
    write(&fixture, ".repair.json", &good_repair);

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
