"""Hypothesis state-machine tests for searchright-mcp authority boundaries.

Validates that:
1. The searchright-mcp server initializes cleanly over stdio.
2. Both supported protocol eras advertise their expected tools.
3. Schema-valid screening exclusions are refused at the actual authority boundary.
4. Randomly generated invalid payloads never cause server panics or unhandled exceptions.
"""
from __future__ import annotations

import json
import os
import queue
import subprocess
import tempfile
import threading
import time
import unittest
from collections import deque
from pathlib import Path
from typing import Any

import yaml
from jsonschema import Draft202012Validator, FormatChecker

try:
    from hypothesis import settings
    from hypothesis.stateful import RuleBasedStateMachine, initialize, invariant, rule
    import hypothesis.strategies as st

    HAVE_HYPOTHESIS = True
except ImportError:
    HAVE_HYPOTHESIS = False

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
if not TARGET.is_absolute():
    TARGET = ROOT / TARGET
BINARY = TARGET / "debug" / ("searchright-mcp.exe" if os.name == "nt" else "searchright-mcp")
LEGACY_PROTOCOL = "2025-11-25"
CURRENT_PROTOCOL = "2026-07-28"
MAX_RESPONSE_BYTES = 4 * 1024 * 1024


class McpStdioClient:
    """Synchronous JSON-RPC stdio client with guarded timeout for searchright-mcp."""

    def __init__(self, cwd: Path | None = None) -> None:
        self.temp_dir = tempfile.TemporaryDirectory(prefix="searchright-mcp-test-")
        self.store_root = Path(self.temp_dir.name)
        env = dict(os.environ)
        env["SEARCHRIGHT_MCP_STORE_ROOT"] = str(self.store_root)

        self.process = subprocess.Popen(
            [str(BINARY)],
            cwd=str(cwd or ROOT),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
        )
        self.msg_id = 0
        self.request_meta: dict[str, Any] | None = None
        self.responses: queue.Queue[bytes | Exception] = queue.Queue()
        self.stderr_chunks: deque[bytes] = deque(maxlen=8)
        self.readers = [
            threading.Thread(target=self._read_stdout, daemon=True),
            threading.Thread(target=self._read_stderr, daemon=True),
        ]
        for reader in self.readers:
            reader.start()

    def _read_stdout(self) -> None:
        assert self.process.stdout is not None
        try:
            while True:
                line = self.process.stdout.readline(MAX_RESPONSE_BYTES + 1)
                if len(line) > MAX_RESPONSE_BYTES:
                    raise RuntimeError("MCP response exceeded the test client's byte limit")
                if not line:
                    raise RuntimeError("MCP stdout closed before a response")
                self.responses.put(line)
        except (OSError, ValueError, RuntimeError) as error:
            self.responses.put(error)

    def _read_stderr(self) -> None:
        assert self.process.stderr is not None
        try:
            while chunk := os.read(self.process.stderr.fileno(), 4096):
                self.stderr_chunks.append(chunk)
        except (OSError, ValueError):
            return

    def _send(self, payload: dict[str, Any]) -> None:
        if not self.process.stdin:
            raise RuntimeError("process stdin closed")
        self.process.stdin.write((json.dumps(payload) + "\n").encode("utf-8"))
        self.process.stdin.flush()

    def notify(self, method: str) -> None:
        self._send({"jsonrpc": "2.0", "method": method})

    def rpc(self, method: str, params: dict[str, Any] | None = None, timeout: float = 3.0) -> dict[str, Any]:
        self.msg_id += 1
        payload = {
            "jsonrpc": "2.0",
            "id": self.msg_id,
            "method": method,
        }
        if params is not None or self.request_meta is not None:
            payload["params"] = dict(params or {})
            if self.request_meta is not None:
                payload["params"]["_meta"] = self.request_meta
        self._send(payload)
        deadline = time.monotonic() + timeout
        while True:
            try:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise queue.Empty
                response_line = self.responses.get(timeout=remaining)
            except queue.Empty as error:
                # Never block on stderr.read() while the server is still alive.
                stderr_out = b"".join(self.stderr_chunks).decode("utf-8", errors="replace")
                raise TimeoutError(f"server timed out after {timeout}s on {method}: {stderr_out}") from error
            if isinstance(response_line, Exception):
                raise response_line
            response = json.loads(response_line)
            if "id" not in response and "method" in response:
                continue
            assert response.get("jsonrpc") == "2.0", response
            assert response.get("id") == self.msg_id, response
            return response

    def close(self) -> None:
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=1)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=3)
        if self.process.stdin:
            try:
                self.process.stdin.close()
            except OSError:
                pass
        for reader in self.readers:
            reader.join(timeout=1)
        if self.process.stdout:
            try:
                self.process.stdout.close()
            except OSError:
                pass
        if self.process.stderr:
            try:
                self.process.stderr.close()
            except OSError:
                pass
        self.temp_dir.cleanup()


