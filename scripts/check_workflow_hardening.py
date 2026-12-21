#!/usr/bin/env python3
"""Apply conservative security and reproducibility rules to GitHub workflows."""

from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github" / "workflows"
QUALIFICATIONS = Path("verification/workflows/reusable-callees.json")
QUALIFICATION_SCHEMA = "org.searchright.reusable-workflow-qualifications.v1"
WORKFLOW_PIN = re.compile(
    r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+/\.github/workflows/[^/@]+\.ya?ml@([0-9a-f]{40})"
)
# GitHub's reusable-caller syntax excludes executable-job keys such as
# timeout-minutes, runs-on and steps. See the owning Track 16 qualification note.
CALLER_KEYS = {
    "name", "uses", "with", "secrets", "strategy", "needs", "if",
    "concurrency", "permissions", "cache-mode",
}
QUALIFICATION_FIELDS = {
    "uses", "source_snapshot", "source_sha256", "source_git_blob_sha1",
    "maximum_timeout_minutes", "expected_job_timeouts", "fixed_inputs",
}
CONSEQUENTIAL_WRITE_PERMISSIONS = {
    "actions",
    "checks",
    "contents",
    "deployments",
    "discussions",
    "issues",
    "packages",
    "pages",
    "pull-requests",
    "repository-projects",
    "statuses",
}


def has_write(permission_map: object) -> bool:
    if permission_map == "write-all":
        return True
    if not isinstance(permission_map, dict):
        return False
    return any(
        key in CONSEQUENTIAL_WRITE_PERMISSIONS and str(value).lower() == "write"
        for key, value in permission_map.items()
    )


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def check_caller(label: str, job: dict, permissions: object, qualifications: dict,
                 errors: list[str]) -> None:
    unsupported = sorted(str(key) for key in set(job) - CALLER_KEYS)
    if unsupported:
        errors.append(f"{label}: unsupported reusable caller keys: {unsupported}")
    uses = job.get("uses")
    if not isinstance(uses, str) or WORKFLOW_PIN.fullmatch(uses) is None:
        errors.append(f"{label}: reusable caller requires a full immutable workflow pin")
        return
    qualification = qualifications.get(uses)
    if qualification is None:
        errors.append(f"{label}: no exact reusable qualification for {uses}")
        return
    inputs = job.get("with", {})
    fixed = qualification["fixed_inputs"]
    if (not isinstance(inputs, dict) or set(inputs) != set(fixed)
            or any(type(inputs[name]) is not type(value) or inputs[name] != value
                   for name, value in fixed.items())):
        errors.append(f"{label}: caller inputs differ from the fixed qualification")
    if not (permissions == "read-all" or (
        isinstance(permissions, dict)
        and all(value in ("read", "none") for value in permissions.values())
    )):
        errors.append(f"{label}: qualified reusable caller must remain read-only")
    if job.get("secrets") not in (None, {}):
        errors.append(f"{label}: qualified reusable caller must not forward secrets")
    if job.get("cache-mode") != "none":
        errors.append(f"{label}: qualified reusable caller requires cache-mode: none")


