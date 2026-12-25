"""Exercise the delivery job's exact inline program without any GitHub writes."""

from __future__ import annotations

import contextlib
import copy
import io
import json
from pathlib import Path
import subprocess
import tempfile
import types
import unittest
from unittest.mock import patch

import yaml

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = yaml.safe_load((ROOT / ".github/workflows/pr-delivery.yml").read_text(encoding="utf-8"))
JOB = WORKFLOW["jobs"]["auto-merge"]
PROGRAM_LINES = JOB["steps"][0]["run"].splitlines()
assert PROGRAM_LINES[0] == "python3 - <<'PY'" and PROGRAM_LINES[-1] == "PY"
MODULE = types.ModuleType("pr_auto_merge")
exec(compile("\n".join(PROGRAM_LINES[1:-1]), "pr-delivery.yml:inline-python", "exec"), MODULE.__dict__)

REPOSITORY = "edithatogo/searchright"
REPOSITORY_ID = 1331063740
HEAD = "1768a2ac01ff81770779f259ffcc9cd6e720ae27"
NODE_ID = "PR_kwDOT1ZrvM8AAAABYZe1IA"


def event() -> dict:
    repository = {"full_name": REPOSITORY, "id": REPOSITORY_ID}
    return {
        "number": 872,
        "repository": copy.deepcopy(repository),
        "pull_request": {
            "number": 872,
            "node_id": NODE_ID,
            "state": "open",
            "draft": False,
            "base": {"repo": copy.deepcopy(repository), "ref": "main", "sha": "b" * 40},
            "head": {"repo": copy.deepcopy(repository), "ref": "fix/16-rustdoc", "sha": HEAD},
        },
    }


def stack(position: int = 1) -> dict:
    return {"id": 5500849, "number": 874, "position": position, "size": 2,
            "base": {"ref": "main", "sha": "b" * 40}}


def repository_settings() -> dict:
    return {"full_name": REPOSITORY, "id": REPOSITORY_ID,
            "allow_rebase_merge": True, "allow_squash_merge": True}


def mutation_result(pr: dict) -> dict:
    return {"data": {"enablePullRequestAutoMerge": {"pullRequest": {
        "id": pr["node_id"], "number": pr["number"], "headRefOid": pr["head"]["sha"],
    }}}}


