---
base: cd6dc9037b25e5992092a68e7af1ae7c23392ae4
sources:
  - { id: S1, kind: reference, ref: "https://github.com/nicolasmelo1/amy/pull/319", said: "Amy distributes 21 scenarios through a custom runner, six fixed shards and a stable required check." }
  - { id: S2, kind: code, ref: "src/checks/ci_budget.rs", said: "Snapshot v1 stores job, shard and item timings. Density currently uses a static or historical shard count." }
  - { id: S3, kind: code, ref: "scripts/refresh-ci-timings.sh", said: "The refresh script collects job p50 only. LPT needs observations keyed by suite and item." }
  - { id: S4, kind: decision, said: "Declare suites by job in policy. Each references one ordered manifest of unique nonblank IDs and nonempty argv arrays with a nonblank executable. Reject competing item lists or static shard counts for that job." }
  - { id: S5, kind: decision, said: "Require positive integers max_shards and target_items_per_shard. Optional target_duration_seconds must be finite and positive. For N items set D=ceil(N/target_items_per_shard), T=ceil(sum(estimated_seconds)/target_duration_seconds) when both inputs exist, otherwise T=0." }
  - { id: S6, kind: decision, said: "Match jobs[suite].items by ID. Ignore removed items. Estimate missing p50s with the median of known current items, averaging the middle pair. Reject duplicate IDs, invalid durations, malformed snapshots and unsupported versions." }
  - { id: S7, kind: decision, said: "Separate deterministic plan identity from execution identity. The planner publishes SHA-256 of the exact plan bytes independently of the artifact. CI supplies the expected revision, run ID and attempt independently of reports." }
  - { id: S8, kind: decision, said: "Accept only complete evidence from the current attempt. Compare assignments and observed outcomes by identity and multiplicity before aggregation. A retry requires a fresh full attempt." }
  - { id: S9, kind: reference, ref: "docs/method.md", said: "Prove observable effects independently of runner output and exercise each property against its own planted fault." }
  - { id: S10, kind: decision, said: "At implementation replace A3, A5 and A10 test markers with property:src/shard.rs#floor_count, property:src/shard.rs#duplicate_for_missing and property:src/shard.rs#accept_replay respectively. Keep CLI regressions and run each through L5.EVERY_PROPERTY_HAS_A_FALSIFIER." }
touches:
  - src/shard.rs
  - src/ci_timings.rs
  - src/checks/ci_budget.rs
  - src/checks/tightening.rs
  - src/main.rs
  - src/policy.rs
  - src/docs.rs
  - scripts/refresh-ci-timings.sh
  - tests/shard.rs
  - tests/shard_workflow.rs
  - tests/ci_budget.rs
  - docs/reference/cli.md
  - docs/reference/policy.md
  - docs/guides/sharding.md
  - plans/sf-shards-growing-suites-on-demand.md
  - plans/next-steps.md
criteria:
  - id: A1
    statement: "Sharding is opt-in. Existing policies and init remain unchanged. Merge explicit suite settings without replacing zero with defaults. Reject unknown suites and invalid limits before emitting a matrix."
    proof: "test:tests/shard.rs"
    sources: [S1, S4, S5]
  - id: A2
    statement: "Reject empty, ambiguous or invalid manifests before spawning children. Preserve argv boundaries including spaces and shell metacharacters. Execute only local manifest commands by ID without implicit shell expansion."
    proof: "test:tests/shard.rs"
    sources: [S4, S9]
  - id: A3
    statement: "Use min(N, max_shards, max(1,D,T)). Test exact boundaries, one over, 1/1 and cap saturation. Report cap pressure and predicted duration overruns including a single oversized item."
    proof: "test:tests/shard.rs"
    sources: [S5, S10]
  - id: A4
    statement: "Without usable history use manifest-order round-robin. Otherwise apply LPT by descending estimated duration then ascending ID, assigning to the lightest shard then lowest one-based index. Exercise partial history, ties, zeroes and invalid data."
    proof: "test:tests/shard.rs"
    sources: [S2, S6]
  - id: A5
    statement: "Across generated sizes, caps, ties and sparse histories, require nonempty shards and exact multiset equality with manifest IDs. Replacing one ID with another must fail even with unchanged cardinality."
    proof: "test:tests/shard.rs"
    sources: [S4, S9, S10]
  - id: A6
    statement: "sf shard plan --suite NAME --out FILE emits only matrix JSON on stdout. Identical inputs yield byte-identical versioned plans recording suite, manifest digest, strategy, count, ordered assignments and estimates. Matrix indices match the plan exactly."
    proof: "test:tests/shard.rs"
    sources: [S1, S7]
  - id: A7
    statement: "sf shard run --plan FILE --shard k/n validates schema, expected digest, manifest, partition and bounds before spawning. Changing timings after planning cannot change execution. Compare independent child-written markers with assigned IDs and order."
    proof: "test:tests/shard.rs"
    sources: [S4, S7, S9]
  - id: A8
    statement: "Stop on spawn error, signal or nonzero exit. Return failure, retain prior timings, record the offending item and mark remaining items unexecuted. Report-write errors fail. Verify absence of later child markers."
    proof: "test:tests/shard.rs"
    sources: [S1, S9]
  - id: A9
    statement: "Refresh from verified complete attempts only, once per attempt. Preserve v1 metadata and job measurements. Compute shard and item p50s from recorded durations. Round-trip two samples through refresh, offline check and replanning to demonstrate changed assignments."
    proof: "test:tests/ci_budget.rs"
    sources: [S2, S3, S8]
  - id: A10
    statement: "sf shard verify --plan FILE --reports DIR requires one valid report per shard and one timed success per assigned ID in order. Reject foreign, missing, duplicate, misplaced, malformed, failed, skipped, stale or replayed evidence."
    proof: "test:tests/shard.rs"
    sources: [S7, S8, S10]
  - id: A11
    statement: "Exercise the published workflow with one and multiple shards. The stable aggregator requires successful planning, successful matrix and successful verification. Fail on skipped, cancelled or failed dependencies, absent artifacts and verifier errors even when matrix status is green."
    proof: "test:tests/shard_workflow.rs"
    sources: [S1, S8, S9]
  - id: A12
    statement: "Offline CI budget density uses current manifest size and planned count for dynamic suites. Keep historical p50 and imbalance checks independent. Prove stale counts cannot mask violations, missing required telemetry still fails and legacy static budgets retain behavior."
    proof: "test:tests/ci_budget.rs"
    sources: [S2, S4, S5]