def check_workflow(label: str, text: str, qualifications: dict, errors: list[str],
                   counts: dict, *, qualified_source: bool = False) -> dict | None:
    try:
        workflow = yaml.safe_load(text)
    except yaml.YAMLError as exc:
        errors.append(f"{label}: invalid YAML: {exc}")
        return None
    if not isinstance(workflow, dict):
        errors.append(f"{label}: workflow must be a mapping")
        return None
    if "pull_request_target" in text:
        errors.append(f"{label}: pull_request_target is prohibited")
    if workflow.get("permissions") == "write-all":
        errors.append(f"{label}: write-all permissions are prohibited")
    jobs = workflow.get("jobs")
    if not isinstance(jobs, dict) or not jobs:
        errors.append(f"{label}: workflow has no jobs")
        return workflow
    for job_name, job in jobs.items():
        counts["jobs_checked"] += 1
        job_label = f"{label}/{job_name}"
        if not isinstance(job, dict):
            errors.append(f"{job_label}: job must be a mapping")
            continue
        effective_permissions = job.get("permissions", workflow.get("permissions"))
        if "uses" in job:
            if qualified_source:
                errors.append(f"{job_label}: nested reusable calls are not qualified")
            else:
                check_caller(job_label, job, effective_permissions, qualifications, errors)
        elif type(job.get("timeout-minutes")) is not int or job["timeout-minutes"] <= 0:
            errors.append(f"{job_label}: a positive integer timeout-minutes is required")
        if has_write(effective_permissions):
            if not job.get("environment"):
                errors.append(f"{job_label}: write-capable job requires a protected environment")
            triggers = str(workflow.get(True, workflow.get("on", "")))
            condition = str(job.get("if", ""))
            if "pull_request" in triggers and "pull_request" not in condition:
                errors.append(f"{job_label}: write-capable job must be excluded from pull requests")
        steps = job.get("steps", [])
        if not isinstance(steps, list):
            errors.append(f"{job_label}: steps must be a list")
            continue
        for step in steps:
            if not isinstance(step, dict):
                continue
            uses = str(step.get("uses", ""))
            if qualified_source and uses and not uses.startswith("./"):
                if re.fullmatch(r"[^@\s]+@[0-9a-f]{40}", uses) is None:
                    errors.append(f"{job_label}: qualified callee action must use an immutable pin")
            if uses.startswith("actions/checkout@"):
                counts["checkouts_checked"] += 1
                settings = step.get("with", {})
                if not isinstance(settings, dict) or settings.get("persist-credentials") is not False:
                    errors.append(f"{job_label}: checkout must set persist-credentials: false")
            run = step.get("run")
            if isinstance(run, str):
                if re.search(r"\bcurl\b.*\|\s*(?:ba)?sh\b", run):
                    errors.append(f"{job_label}: curl-to-shell is prohibited")
                if "cargo install " in run:
                    for line in run.splitlines():
                        if "cargo install " not in line:
                            continue
                        local_path_install = " --path " in line
                        if " --locked" not in line or (
                            not local_path_install and " --version " not in line
                        ):
                            errors.append(f"{job_label}: cargo install must be exact and locked")
    return workflow


