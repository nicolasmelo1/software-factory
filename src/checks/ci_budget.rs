//! L6 — CI jobs stay within their time budget.
//!
//! Budgets live in the policy, timings live in a committed snapshot, and the
//! check reads both offline: no GitHub API call is needed during `sf check`.

use super::Ctx;
use crate::catalog::Rule;
use crate::finding::Finding;
use crate::policy::{CiBudget, Options, POLICY_PATH};
use anyhow::Result;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Where a committed timing snapshot lives unless policy names another path.
pub const DEFAULT_SNAPSHOT: &str = ".software-factory/ci-timings.json";

/// The snapshot schema this binary understands.
const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Default, Deserialize)]
struct Snapshot {
    #[serde(default)]
    schema_version: u32,
    #[serde(default)]
    jobs: BTreeMap<String, JobTiming>,
}

#[derive(Debug, Default, Deserialize)]
struct JobTiming {
    #[serde(default)]
    p50_seconds: Option<f64>,
    #[serde(default)]
    shards: BTreeMap<String, f64>,
    #[serde(default)]
    items: Vec<ItemTiming>,
}

#[derive(Debug, Clone, Deserialize)]
struct ItemTiming {
    name: String,
    #[serde(default)]
    shard: Option<String>,
    #[serde(default)]
    p50_seconds: Option<f64>,
}

enum SnapshotLoad {
    Missing,
    Loaded(Snapshot),
    Malformed(String),
}

pub fn run(rule: &Rule, opts: &Options, ctx: &Ctx) -> Result<Vec<Finding>> {
    if opts.ci_budgets.is_empty() {
        return Ok(Vec::new());
    }
    let snapshot_path = opts.timing_snapshot.as_deref().unwrap_or(DEFAULT_SNAPSHOT);
    let snapshot = match load_snapshot(ctx.root, snapshot_path) {
        SnapshotLoad::Missing => Snapshot::default(),
        SnapshotLoad::Loaded(snapshot) => snapshot,
        SnapshotLoad::Malformed(why) => {
            return Ok(vec![malformed(rule, snapshot_path, &why)]);
        }
    };
    if snapshot.schema_version > SCHEMA_VERSION {
        return Ok(vec![unsupported_schema(
            rule,
            snapshot_path,
            snapshot.schema_version,
        )]);
    }
    let mut findings = Vec::new();
    for (job, budget) in &opts.ci_budgets {
        let timing = snapshot.jobs.get(job);
        findings.extend(job_findings(rule, job, budget, timing, snapshot_path));
    }
    Ok(findings)
}

/// Why an enabled CI-budget rule can never produce a finding here, if it can't.
pub fn inert_reason(options: &Options, root: &Path) -> Option<String> {
    if options.ci_budgets.is_empty() {
        return Some(
            "no `ci_budgets` configured: the rule is opt-in and has no CI job budget to evaluate"
                .to_string(),
        );
    }
    let snapshot = options.timing_snapshot.as_deref().unwrap_or(DEFAULT_SNAPSHOT);
    let static_manifest = options
        .ci_budgets
        .values()
        .any(|budget| !budget.items.is_empty() && budget.shards.is_some_and(|shards| shards > 0));
    if !root.join(snapshot).exists() && !static_manifest {
        return Some(format!(
            "no timing snapshot at `{snapshot}` and no static `items`/`shards` manifest in `ci_budgets`: it can never measure a CI job"
        ));
    }
    None
}

fn load_snapshot(root: &Path, rel: &str) -> SnapshotLoad {
    let body = match std::fs::read_to_string(root.join(rel)) {
        Ok(body) => body,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return SnapshotLoad::Missing;
        }
        Err(error) => return SnapshotLoad::Malformed(error.to_string()),
    };
    match serde_json::from_str::<Snapshot>(&body) {
        Ok(snapshot) => SnapshotLoad::Loaded(snapshot),
        Err(error) => SnapshotLoad::Malformed(error.to_string()),
    }
}

fn malformed(rule: &Rule, path: &str, why: &str) -> Finding {
    Finding::new(
        &rule.id,
        rule.severity,
        path,
        "snapshot:malformed",
        format!("CI timing snapshot `{path}` is malformed: {why}"),
    )
    .expected("a JSON timing snapshot produced from recorded CI timings")
    .actual(why.to_string())
}

fn unsupported_schema(rule: &Rule, path: &str, found: u32) -> Finding {
    Finding::new(
        &rule.id,
        rule.severity,
        path,
        "snapshot:schema",
        format!(
            "CI timing snapshot `{path}` has schema_version {found}, but this binary reads {SCHEMA_VERSION}"
        ),
    )
    .expected(format!("schema_version {SCHEMA_VERSION}"))
    .actual(format!("schema_version {found}"))
}

fn job_findings(
    rule: &Rule,
    job: &str,
    budget: &CiBudget,
    timing: Option<&JobTiming>,
    path: &str,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    findings.extend(density_finding(rule, job, budget, timing, path));
    findings.extend(job_p50_finding(rule, job, budget, timing, path));
    if let Some(timing) = timing {
        findings.extend(shard_findings(rule, job, budget, timing, path));
        findings.extend(item_findings(rule, job, budget, timing, path));
    }
    findings
}