crosses:
  - { mechanism: policy-merge, answer: works, proof: "test:tests/shard.rs (A1-A2) defaults, invalid overrides and conflicting declarations" }
  - { mechanism: tightening, answer: works, proof: "test:src/checks/tightening.rs compare against baseline, refuse removing a protected suite or raising its max_shards, preserve existing budget protections" }
  - { mechanism: generated-docs, answer: works, proof: "sf docs --check and test:tests/shard_workflow.rs run the documented example" }
  - { mechanism: commands, answer: works, proof: "test:tests/shard.rs invokes all three real subcommands, plan and verify never execute manifest commands" }
  - { mechanism: init-and-interview, answer: works, proof: "test:tests/shard.rs (A1) initialize a scratch repository and assert no implicit suite" }
  - { mechanism: inertness, answer: works, proof: "test:tests/ci_budget.rs (A12) a suite alone enables no budget and a budget alone schedules no work" }
guarantee:
  - holds: "A green required check accounts for exactly one successful observation of each declared item on its assigned shard in this attempt, using one pinned plan."
    not_against: "Forged evidence from a compromised runner, undeclared scenarios, duplicate external side effects or a guarantee of optimal wall-clock time."
failures:
  - { step: sizing, when: "Rounding or the cap changes silently", goes_to: "With four items per shard and a 240s target, assert counts 1, 2 and 6 for (4,240), (5,240) and (21,1080) under cap ten. Lower the last cap to five and require saturation." }
  - { step: balancing, when: "A reversed sort or a wrong bin passes a coverage-only test", goes_to: "For two shards and A=8, B=7, C=6, D=5, E=4 assert [A,D,E] and [B,C]. With no observations require [A,C,E] and [B,D]." }
  - { step: planning, when: "Zero-duration ties leave empty shards", goes_to: "Seed each shard once in sorted order before greedy placement. Accept finite nonnegative item durations. Missing snapshot or no matching observations means round-robin." }
  - { step: dispatch, when: "Artifact or checkout drifts", goes_to: "Require expected plan digest and execution identity on run and verify. Check local manifest digest including argv. Reject wrong revision, suite, version, index, total or assignment before accepting evidence." }
  - { step: reporting, when: "Reports collide or an earlier run is replayed", goes_to: "Use distinct artifact directories. Bind versioned reports to plan digest, revision, run, attempt, shard and total. Validate raw records before indexing. Diagnose the offending shard and item." }
  - { step: aggregation, when: "An upstream job disappears or verification fails", goes_to: "Use fromJSON, fail-fast false, per-shard uploads even on failure and an always() aggregator needing both jobs. Require explicit success and propagate verifier exit. Never accept missing reports." }
  - { step: testing, when: "Workflow tests merely search YAML for command names", goes_to: "Parse the guide example, exercise its actual gate script with synthetic dependency states and real CLI artifacts. Replace verification with unconditional success and require the negative case to catch it." }
  - { step: verification, when: "The verifier always fails or counts records without checking identity", goes_to: "Start green, corrupt one field at a time, require the specific diagnostic and nonzero exit, restore and rerun green. Include swapped shard IDs, unchanged totals, prior attempt and a changed command under an unchanged ID." }
  - { step: falsification, when: "A property passes vacuously or fails for unrelated reasons", goes_to: "Run shard::property:: clean, with each SF_FALSIFIER separately and clean again. Require the named assertion to fail on the mutant. Build failures, empty filters and unrelated failures invalidate the proof." }
cut:
  - "Automatic workflow edits, provisioning, cross-runner work stealing, partial retries and splitting individual scenarios."
  - "Provider-specific scheduling inside the planner. The guide owns GitHub Actions transport and the stable required check."
exit: "A growing suite scales within its cap. The stable check accepts a complete run, rejects corrupted or replayed evidence, and passes again after repair. All three named falsifiers fail their intended assertions and clean runs pass."
---
# `sf` shards growing suites on demand

Plan once, execute the recorded assignments and verify every result against the same plan.
Use measurements from complete runs to balance the next one.
