#!/usr/bin/env python3
"""Run and account for the full cargo-mutants 27.1.0 inventory in CI shards.

The native JSON layout is pinned to sourcefrog/cargo-mutants v27.1.0,
src/{mutant,outcome,output,process,shard}.rs. In particular, total_mutants
counts completed outcomes, end_time is null until finish(), and list entries
have a diff field which scenario.Mutant does not have. No survivor is waived.
"""

from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys


VERSION = "27.1.0"
RUST = "1.97.1"
SCHEMA = "org.searchright.mutation-plan.v1"
MUTANT_FIELDS = {"name", "package", "file", "function", "span", "replacement", "genre"}
COUNTERS = {"CaughtMutant": "caught", "MissedMutant": "missed",
            "Timeout": "timeout", "Unviable": "unviable", "Success": "success"}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"duplicate JSON key: {key}")
        result[key] = value
    return result


def read_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_object,
                      parse_constant=lambda value: require(False, f"nonfinite JSON: {value}"))


def write_json(path: Path, value) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, sort_keys=True, allow_nan=False) + "\n", encoding="utf-8")


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def identity(mutant: dict, *, listed: bool = False) -> str:
    require(isinstance(mutant, dict), "mutant must be an object")
    require(set(mutant) == MUTANT_FIELDS | ({"diff"} if listed else set()),
            "unexpected native mutant fields")
    require(all(isinstance(mutant[key], str) for key in
                ("name", "package", "file", "replacement", "genre")), "invalid mutant identity")
    require(isinstance(mutant["span"], dict), "missing mutant span")
    if listed:
        require(isinstance(mutant["diff"], str), "missing native mutant diff")
    return json.dumps({key: mutant[key] for key in sorted(MUTANT_FIELDS)},
                      sort_keys=True, allow_nan=False)


def inventory(path: Path) -> list:
    value = read_json(path)
    require(isinstance(value, list), f"{path.name} must be an array")
    for mutant in value:
        identity(mutant, listed=True)
    return value


def command(shard: int, shards: int, directory: Path) -> list[str]:
    return ["cargo", "mutants", "--workspace", "--no-shuffle", "--sharding", "round-robin",
            "--shard", f"{shard}/{shards}", "--baseline=run", "--timeout", "120", "--jobs", "2",
            "--output", str(directory)]


def validate_plan(directory: Path) -> tuple[dict, list, list]:
    plan = read_json(directory / "plan.json")
    require(plan["schema_version"] == SCHEMA, "unsupported mutation plan")
    k, n = plan["shard"], plan["shards"]
    require(type(k) is int and type(n) is int and 0 <= k < n <= 256, "invalid shard coordinates")
    require(type(plan["attempt"]) is int and plan["attempt"] > 0, "invalid run attempt")
    require(re.fullmatch(r"[0-9a-f]{40}", plan["commit"]) is not None, "invalid commit identity")
    require(re.fullmatch(r"[0-9]+", plan["run_id"]) is not None, "invalid workflow run identity")
    require(plan["cargo_mutants"] == f"cargo-mutants {VERSION}", "unexpected cargo-mutants version")
    require(plan["rustc"].startswith(f"rustc {RUST} "), "unexpected Rust version")
    require(plan["cargo"].startswith(f"cargo {RUST} "), "unexpected Cargo version")
    require(re.fullmatch(r"[0-9a-f]{64}", plan["cargo_lock_sha256"]) is not None, "invalid lock identity")
    require(plan["command"] == command(k, n, Path(plan["output_directory"])), "mutation command drift")
    full, selected = inventory(directory / "all-mutants.json"), inventory(directory / "shard-mutants.json")
    require(bool(full) and bool(selected), "empty mutation inventory or shard; adjust the complete matrix")
    require(selected == full[k::n], "shard does not match the complete round-robin inventory")
    require(plan["inventory_sha256"] == digest(directory / "all-mutants.json"), "full inventory changed")
    require(plan["shard_sha256"] == digest(directory / "shard-mutants.json"), "shard inventory changed")
    return plan, full, selected


