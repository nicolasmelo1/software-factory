#!/bin/sh
# Refresh the committed CI p50 timing snapshot from recent GitHub Actions runs.
# Usage: scripts/refresh-ci-timings.sh [repo] [workflow] [sample] [days]
set -eu
repo="${1:-nicolasmelo1/software-factory}"
workflow="${2:-software-factory.yml}"
sample="${3:-20}"
days="${4:-30}"
out="${CI_TIMINGS_OUT:-.software-factory/ci-timings.json}"
exec python3 - "$repo" "$workflow" "$sample" "$days" "$out" <<'PY'
import datetime, json, statistics, subprocess, sys

repo, workflow = sys.argv[1], sys.argv[2]
sample, days, out = int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]
since = datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(days=days)
runs = json.loads(subprocess.check_output([
    "gh", "run", "list", "--repo", repo, "--workflow", workflow,
    "--limit", str(sample), "--json", "databaseId,createdAt,status,conclusion",
]))
selected = []
for run in runs:
    if run.get("status") != "completed":
        continue
    created = datetime.datetime.fromisoformat(run["createdAt"].replace("Z", "+00:00"))
    if created >= since:
        selected.append(run)
if not selected:
    sys.exit(f"no completed runs for {repo} {workflow} in the last {days} days")
durations = {}
for run in selected:
    payload = json.loads(subprocess.check_output([
        "gh", "api", f"repos/{repo}/actions/runs/{run['databaseId']}/jobs",
    ]))
    for job in payload.get("jobs", []):
        started, completed = job.get("started_at"), job.get("completed_at")
        if not started or not completed:
            continue
        start = datetime.datetime.fromisoformat(started.replace("Z", "+00:00"))
        end = datetime.datetime.fromisoformat(completed.replace("Z", "+00:00"))
        durations.setdefault(job["name"], []).append(max(0.0, (end - start).total_seconds()))
if not durations:
    sys.exit("no job durations found in selected runs")
jobs = {}
for name in sorted(durations):
    median = statistics.median(durations[name])
    jobs[name] = {"p50_seconds": int(median) if float(median).is_integer() else round(median, 1)}
snapshot = {
    "schema_version": 1,
    "generated_at": datetime.datetime.now(datetime.timezone.utc)
        .replace(microsecond=0).isoformat().replace("+00:00", "Z"),
    "source": f"github-actions:{repo}/{workflow}",
    "window": {"sample_size": sample, "since_days": days, "runs_considered": len(selected)},
    "jobs": jobs,
}
with open(out, "w") as handle:
    json.dump(snapshot, handle, indent=2)
    handle.write("\n")
summary = ", ".join(f"{name}={entry['p50_seconds']}s" for name, entry in jobs.items())
print(f"wrote {out} from {len(selected)} run(s): {summary}")
PY
