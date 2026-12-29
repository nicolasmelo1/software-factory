---
sources:
  - { id: S1, kind: reference, ref: "https://github.com/nicolasmelo1/amy/pull/319", said: "amy had to add a custom scripts/run-e2e-shard.ts and hardcode matrix.shard: [1..6] plus an aggregator job to parallelize 21 e2e scenarios without breaking required status checks" }
  - { id: S2, kind: reference, ref: "plans/ci-jobs-stay-within-time-budget.md", said: "the CI time-budget guardrail introduces a committed timing snapshot schema per job/item that can also drive duration-aware shard planning" }
  - { id: S3, kind: code, ref: "src/", said: "sf provides deterministic CLI subcommands that CI workflows can invoke directly" }
touches:
  - src/shard.rs
  - src/main.rs
  - src/policy.rs
  - src/docs.rs
  - tests/shard.rs
  - docs/reference/cli.md
  - docs/reference/policy.md
  - docs/reference/templates.md
  - plans/next-steps.md
criteria:
  - { id: A1, statement: "sf provides an opt-in sharding subcommand (e.g., `sf shard plan`) that reads a declared suite manifest and optional timing snapshot, computes a dynamic shard count bounded by a configured max_shards ceiling, and emits a GitHub Actions matrix JSON payload", proof: "test:tests/shard.rs", sources: [S1, S2, S3] }
  - { id: A2, statement: "When timing data is present, `sf shard plan` assigns items using longest-processing-time-first (LPT) bin-packing so heavy scenarios are isolated and total wall-clock across shards is minimized; without timing data, it falls back to deterministic round-robin", proof: "test:tests/shard.rs", sources: [S1, S2] }
  - { id: A3, statement: "`sf shard run --shard <k>/<n>` executes the exact items assigned to shard k with per-item timing output and fails fast on the first non-zero exit code, replacing per-repository custom sharding scripts", proof: "test:tests/shard.rs", sources: [S1, S3] }
  - { id: A4, statement: "Every shard plan covers 100% of declared suite items with zero duplicates and zero omissions, and pairs with a stable aggregator job template so repository rulesets never break when shard count scales up or down", proof: "test:tests/shard.rs", sources: [S1] }
crosses:
  - { mechanism: policy-merge, answer: works, proof: "test:tests/shard.rs (A1): shard suite manifest and max_shards fields merge cleanly with default empty policy" }
  - { mechanism: generated-docs, answer: works, proof: "`sf docs --check` after documenting `sf shard` in docs/reference/cli.md and policy.md" }
  - { mechanism: commands, answer: works, proof: "test:tests/shard.rs (A1, A3): registers `sf shard plan` and `sf shard run` in src/main.rs so prose names real commands" }
guarantee:
  - { holds: "a repository that opts into `sf shard` scales its parallel CI matrix automatically as scenarios grow—up to its declared max_shards cap—without editing workflow YAML, breaking required status checks, or dropping any scenario", not_against: "splitting a single monolithic scenario internally across multiple runners" }
failures:
  - { step: "scaling shard count automatically", when: "a suite grows to dozens of items and spawns too many concurrent runners", goes_to: "enforce an explicit max_shards cap in policy so runner concurrency limits and setup overhead stay bounded" }
  - { step: "changing shard count dynamically", when: "GitHub Repository Rulesets require a fixed status check name like `e2e`", goes_to: "ship a lightweight aggregator job template (`needs: <matrix-job>`, `if: always()`) that always reports the stable check name" }
cut:
  - "Mutating .github/workflows/*.yml automatically in place: dynamic GitHub Actions matrices (`fromJSON(...)`) achieve automatic scaling without touching hash-locked workflow files"
  - "Cross-host distributed test execution inside a single test file: sharding operates at the declared item/file/scenario level"
exit: "`sf shard plan` and `sf shard run` partition and execute a declared suite with LPT duration balancing (or round-robin fallback), enforce max_shards, cover all items once, and document a dynamic matrix + aggregator template"
---
# `sf` shards growing suites on demand

Once `ci-jobs-stay-within-time-budget.md` detects that a suite or job has outgrown a single runner, repositories should not have to write and maintain bespoke sharding scripts (like `scripts/run-e2e-shard.ts`) or manually bump hardcoded matrix arrays every time new scenarios land.

This plan adds opt-in dynamic sharding to `sf` itself: `sf shard plan` computes a duration-balanced (LPT) matrix JSON bounded by `max_shards` from the suite manifest and timing snapshot, and `sf shard run` executes each shard with per-item timings. Paired with a stable aggregator job in GitHub Actions, suites scale automatically as they grow without editing workflow YAML or breaking required status checks.