def capture(argv: list[str]) -> str:
    return subprocess.check_output(argv, text=True, timeout=300).strip()


def prepare(directory: Path, *, shard: int, shards: int, commit: str, run_id: str, attempt: int) -> dict:
    require(type(shard) is int and type(shards) is int and 0 <= shard < shards <= 256,
            "invalid shard coordinates")
    require(capture(["git", "rev-parse", "HEAD"]) == commit, "checkout differs from workflow commit")
    directory.mkdir(parents=True, exist_ok=True)
    lock_hash = digest(Path("Cargo.lock"))
    plan = {"schema_version": SCHEMA, "shard": shard, "shards": shards,
            "commit": commit, "run_id": run_id, "attempt": attempt,
            "cargo_mutants": capture(["cargo", "mutants", "--version"]),
            "cargo": capture(["cargo", "--version"]), "rustc": capture(["rustc", "--version"]),
            "cargo_lock_sha256": lock_hash, "output_directory": str(directory),
            "command": command(shard, shards, directory)}
    base = ["cargo", "mutants", "--workspace", "--no-shuffle", "--list", "--json"]
    (directory / "all-mutants.json").write_text(capture(base) + "\n", encoding="utf-8")
    (directory / "shard-mutants.json").write_text(
        capture(base + ["--sharding", "round-robin", "--shard", f"{shard}/{shards}"]) + "\n",
        encoding="utf-8")
    require(digest(Path("Cargo.lock")) == lock_hash, "inventory discovery changed Cargo.lock")
    plan.update(inventory_sha256=digest(directory / "all-mutants.json"),
                shard_sha256=digest(directory / "shard-mutants.json"))
    write_json(directory / "plan.json", plan)
    validate_plan(directory)
    return plan


def execute(directory: Path) -> int:
    plan, _, _ = validate_plan(directory)
    require(plan["output_directory"] == str(directory), "execution output directory changed")
    require(capture(["git", "rev-parse", "HEAD"]) == plan["commit"], "checkout changed after planning")
    require(digest(Path("Cargo.lock")) == plan["cargo_lock_sha256"], "Cargo.lock changed after planning")
    # GNU timeout signals the whole process group and returns a failure on expiry.
    # Its budget is below the job timeout so that checks and uploads can still run.
    result = subprocess.run(["timeout", "--signal=INT", "--kill-after=30s", "45m", *plan["command"]],
                            check=False)
    write_json(directory / "execution.json", {"command": plan["command"], "exit_code": result.returncode})
    return result.returncode


def nonzero_failure(status) -> bool:
    return (isinstance(status, dict) and set(status) == {"Failure"}
            and type(status["Failure"]) is int and status["Failure"] > 0)


def retained_file(directory: Path, name) -> None:
    require(isinstance(name, str) and bool(name), "missing native evidence path")
    relative = Path(name)
    require(not relative.is_absolute() and ".." not in relative.parts, "invalid native evidence path")
    path = directory / relative
    require(directory.resolve() in path.resolve().parents and path.is_file()
            and not path.is_symlink() and path.stat().st_size > 0, f"missing native evidence: {name}")