fn density_finding(
    rule: &Rule,
    job: &str,
    budget: &CiBudget,
    timing: Option<&JobTiming>,
    path: &str,
) -> Option<Finding> {
    let ceiling = budget.max_items_per_shard?;
    let items = match budget.items.is_empty() {
        true => timing?.items.len(),
        false => budget.items.len(),
    };
    let shards = budget.shards.or_else(|| timing.map(|t| t.shards.len()))?;
    if items == 0 || shards == 0 {
        return None;
    }
    let ratio = items as f64 / shards as f64;
    if ratio <= ceiling {
        return None;
    }
    let location = match budget.items.is_empty() {
        true => path,
        false => POLICY_PATH,
    };
    Some(
        Finding::new(
            &rule.id,
            rule.severity,
            location,
            format!("density:{job}"),
            format!(
                "CI job `{job}` declares {items} items across {shards} shard(s) ({ratio:.2} items per shard), over its budget of {ceiling} items per shard"
            ),
        )
        .expected(format!("at most {ceiling} items per shard"))
        .actual(format!("{ratio:.2} items per shard")),
    )
}

fn job_p50_finding(
    rule: &Rule,
    job: &str,
    budget: &CiBudget,
    timing: Option<&JobTiming>,
    path: &str,
) -> Option<Finding> {
    let ceiling = budget.max_p50_seconds?;
    let p50 = timing?.p50_seconds?;
    if p50 <= ceiling {
        return None;
    }
    Some(
        Finding::new(
            &rule.id,
            rule.severity,
            path,
            format!("p50:{job}"),
            format!(
                "CI job `{job}` p50 is {}s, over its budget of {}s",
                fmt_secs(p50),
                fmt_secs(ceiling)
            ),
        )
        .expected(format!("p50 <= {}s", fmt_secs(ceiling)))
        .actual(format!("{}s", fmt_secs(p50))),
    )
}

fn shard_findings(
    rule: &Rule,
    job: &str,
    budget: &CiBudget,
    timing: &JobTiming,
    path: &str,
) -> Vec<Finding> {
    let Some(limit) = budget.max_shard_imbalance else {
        return Vec::new();
    };
    if timing.shards.len() < 2 {
        return Vec::new();
    }
    let median = median(timing.shards.values().copied());
    if median <= 0.0 {
        return Vec::new();
    }
    timing
        .shards
        .iter()
        .filter_map(|(name, &p50)| {
            let ratio = p50 / median;
            if ratio <= limit || shard_exempt(budget, timing, name) {
                return None;
            }
            Some(
                Finding::new(
                    &rule.id,
                    rule.severity,
                    path,
                    format!("imbalance:{job}:{name}"),
                    format!(
                        "shard `{name}` of CI job `{job}` has p50 {}s, {ratio:.2}x the median shard p50 {}s (budget: at most {limit}x)",
                        fmt_secs(p50),
                        fmt_secs(median)
                    ),
                )
                .expected(format!("shard p50 <= {limit}x median"))
                .actual(format!("{ratio:.2}x median")),
            )
        })
        .collect()
}

fn shard_exempt(budget: &CiBudget, timing: &JobTiming, shard: &str) -> bool {
    if budget
        .overrides
        .get(shard)
        .is_some_and(|entry| entry.allow_imbalance)
    {
        return true;
    }
    timing.items.iter().any(|item| {
        item.shard.as_deref() == Some(shard)
            && budget
                .overrides
                .get(&item.name)
                .is_some_and(|entry| entry.allow_imbalance)
    })
}

fn item_findings(
    rule: &Rule,
    job: &str,
    budget: &CiBudget,
    timing: &JobTiming,
    path: &str,
) -> Vec<Finding> {
    timing
        .items
        .iter()
        .filter_map(|item| {
            let p50 = item.p50_seconds?;
            let ceiling = item_ceiling(budget, &item.name)?;
            if p50 <= ceiling {
                return None;
            }
            Some(
                Finding::new(
                    &rule.id,
                    rule.severity,
                    path,
                    format!("item-p50:{job}:{}", item.name),
                    format!(
                        "CI item `{}` in job `{job}` has p50 {}s, over its budget of {}s",
                        item.name,
                        fmt_secs(p50),
                        fmt_secs(ceiling)
                    ),
                )
                .expected(format!("p50 <= {}s", fmt_secs(ceiling)))
                .actual(format!("{}s", fmt_secs(p50))),
            )
        })
        .collect()
}

fn item_ceiling(budget: &CiBudget, name: &str) -> Option<f64> {
    budget
        .overrides
        .get(name)
        .and_then(|entry| entry.max_p50_seconds)
        .or(budget.max_p50_seconds)
}

fn median(values: impl Iterator<Item = f64>) -> f64 {
    let mut sorted: Vec<f64> = values.collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if sorted.is_empty() {
        return 0.0;
    }
    let mid = sorted.len() / 2;
    match sorted.len() % 2 {
        0 => (sorted[mid - 1] + sorted[mid]) / 2.0,
        _ => sorted[mid],
    }
}

fn fmt_secs(value: f64) -> String {
    match value.fract().abs() < f64::EPSILON {
        true => format!("{}", value as u64),
        false => format!("{value:.1}"),
    }
}