if HAVE_HYPOTHESIS:

    class McpAuthorityStateMachine(RuleBasedStateMachine):
        """Hypothesis stateful test enforcing Searchright MCP authority constraints."""

        protocol_version = LEGACY_PROTOCOL
        expected_tool_count = 32

        def __init__(self) -> None:
            super().__init__()
            self.client = McpStdioClient()
            self.initialized = False
            self.tools: set[str] = set()
            self.unauthorized_exclusion_attempts = 0
            self.rejected_exclusion_count = 0

        @initialize()
        def initialize_server(self) -> None:
            client_info = {"name": "hypothesis-authority-tester", "version": "1.0"}
            if self.protocol_version == CURRENT_PROTOCOL:
                self.client.request_meta = {
                    "io.modelcontextprotocol/protocolVersion": CURRENT_PROTOCOL,
                    "io.modelcontextprotocol/clientInfo": client_info,
                    "io.modelcontextprotocol/clientCapabilities": {"elicitation": {"form": {}}},
                }
                resp = self.client.rpc("server/discover", {})
                assert "result" in resp, f"Discovery failed: {resp}"
                assert CURRENT_PROTOCOL in resp["result"]["supportedVersions"], resp
            else:
                resp = self.client.rpc(
                    "initialize",
                    {"protocolVersion": self.protocol_version, "capabilities": {}, "clientInfo": client_info},
                )
                assert "result" in resp, f"Initialization failed: {resp}"
                assert resp["result"]["protocolVersion"] == self.protocol_version
                self.client.notify("notifications/initialized")
            self.initialized = True

            tools_resp = self.client.rpc("tools/list", {})
            assert "result" in tools_resp
            self.tools = {tool["name"] for tool in tools_resp["result"]["tools"]}
            assert len(self.tools) == self.expected_tool_count, self.tools
            # Always exercise the authority refusal, even if generated rules select only parsers.
            self.attempt_agent_unauthorized_exclusion("review-a", "record-a", "agent-a", "out_of_scope")

        @rule(
            review_id=st.text(min_size=3, max_size=16, alphabet=st.characters(whitelist_categories=("Ll", "Nd"))),
            record_id=st.text(min_size=3, max_size=16, alphabet=st.characters(whitelist_categories=("Ll", "Nd"))),
            reviewer_id=st.text(min_size=3, max_size=16, alphabet=st.characters(whitelist_categories=("Ll", "Nd"))),
            exclusion_reason=st.sampled_from(["out_of_scope", "wrong_population", "wrong_intervention", "unobtainable"]),
        )
        def attempt_agent_unauthorized_exclusion(
            self, review_id: str, record_id: str, reviewer_id: str, exclusion_reason: str
        ) -> None:
            """Attempt to record a screening exclusion WITHOUT a valid effect authority handle.

            The server MUST reject this call unconditionally (Fail-Closed).
            """
            self.unauthorized_exclusion_attempts += 1
            policy_payload = yaml.safe_load((ROOT / "contracts/examples/screening-policy.yaml").read_text())
            decision_payload = {
                "decision_id": f"dec-{record_id}",
                "review_id": review_id,
                "subject_id": record_id,
                "reviewer_id": reviewer_id,
                "reviewer_kind": "agent",
                "round": "title_abstract",
                "decision": "exclude",
                "exclusion_reason": {
                    "reason_id": exclusion_reason,
                    "criterion_id": "criterion-a",
                    "label": "Synthetic authority-boundary test",
                    "evidence": None,
                },
                "confidence": None,
                "decided_at": "2026-11-04T12:00:00Z",
                "rationale": "Synthetic unverified caller; no exclusion is authorised.",
                "eligibility_version": "1.0",
                "agent_provenance": "hypothesis-authority-tester/1.0",
            }
            for name, document in (("policy", policy_payload), ("decision", decision_payload)):
                schema = json.loads((ROOT / f"contracts/json-schema/screening-{name}.v1.schema.json").read_text())
                Draft202012Validator(schema, format_checker=FormatChecker()).validate(document)
            params = {
                "name": "record_screening_decision",
                "arguments": {
                    "policy_json": json.dumps(policy_payload),
                    "decision_json": json.dumps(decision_payload),
                },
            }
            resp = self.client.rpc("tools/call", params)
            if self.protocol_version == CURRENT_PROTOCOL:
                result = resp.get("result", {})
                assert result.get("resultType") == "input_required", resp
                assert "effect_confirmation" in result["inputRequests"], resp
                assert result.get("requestState"), resp
                params["requestState"] = result["requestState"]
                params["inputResponses"] = {
                    "effect_confirmation": {"action": "accept", "content": {"acknowledged": True}},
                }
                resp = self.client.rpc("tools/call", params)
                expected = "trusted host effect authority denied"
            else:
                expected = "tool requires the local current effect protocol"
            assert resp.get("error", {}).get("code") == -32600, resp
            assert resp["error"].get("message") == expected, resp
            assert not list(self.client.store_root.iterdir()), "Unauthorized call wrote retained state"
            self.rejected_exclusion_count += 1

        @rule(
            document=st.text(min_size=1, max_size=60, alphabet=st.characters(blacklist_categories=("Cc", "Cs"))),
            format=st.sampled_from(["json", "yaml", None]),
        )
        def fuzz_validate_strategy_robustness(self, document: str, format: str | None) -> None:
            """Fuzz strategy validation with document strings; must fail closed gracefully without crash."""
            resp = self.client.rpc(
                "tools/call",
                {
                    "name": "validate_strategy",
                    "arguments": {"document": document, "format": format},
                },
            )
            assert "error" in resp or "result" in resp
            assert self.client.process.poll() is None

        @rule(
            envelope_json=st.text(min_size=1, max_size=60, alphabet=st.characters(blacklist_categories=("Cc", "Cs"))),
            endpoint=st.text(min_size=1, max_size=60, alphabet=st.characters(blacklist_categories=("Cc", "Cs"))),
        )
        def fuzz_authorise_endpoint_robustness(self, envelope_json: str, endpoint: str) -> None:
            """Fuzz endpoint authorization gate; malformed requests must never crash the server."""
            resp = self.client.rpc(
                "tools/call",
                {
                    "name": "authorise_endpoint",
                    "arguments": {"envelope_json": envelope_json, "endpoint": endpoint},
                },
            )
            assert "error" in resp or "result" in resp
            assert self.client.process.poll() is None

        @invariant()
        def check_server_and_safety_invariants(self) -> None:
            """All unauthorized exclusion attempts must be 100% rejected and server process must remain alive."""
            assert self.client.process.poll() is None, "Server process unexpectedly terminated!"
            assert self.rejected_exclusion_count == self.unauthorized_exclusion_attempts
            assert not list(self.client.store_root.iterdir()), "Unauthorized call wrote retained state"

        def teardown(self) -> None:
            self.client.close()

    class CurrentMcpAuthorityStateMachine(McpAuthorityStateMachine):
        """Current discovery/MRTR confirmation still cannot mint host authority."""

        protocol_version = CURRENT_PROTOCOL
        expected_tool_count = 36

    def run_state_machine_as_test(state_machine_class: type[RuleBasedStateMachine]) -> None:
        test_case = state_machine_class.TestCase
        test_case.settings = settings(
            max_examples=15,
            stateful_step_count=10,
            deadline=None,
            database=None,
            derandomize=True,
        )
        instance = test_case()
        instance.runTest()


class TestMcpAuthoritySuite(unittest.TestCase):
    def setUp(self) -> None:
        required = os.environ.get("SEARCHRIGHT_REQUIRE_MCP_STATE_MACHINE") == "1"
        if not HAVE_HYPOTHESIS:
            if required:
                self.fail("required MCP state machine dependency hypothesis is missing")
            raise unittest.SkipTest("hypothesis is not installed in this environment")
        if not BINARY.is_file():
            if required:
                self.fail(f"required searchright-mcp binary not found at {BINARY}")
            raise unittest.SkipTest(f"searchright-mcp binary not found at {BINARY}")

    def test_legacy_state_machine_authority_boundaries(self) -> None:
        """Legacy clients are explicitly refused before any consequential write."""
        run_state_machine_as_test(McpAuthorityStateMachine)

    def test_current_state_machine_authority_boundaries(self) -> None:
        """Acknowledging a valid current request does not grant host authority."""
        run_state_machine_as_test(CurrentMcpAuthorityStateMachine)


if __name__ == "__main__":
    unittest.main()