class PullRequestAutoMergeTests(unittest.TestCase):
    def run_program(self, payload: dict, responses: list, environment: dict | None = None,
                    repository_response=None) -> str:
        self.calls = []
        remaining = iter(responses)

        def fake_run(arguments, **kwargs):
            self.calls.append((arguments, kwargs))
            if arguments == ["gh", "api", "--hostname", "github.com",
                             "repos/edithatogo/searchright", "--method", "GET"]:
                response = repository_settings() if repository_response is None else repository_response
            else:
                response = next(remaining)
            if isinstance(response, Exception):
                raise response
            output = response if isinstance(response, str) else json.dumps(response)
            return subprocess.CompletedProcess(arguments, 0, stdout=output)

        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "event.json"
            path.write_text(json.dumps(payload), encoding="utf-8")
            values = {
                "GITHUB_EVENT_NAME": "pull_request",
                "GITHUB_SERVER_URL": "https://github.com",
                "GITHUB_REPOSITORY": REPOSITORY,
                "GITHUB_EVENT_PATH": str(path),
            }
            values.update(environment or {})
            output = io.StringIO()
            with patch.dict(MODULE.os.environ, values, clear=True):
                with patch.object(MODULE.subprocess, "run", side_effect=fake_run):
                    with contextlib.redirect_stdout(output):
                        MODULE.main()
            return output.getvalue()

    def assert_read_only(self) -> None:
        self.assertIn(len(self.calls), (1, 2))
        self.assertEqual(self.calls[0][0], [
            "gh", "api", "--hostname", "github.com",
            "repos/edithatogo/searchright/pulls/872", "--method", "GET",
        ])
        if len(self.calls) == 2:
            self.assertEqual(self.calls[1][0], [
                "gh", "api", "--hostname", "github.com",
                "repos/edithatogo/searchright", "--method", "GET",
            ])

    def test_standalone_pr_retains_cli_auto_rebase_with_head_lease(self) -> None:
        for present in (False, True):
            with self.subTest(explicit_null_stack=present):
                payload = event()
                current = copy.deepcopy(payload["pull_request"])
                if present:
                    current["stack"] = None
                self.run_program(payload, [current, {}])
                self.assertEqual(self.calls[-1][0], [
                    "gh", "pr", "merge", "--auto", "--rebase", "--match-head-commit", HEAD,
                    "https://github.com/edithatogo/searchright/pull/872",
                ])
                self.assertTrue(all(options["check"] is True for _, options in self.calls))

    def test_bottom_stack_member_targeting_main_uses_stack_mutation(self) -> None:
        payload = event()
        current = copy.deepcopy(payload["pull_request"])
        current["stack"] = stack()
        output = self.run_program(payload, [current, mutation_result(current)])
        arguments, options = self.calls[-1]
        self.assertEqual(arguments, ["gh", "api", "--hostname", "github.com", "graphql", "--input", "-"])
        request = json.loads(options["input"])
        self.assertIn("enablePullRequestAutoMerge", request["query"])
        self.assertEqual(request["variables"]["input"], {
            "pullRequestId": NODE_ID, "expectedHeadOid": HEAD,
            "mergeMethod": "REBASE", "includeStack": True,
        })
        self.assertEqual(len(self.calls), 3)
        self.assertIn("Enabled stack rebase auto-merge", output)

    def test_upper_stack_member_preserves_selected_pr_and_head(self) -> None:
        payload = event()
        payload["number"] = payload["pull_request"]["number"] = 869
        payload["pull_request"]["node_id"] = "PR_other_member"
        payload["pull_request"]["base"]["ref"] = "fix/16-rustdoc"
        current = copy.deepcopy(payload["pull_request"])
        current["stack"] = stack(2)
        self.run_program(payload, [current, mutation_result(current)])
        request = json.loads(self.calls[-1][1]["input"])
        self.assertEqual(request["variables"]["input"]["pullRequestId"], "PR_other_member")
        self.assertEqual(request["variables"]["input"]["expectedHeadOid"], HEAD)
        self.assertIs(request["variables"]["input"]["includeStack"], True)

    def test_live_stack_membership_takes_precedence_over_event_metadata(self) -> None:
        payload = event()
        current = copy.deepcopy(payload["pull_request"])
        payload["pull_request"]["stack"] = stack()
        self.run_program(payload, [current, {}])
        self.assertEqual(self.calls[-1][0][:3], ["gh", "pr", "merge"])

    def test_event_must_be_an_open_ready_same_repository_pr_before_api_read(self) -> None:
        changes = [
            lambda p: p["repository"].update(full_name="other/repo"),
            lambda p: p["repository"].update(id=True),
            lambda p: p.update(number=873),
            lambda p: p["pull_request"].update(number=True),
            lambda p: p["pull_request"].update(node_id=""),
            lambda p: p["pull_request"].update(state="closed"),
            lambda p: p["pull_request"].update(draft=True),
            lambda p: p["pull_request"]["head"].update(sha="not-a-commit"),
            lambda p: p["pull_request"]["head"]["repo"].update(full_name="fork/searchright"),
            lambda p: p["pull_request"]["base"]["repo"].update(id=999),
        ]
        for change in changes:
            payload = event()
            change(payload)
            with self.subTest(payload=payload), self.assertRaises(ValueError):
                self.run_program(payload, [])
            self.assertEqual(self.calls, [])

    def test_wrong_event_host_or_repository_context_cannot_call_api(self) -> None:
        for values in [
            {"GITHUB_EVENT_NAME": "push"},
            {"GITHUB_SERVER_URL": "https://other.example"},
            {"GITHUB_REPOSITORY": "other/repo"},
            {"GITHUB_REPOSITORY": "--not-a-repository"},
        ]:
            with self.subTest(values=values), self.assertRaises(ValueError):
                self.run_program(event(), [], values)
            self.assertEqual(self.calls, [])

    def test_stale_head_identity_or_retargeted_pr_cannot_write(self) -> None:
        changes = [
            lambda p: p.update(number=873),
            lambda p: p.update(node_id="PR_other"),
            lambda p: p["head"].update(sha="c" * 40),
            lambda p: p["head"].update(ref="replacement-branch"),
            lambda p: p["base"].update(ref="different-target"),
        ]
        for change in changes:
            payload = event()
            current = copy.deepcopy(payload["pull_request"])
            change(current)
            with self.subTest(current=current), self.assertRaisesRegex(ValueError, "changed"):
                self.run_program(payload, [current])
            self.assert_read_only()

    def test_live_draft_closed_fork_or_repository_mismatch_cannot_write(self) -> None:
        changes = [
            lambda p: p.update(draft=True),
            lambda p: p.update(draft=None),
            lambda p: p.update(state="closed"),
            lambda p: p["head"].update(repo=None),
            lambda p: p["head"]["repo"].update(full_name="fork/searchright"),
            lambda p: p["head"]["repo"].update(id=999),
            lambda p: p["base"]["repo"].update(full_name="other/repo"),
            lambda p: p["base"]["repo"].update(id=999),
        ]
        for change in changes:
            payload = event()
            current = copy.deepcopy(payload["pull_request"])
            change(current)
            with self.subTest(current=current), self.assertRaises(ValueError):
                self.run_program(payload, [current])
            self.assert_read_only()

    def test_target_branch_advancing_does_not_invalidate_unchanged_pr_head(self) -> None:
        payload = event()
        current = copy.deepcopy(payload["pull_request"])
        current["base"]["sha"] = "c" * 40
        self.run_program(payload, [current, {}])
        self.assertIn("--match-head-commit", self.calls[-1][0])

    def test_malformed_stack_metadata_fails_without_ordinary_merge_fallback(self) -> None:
        for value in [[], {}, False, "stack", {**stack(), "id": True},
                      {**stack(), "position": 0}, {**stack(), "position": 3},
                      {**stack(), "size": "2"}]:
            payload = event()
            current = copy.deepcopy(payload["pull_request"])
            current["stack"] = value
            with self.subTest(value=value), self.assertRaises(ValueError):
                self.run_program(payload, [current])
            self.assert_read_only()

    def test_failed_or_malformed_metadata_read_cannot_write(self) -> None:
        failures = [
            subprocess.CalledProcessError(1, ["gh", "api"]),
            subprocess.TimeoutExpired(["gh", "api"], 60),
            "not-json", [], {"errors": [{"message": "Permission denied"}]},
        ]
        for response in failures:
            with self.subTest(response=response), self.assertRaises(
                (subprocess.CalledProcessError, subprocess.TimeoutExpired, ValueError)
            ):
                self.run_program(event(), [response])
            self.assert_read_only()

    def test_ordinary_merge_failure_propagates(self) -> None:
        payload = event()
        with self.assertRaises(subprocess.CalledProcessError):
            self.run_program(payload, [payload["pull_request"], subprocess.CalledProcessError(1, ["gh", "pr", "merge"])])
        self.assertEqual(len(self.calls), 3)

    def test_stack_api_failure_propagates_without_fallback_or_retry(self) -> None:
        for failure in [subprocess.CalledProcessError(1, ["gh", "api", "graphql"]),
                        subprocess.TimeoutExpired(["gh", "api", "graphql"], 60)]:
            payload = event()
            current = copy.deepcopy(payload["pull_request"])
            current["stack"] = stack()
            with self.subTest(failure=failure), self.assertRaises(type(failure)):
                self.run_program(payload, [current, failure])
            self.assertEqual(len(self.calls), 3)

    def test_graphql_errors_and_incomplete_or_mismatched_acknowledgements_fail(self) -> None:
        responses = [
            {"errors": [{"message": "Stack is not eligible"}]},
            {"data": None}, {"data": {}},
            {"data": {"enablePullRequestAutoMerge": {"pullRequest": None}}},
        ]
        for key, value in [("id", "PR_other"), ("number", 869), ("headRefOid", "c" * 40)]:
            response = mutation_result(event()["pull_request"])
            response["data"]["enablePullRequestAutoMerge"]["pullRequest"][key] = value
            responses.append(response)
        for response in responses:
            payload = event()
            current = copy.deepcopy(payload["pull_request"])
            current["stack"] = stack()
            with self.subTest(response=response), self.assertRaises(ValueError):
                self.run_program(payload, [current, response])
            self.assertEqual(len(self.calls), 3)

    def test_squash_only_repository_selects_permitted_method_for_both_pr_types(self) -> None:
        settings = {**repository_settings(), "allow_rebase_merge": False}
        for stacked in (False, True):
            with self.subTest(stacked=stacked):
                payload = event()
                current = copy.deepcopy(payload["pull_request"])
                if stacked:
                    current["stack"] = stack()
                acknowledgement = mutation_result(current) if stacked else {}
                self.run_program(payload, [current, acknowledgement], repository_response=settings)
                arguments, options = self.calls[-1]
                self.assertEqual(len(self.calls), 3)
                if stacked:
                    request = json.loads(options["input"])["variables"]["input"]
                    self.assertEqual(request["mergeMethod"], "SQUASH")
                    self.assertEqual(request["expectedHeadOid"], HEAD)
                    self.assertTrue(request["includeStack"])
                else:
                    self.assertIn("--squash", arguments)
                    self.assertNotIn("--rebase", arguments)
                    self.assertIn("--match-head-commit", arguments)

    def test_invalid_or_unpermitted_repository_merge_policy_cannot_write(self) -> None:
        settings = repository_settings()
        responses = [
            {**settings, "full_name": "other/repo"},
            {**settings, "id": 999},
            {**settings, "allow_rebase_merge": False, "allow_squash_merge": False,
             "allow_merge_commit": True},
            {**settings, "allow_rebase_merge": 1},
            {**settings, "allow_squash_merge": "true"},
            {key: value for key, value in settings.items() if key != "allow_rebase_merge"},
            "not-json", [], {"errors": [{"message": "Permission denied"}]},
            subprocess.CalledProcessError(1, ["gh", "api"]),
            subprocess.TimeoutExpired(["gh", "api"], 60),
        ]
        for response in responses:
            payload = event()
            current = copy.deepcopy(payload["pull_request"])
            with self.subTest(response=response), self.assertRaises(
                (subprocess.CalledProcessError, subprocess.TimeoutExpired, ValueError)
            ):
                self.run_program(payload, [current], repository_response=response)
            self.assert_read_only()

    def test_privileged_workflow_gates_and_checkout_boundary_are_retained(self) -> None:
        self.assertEqual(JOB["needs"], "scope")
        self.assertEqual(JOB["if"], "github.event.pull_request.draft == false && github.event.pull_request.head.repo.full_name == github.repository")
        self.assertEqual(JOB["environment"], "github-issue-write")
        self.assertEqual(JOB["permissions"], {"contents": "write", "pull-requests": "write"})
        self.assertEqual(JOB["timeout-minutes"], 5)
        self.assertEqual(WORKFLOW["permissions"], {"contents": "read"})
        self.assertTrue(all("uses" not in step for step in JOB["steps"]))
        self.assertEqual(JOB["steps"][0]["env"], {"GH_TOKEN": "${{ github.token }}"})


if __name__ == "__main__":
    unittest.main()
