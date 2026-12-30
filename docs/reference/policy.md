# Pointing the policy at your repository

One rule, several settings. Several checkouts, one policy. And the escape
hatch for a check this tool cannot express.

## One rule, different settings per package

A monorepo needs the same rule twice: a complexity ceiling of 12 in the new
packages and 20 in the one nobody has had time to split up. Write the policy
key as `RULE@name`:

```yaml
rules:
  L1.COMPLEXITY_CEILING:
    enabled: true
    options: {max: 12, scope: ["packages/api/**", "packages/web/**"]}

  L1.COMPLEXITY_CEILING@legacy:
    enabled: true
    options: {max: 20, scope: ["packages/legacy/**"]}
```

Both resolve to one catalog rule with one written reason, and each instance
gets its own findings and its own ratchet entries — so paying down the legacy
debt does not require touching the other packages' allowance.

## Repositories that are checked together

Some invariants only exist *between* repositories: a public contract and the
private service that serves it, a schema and the client generated from it.
Neither checkout can see the other, so nothing in either notices when they
drift.

Declare the other checkouts — usually symlinks to sibling clones — and one
policy governs all of them:

```yaml
project:
  name: acme-workspace
  languages: [python, typescript]
  roots: ["acme-public", "acme-private"]
```

Findings keep the declared prefix (`acme-private/packages/api/handler.py`), so
a rule reads the same wherever the checkout actually lives. Symlinks are
followed **only** for declared roots, never during the ordinary walk — a
package manager's symlink farm would otherwise be walked as source.

Each repository can still run its own `sf check` for its own rules. The
workspace runs the ones that are about the relationship.

## Checks this tool cannot express

Some drift is only decidable by regenerating: export the API schema, run the
generator, compare. No glob or query says that, and a hash lock cannot either,
because the artifact is *supposed* to change whenever its source does.

`L2.DERIVED_ARTIFACTS_MATCH_THEIR_SOURCE` runs a command instead:

```yaml
  L2.DERIVED_ARTIFACTS_MATCH_THEIR_SOURCE:
    enabled: true
    options:
      run: "make export-openapi && git diff --exit-code -- contracts/"
```

What that buys over a plain CI step is everything around it: the written reason
printed where it fails, a mutation fixture proving it still fails when it
should, a place in the same report, and a policy that cannot be quietly
loosened. It is also the bridge for a bespoke checker a team already has —
wrap it, and it gets the same treatment as everything else.

Commands are **refused unless asked for**:

```sh
sf check --allow-commands      # or SF_ALLOW_COMMANDS=1
```

A policy file is data that travels with a clone, so running whatever it says
would make cloning a repository dangerous. Without the flag the rule still
reports — a check that did not run is not a check that passed.

## Keeping CI jobs inside a time budget

`L6.CI_JOBS_STAY_WITHIN_TIME_BUDGET` is opt-in. Declare one entry per CI job
under `ci_budgets` in the rule's options; a job with no entry is not measured:

```yaml
rules:
  L6.CI_JOBS_STAY_WITHIN_TIME_BUDGET:
    enabled: true
    options:
      timing_snapshot: ".software-factory/ci-timings.json"
      ci_budgets:
        e2e:
          max_p50_seconds: 900
          max_shard_imbalance: 1.5
          max_items_per_shard: 4
          shards: 6
          items: [checkout, search, billing, onboarding]
          overrides:
            full-project-workflow:
              max_p50_seconds: 1500
              allow_imbalance: true
```

The checks read a committed JSON snapshot rather than the GitHub API, so
`sf check` stays deterministic and offline during a pull request. The default
snapshot path is `.software-factory/ci-timings.json`; a scheduled or manual CI
refresh runs `scripts/refresh-ci-timings.sh`, which computes each job's p50
over completed GitHub Actions runs (default: last 20 runs, last 30 days) and
writes the file with its provenance. The repository commits the refreshed file:

```json
{
  "schema_version": 1,
  "generated_at": "2026-12-30T05:44:49Z",
  "source": "github-actions:nicolasmelo1/software-factory/software-factory.yml",
  "window": { "sample_size": 20, "since_days": 30, "runs_considered": 17 },
  "jobs": {
    "e2e": {
      "p50_seconds": 1100,
      "shards": { "1": 700, "2": 400 },
      "items": [
        { "name": "full-project-workflow", "shard": "1", "p50_seconds": 900 },
        { "name": "checkout", "shard": "2", "p50_seconds": 200 }
      ]
    }
  }
}
```

`generated_at`, `source`, and `window` record when and from what the snapshot
was sampled. The budgets only catch growth while this file is refreshed: an
unrefreshed snapshot is a stale measurement, not live CI, so schedule the
refresh in CI rather than relying on the first commit alone.

`max_p50_seconds` is compared with the job's `p50_seconds`. Every shard p50 is
compared with the job's median shard p50 times `max_shard_imbalance`; the
finding names the shard, its p50, the median and the multiplier. A non-positive
median shard p50 is reported as invalid telemetry instead of silently skipping
the imbalance check. When
`max_items_per_shard` is set, the static `items` and `shards` fields (falling
back to the snapshot's item and shard lists) are used to flag fan-out debt even
before any new telemetry is recorded. Findings name the offending job or shard,
the measured duration or ratio, and the ceiling it crossed.

`overrides` is keyed by item or shard name. `max_p50_seconds` on an override replaces the job ceiling for that item or shard,
and `allow_imbalance: true` marks an intentionally long shard (for example one
full-project scenario) as explicit rather than noisy. Shard p50 entries are
checked against their own override ceiling (falling back to the job ceiling);
`allow_imbalance` only exempts the median-ratio check. A job entry with no
`ci_budgets` at all is inert: `L5.NO_INERT_RULE` says so unless the rule is
disabled with a written reason.