def validate_phases(outcome: dict, *, baseline: bool) -> None:
    phases = outcome["phase_results"]
    require(isinstance(phases, list) and 1 <= len(phases) <= 2, "missing or invalid phase results")
    require([p["phase"] for p in phases] in (["Build"], ["Build", "Test"]), "unexpected execution phases")
    for phase in phases:
        status = phase["process_status"]
        require(status in ("Success", "Timeout") or nonzero_failure(status),
                "signalled, other or invalid process termination")
        require(type(phase["duration"]) in (int, float) and math.isfinite(phase["duration"])
                and phase["duration"] >= 0, "invalid phase duration")
        require(isinstance(phase["argv"], list) and bool(phase["argv"])
                and all(isinstance(arg, str) for arg in phase["argv"]), "missing native command")
    require(all(p["process_status"] == "Success" for p in phases[:-1]), "continued after a failed phase")
    last, summary = phases[-1], outcome["summary"]
    if baseline:
        require(summary == "Success" and last["phase"] == "Test" and last["process_status"] == "Success",
                "baseline failed or did not run")
    elif summary == "CaughtMutant":
        require(last["phase"] == "Test" and nonzero_failure(last["process_status"]), "invalid caught outcome")
    elif summary == "Unviable":
        require(last["phase"] == "Build" and nonzero_failure(last["process_status"]), "invalid unviable outcome")
    elif summary == "MissedMutant":
        require(last["phase"] == "Test" and last["process_status"] == "Success", "invalid missed outcome")
    elif summary == "Timeout":
        require(last["process_status"] == "Timeout", "invalid timeout outcome")
    else:
        raise ValueError(f"unclassified or unsupported mutant outcome: {summary}")


def assess(directory: Path) -> dict:
    report = {"status": "failed", "evidence_complete": False, "errors": []}
    try:
        plan, _, selected = validate_plan(directory)
        report.update(shard=plan["shard"], shards=plan["shards"], commit=plan["commit"],
                      planned=len(selected), attempt=plan["attempt"])
        execution = read_json(directory / "execution.json")
        require(execution["command"] == plan["command"], "executed command differs from plan")
        require(type(execution["exit_code"]) is int, "missing native exit code")
        report["native_exit_code"] = execution["exit_code"]
        native = directory / "mutants.out"
        require(inventory(native / "mutants.json") == selected, "native inventory differs from plan")
        outcomes = read_json(native / "outcomes.json")
        require(outcomes["cargo_mutants_version"] == VERSION, "native output version changed")
        require(isinstance(outcomes["start_time"], str) and bool(outcomes["start_time"])
                and isinstance(outcomes["end_time"], str) and bool(outcomes["end_time"]),
                "mutation run did not finish")
        require(isinstance(outcomes["outcomes"], list), "missing scenario outcomes")
        baseline, observed, counts = 0, Counter(), Counter()
        for outcome in outcomes["outcomes"]:
            scenario = outcome["scenario"]
            is_baseline = scenario == "Baseline"
            validate_phases(outcome, baseline=is_baseline)
            retained_file(native, outcome["log_path"])
            if is_baseline:
                baseline += 1
            else:
                require(isinstance(scenario, dict) and set(scenario) == {"Mutant"}, "invalid scenario")
                retained_file(native, outcome["diff_path"])
                observed[identity(scenario["Mutant"])] += 1
                counts[COUNTERS[outcome["summary"]]] += 1
        require(baseline == 1, "expected exactly one successful baseline")
        require(observed == Counter(identity(m, listed=True) for m in selected),
                "planned mutants were not accounted for exactly once")
        require(type(outcomes["total_mutants"]) is int and outcomes["total_mutants"] == len(selected),
                "native tested count differs from inventory")
        for key in COUNTERS.values():
            require(type(outcomes[key]) is int and outcomes[key] == counts[key], f"inconsistent {key} count")
        report.update(evidence_complete=True, counts=dict(counts), completed=sum(observed.values()))
        if execution["exit_code"] != 0:
            report["errors"].append(f"native command failed with exit {execution['exit_code']}")
        if counts["missed"] or counts["timeout"]:
            report["errors"].append(f"{counts['missed']} missed mutants and {counts['timeout']} timeouts")
        if not report["errors"]:
            report["status"] = "passed"
    except (OSError, ValueError, KeyError, TypeError) as error:
        report["errors"].append(f"{type(error).__name__}: {error}")
    return report