def read_qualifications(errors: list[str], counts: dict) -> dict:
    result = {}
    try:
        document = json.loads((ROOT / QUALIFICATIONS).read_text(encoding="utf-8"),
                              object_pairs_hook=unique_object)
        if (not isinstance(document, dict)
                or set(document) != {"schema_version", "qualifications"}
                or document["schema_version"] != QUALIFICATION_SCHEMA
                or not isinstance(document["qualifications"], list)):
            raise ValueError("invalid reusable qualification catalogue")
    except (OSError, UnicodeError, ValueError) as exc:
        errors.append(f"{QUALIFICATIONS}: {exc}")
        return result

    for entry in document["qualifications"]:
        if not isinstance(entry, dict) or set(entry) != QUALIFICATION_FIELDS:
            errors.append("unexpected qualification fields")
            continue
        uses = entry["uses"]
        match = WORKFLOW_PIN.fullmatch(uses) if isinstance(uses, str) else None
        if match is None:
            errors.append("qualification requires a full immutable workflow pin")
            continue
        if uses in result:
            errors.append(f"duplicate reusable qualification: {uses}")
            continue
        limit, expected, fixed = (entry["maximum_timeout_minutes"],
                                  entry["expected_job_timeouts"], entry["fixed_inputs"])
        if type(limit) is not int or not 1 <= limit <= 360:
            errors.append(f"{uses}: invalid qualified timeout maximum")
            continue
        if (not isinstance(expected, dict) or not expected
                or any(not isinstance(key, str) or type(value) is not int
                       or not 1 <= value <= limit for key, value in expected.items())
                or not isinstance(fixed, dict)
                or any(not isinstance(key, str) for key in fixed)):
            errors.append(f"{uses}: invalid qualified jobs or fixed inputs")
            continue
        if "standards_revision" in fixed and fixed["standards_revision"] != match.group(1):
            errors.append(f"{uses}: fixed standards_revision differs from the workflow pin")
        result[uses] = entry
        relative = entry["source_snapshot"]
        if (not isinstance(relative, str) or Path(relative).is_absolute()
                or ".." in Path(relative).parts
                or Path(relative).parts[:2] != ("verification", "workflows")):
            errors.append(f"{uses}: snapshot must stay inside verification/workflows")
            continue
        source = ROOT / relative
        if (source.is_symlink() or not source.resolve().is_relative_to(ROOT.resolve())
                or not source.resolve().is_relative_to((ROOT / "verification/workflows").resolve())):
            errors.append(f"{uses}: snapshot must be a regular file inside its review directory")
            continue
        try:
            raw = source.read_bytes()
            text = raw.decode("utf-8")
        except (OSError, UnicodeError) as exc:
            errors.append(f"{uses}: cannot read qualified source: {exc}")
            continue
        if hashlib.sha256(raw).hexdigest() != entry["source_sha256"]:
            errors.append(f"{uses}: source SHA-256 mismatch")
        blob = b"blob " + str(len(raw)).encode("ascii") + b"\0" + raw
        if hashlib.sha1(blob).hexdigest() != entry["source_git_blob_sha1"]:
            errors.append(f"{uses}: source Git blob mismatch")
        workflow = check_workflow(relative, text, {}, errors, counts, qualified_source=True)
        if workflow is None:
            continue
        trigger = workflow.get("on", workflow.get(True))
        call = trigger.get("workflow_call") if isinstance(trigger, dict) else None
        inputs = call.get("inputs", {}) if isinstance(call, dict) else None
        if not isinstance(inputs, dict) or set(inputs) != set(fixed):
            errors.append(f"{uses}: callee input contract differs from fixed inputs")
        else:
            kinds = {"string": str, "boolean": bool, "number": (int, float)}
            for name, definition in inputs.items():
                kind = definition.get("type") if isinstance(definition, dict) else None
                expected_type = kinds.get(kind)
                value = fixed[name]
                valid_type = expected_type is not None and isinstance(value, expected_type)
                if kind == "number" and isinstance(value, bool):
                    valid_type = False
                if not valid_type:
                    errors.append(f"{uses}: fixed input {name} has the wrong declared type")
        jobs = workflow.get("jobs")
        if not isinstance(jobs, dict) or set(jobs) != set(expected):
            errors.append(f"{uses}: callee job set differs from its qualification")
            continue
        for name, job in jobs.items():
            timeout = job.get("timeout-minutes") if isinstance(job, dict) else None
            if type(timeout) is not int or timeout <= 0:
                errors.append(f"{uses}/{name}: callee timeout must be a positive integer")
            if type(timeout) is int and timeout > limit:
                errors.append(f"{uses}/{name}: callee timeout exceeds the qualified maximum")
            if type(timeout) is not int or timeout != expected[name]:
                errors.append(f"{uses}/{name}: callee timeout differs from its qualification")
    return result


def main() -> int:
    errors: list[str] = []
    counts = {"jobs_checked": 0, "checkouts_checked": 0}
    qualified_counts = {"jobs_checked": 0, "checkouts_checked": 0}
    qualifications = read_qualifications(errors, qualified_counts)
    paths = sorted(WORKFLOWS.glob("*.yml"))
    for path in paths:
        check_workflow(path.name, path.read_text(encoding="utf-8"), qualifications, errors, counts)
    receipt = {
        "schema_version": "org.searchright.workflow-hardening-receipt.v1",
        "status": "failed" if errors else "passed",
        "workflows_checked": len(paths),
        **counts,
        "reusable_qualifications_checked": len(qualifications),
        "qualified_callee_jobs_checked": qualified_counts["jobs_checked"],
        "qualified_callee_checkouts_checked": qualified_counts["checkouts_checked"],
        "errors": errors,
        "limitations": [
            "Static workflow review only; GitHub environment protection, rulesets and runner state require remote evidence.",
            "Reusable snapshots qualify exact source and fixed inputs only; they neither run nor activate the caller or callee.",
        ],
    }
    print(json.dumps(receipt, indent=2, sort_keys=True))
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
