---
sources:
  - { id: S1, kind: reference, ref: "https://github.com/nicolasmelo1/amy/pull/319", said: "30 days of amy CI telemetry showed p50 PR wall-clock at 18m20s from 21 sequential e2e scenarios and serial Node compatibility; sharding e2e and parallelizing Node cut wall-clock to 8m32s (-53%)" }
  - { id: S2, kind: code, ref: "catalog/", said: "software-factory enforces structural, lock, evidence, and workflow guardrails via declarative catalog rules and sf check" }
  - { id: S3, kind: code, ref: "src/", said: "sf check evaluates rules deterministically offline from repository state and committed artifacts rather than requiring live network access during PR checks" }
touches:
  - catalog/L6/ci-jobs-stay-within-time-budget.yaml
  - src/checks/ci_budget.rs
  - src/checks/mod.rs
  - src/policy.rs
  - src/catalog.rs
  - src/verify.rs
  - tests/ci_budget.rs
  - docs/rules.md
  - docs/reference/policy.md
  - .software-factory/catalog.lock.json
  - plans/next-steps.md
criteria:
  - { id: A1, statement: "A repository can declare CI job time budgets (e.g., max p50 wall-clock duration and max shard imbalance ratio) in its factory policy without requiring live GitHub API calls during offline sf check", proof: "test:tests/ci_budget.rs", sources: [S1, S2, S3] }
  - { id: A2, statement: "sf check names the offending job or shard, its p50 duration, and the budget when a committed timing snapshot exceeds the ceiling or when one shard exceeds the median multiplier", proof: "test:tests/ci_budget.rs", sources: [S1, S2] }
  - { id: A3, statement: "sf check also flags static fan-out debt when a sharded job's item-to-shard ratio exceeds a declared ceiling (for example, more than N scenarios per shard) even before new telemetry is recorded", proof: "test:tests/ci_budget.rs", sources: [S1, S2] }
  - { id: A4, statement: "sf verify proves the rule fires on a synthetic over-budget or imbalanced fixture and clears on its repair", proof: "test:tests/ci_budget.rs", sources: [S2] }
crosses:
  - { mechanism: catalog, answer: works, proof: "test:tests/ci_budget.rs (A1-A3): adds the new L6 CI time-budget rule to the catalog and locks it in catalog.lock.json" }
  - { mechanism: policy-merge, answer: works, proof: "test:tests/ci_budget.rs (A1): policy CI budget fields merge cleanly with defaults when omitted" }
  - { mechanism: mutation-fixtures, answer: works, proof: "test:tests/ci_budget.rs (A4): sf verify proves the rule fires on an over-budget fixture and clears on repair" }
  - { mechanism: inertness, answer: works, proof: "test:tests/ci_budget.rs (A2-A3): rule activates only when ci_budgets is configured and emits real findings when violated" }
  - { mechanism: overlay, answer: n/a, why: "CI time budgets are opt-in per-repository policy fields; overlay runs without policy skip the rule" }
  - { mechanism: generated-docs, answer: works, proof: "`sf docs --check` after adding the new L6 rule to docs/rules.md" }
  - { mechanism: plans, answer: works, proof: "the cadence inertness arm only adds the opt-in CI-budget reason; plan declaration and cadence behaviour are unchanged" }
  - { mechanism: init-and-interview, answer: works, proof: "test:tests/ci_budget.rs (A1): init leaves an unconfigured opt-in CI-budget rule off" }
  - { mechanism: tightening, answer: works, proof: "test:src/checks/tightening.rs: L2.POLICY_ONLY_TIGHTENS compares ci_budgets ceilings, job removals and overrides" }
guarantee:
  - { holds: "a repository that declares CI time budgets and refreshes its committed snapshot with the documented procedure gets deterministic findings before sequential test growth or shard imbalance crosses a ceiling", not_against: "a snapshot nobody refreshes (the offline evaluator measures the committed file, not live CI), or transient runner queue spikes that do not move p50" }
failures:
  - { step: "reading CI timing data during sf check", when: "the check tries to call the GitHub Actions API on every PR without credentials or network", goes_to: "read a committed or cached timing snapshot produced by a scheduled/manual refresh command so sf check stays deterministic and offline" }
  - { step: "flagging a single inherently long end-to-end scenario", when: "one scenario (such as a full-project workflow test) legitimately takes longer than the median shard", goes_to: "allow per-item or per-job budget overrides in policy so intentional long scenarios are explicit rather than noisy false positives" }
cut:
  - "Automatic rewriting of .github/workflows/*.yml: workflow edits stay deliberate and human-reviewed under L2.FACTORY_CONFIG_IS_LOCKED"
  - "Automatic sharding execution: covered in the follow-up plan (sf-shards-growing-suites-on-demand.md) which reuses the timing schema introduced here"
  - "Runner billing optimization across OS multipliers (macOS/Windows): out of scope for the first budget rule"
deviations:
  - "src/checks/cadence.rs: inertness reason for the opt-in ci_budget kind"
  - "src/checks/tightening.rs: L2.POLICY_ONLY_TIGHTENS compares ci_budgets direction"
  - "src/fixtures.rs: built-in mutation fixture and repair ship beside the rule"
  - "src/init.rs: init must not enable an unconfigured opt-in rule"
  - "scripts/refresh-ci-timings.sh: reproducible snapshot refresh procedure"
  - "README.md and docs/concepts/the-seven-layers.md: regenerated rule summary"
exit: "A repository declaring CI time budgets gets deterministic sf check findings when job p50 duration, shard imbalance, or items-per-shard density crosses its ceiling, and sf verify proves the rule fires and clears"
---
# CI jobs stay within their time budget

As a repository grows, test suites and evidence scenarios accumulate one PR at a time until a single job dominates PR wall-clock time (as seen in `amy`, where 21 sequential scenarios pushed p50 PR latency to 18m20s before sharding cut it to 8m32s). Because each added test only adds seconds, nobody notices until CI is already painful.

This plan adds an opt-in CI time-budget and shard-balance guardrail to `software-factory`. Repositories declare ceilings for job p50 duration, shard imbalance, and item-per-shard density; `sf check` evaluates them deterministically offline against a timing snapshot and static suite manifest, naming the exact job or shard that crossed the line.

The snapshot records its generation time, source and sampling window, and `scripts/refresh-ci-timings.sh` recomputes it from recent GitHub Actions runs; the budgets catch growth only while that committed snapshot is refreshed.