def aggregate(directory: Path, *, shards: int, commit: str, run_id: str, attempt: int,
              matrix_result: str) -> dict:
    import re
    report = {"status": "failed", "errors": [], "shards": [], "selected_attempts": {}}
    name_re = re.compile(r"^mutation-(plan|result)-shard-(\d+)-attempt-(\d+)$")
    discovered = {}
    for path in sorted(directory.glob("mutation-*-shard-*-attempt-*")):
        match = name_re.match(path.name)
        if not match:
            report["errors"].append(f"{path.name}: unrecognized artifact name")
            continue
        kind, shard_idx, attempt_num = match.group(1), int(match.group(2)), int(match.group(3))
        if shard_idx >= shards or attempt_num < 1 or attempt_num > attempt:
            report["errors"].append(f"{path.name}: artifact shard count or attempt mismatch")
            continue
        discovered[(shard_idx, attempt_num, kind)] = path
    reference, union = None, Counter()
    for k in range(shards):
        attempts = [a for (index, a, _) in discovered if index == k]
        if not attempts:
            report["errors"].append(f"shard {k}: missing plan and result artifacts")
            continue
        latest = max(attempts)
        report["selected_attempts"][str(k)] = latest
        plan_path, result_path = discovered.get((k, latest, "plan")), discovered.get((k, latest, "result"))
        if plan_path is None or result_path is None:
            report["errors"].append(f"shard {k} attempt {latest}: missing plan or result artifact")
            continue
        try:
            early_plan, _, _ = validate_plan(plan_path)
            plan, full, selected = validate_plan(result_path)
            for label, doc in (("plan", early_plan), ("result", plan)):
                require(doc["commit"] == commit and doc["run_id"] == run_id,
                        f"{label}: artifact belongs to another revision or run")
                require(doc["shards"] == shards and doc["shard"] == k and doc["attempt"] == latest,
                        f"{label}: artifact shard count or attempt mismatch")
            require(early_plan == plan, "plan changed after its early upload")
            common = {key: plan[key] for key in ("commit", "run_id", "shards", "cargo_mutants",
                                                "rustc", "cargo", "cargo_lock_sha256", "inventory_sha256")}
            if reference is None:
                reference = common, Counter(identity(m, listed=True) for m in full)
            require(common == reference[0], "shards did not use the same complete inventory and tools")
            union.update(identity(m, listed=True) for m in selected)
            result = assess(result_path)
            report["shards"].append(result)
            if result["status"] != "passed":
                report["errors"].append(f"shard {k}: " + "; ".join(result["errors"]))
        except (OSError, ValueError, KeyError, TypeError) as error:
            report["errors"].append(f"shard {k}: {error}")
    if reference is None or union != reference[1]:
        report["errors"].append("shard union does not cover the full inventory exactly once")
    else:
        report["total_planned"] = sum(reference[1].values())
    if matrix_result != "success":
        report["errors"].append(f"GitHub mutation matrix result: {matrix_result}")
    if not report["errors"]:
        report["status"] = "passed"
    return report


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="operation", required=True)
    for operation in ("plan", "run", "check", "aggregate"):
        child = sub.add_parser(operation)
        child.add_argument("--directory", type=Path, required=True)
        if operation in ("plan", "aggregate"):
            child.add_argument("--shards", type=int, required=True)
            child.add_argument("--commit", required=True)
            child.add_argument("--run-id", required=True)
            child.add_argument("--attempt", type=int, required=True)
        if operation == "plan":
            child.add_argument("--shard", type=int, required=True)
        if operation == "aggregate":
            child.add_argument("--matrix-result", required=True)
            child.add_argument("--output", type=Path, required=True)
    args = vars(parser.parse_args(argv))
    operation, directory = args.pop("operation"), args.pop("directory")
    try:
        if operation == "plan":
            prepare(directory, **args)
            return 0
        if operation == "run":
            return execute(directory)
        if operation == "check":
            result, output = assess(directory), directory / "assessment.json"
        else:
            output = args.pop("output")
            result = aggregate(directory, **args)
        write_json(output, result)
        print(json.dumps(result, indent=2, sort_keys=True))
        return 0 if result["status"] == "passed" else 1
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        print(f"mutation evidence failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
