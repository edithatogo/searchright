//! Integration coverage tests for `searchright-contracts` validation, serialization and invariants.

use std::collections::BTreeMap;

use searchright_contracts::{
    ACCESS_DECISION_SCHEMA_VERSION, AccessDecision, AccessScope, AffiliationSidecarEntry,
    AgentAuthority, BENCHMARK_REPORT_SCHEMA_VERSION, BackupKind, BackupManifest, BenchmarkMetric,
    BenchmarkReport, CONSUMER_CONTRACT_SUITE_SCHEMA_VERSION,
    CSL_CONSUMER_RETURN_EVENT_SCHEMA_VERSION, CSL_CORPUS_SIDECARS_SCHEMA_VERSION,
    CalibrationCounts, CitationEdgeSidecarEntry, CitationEdgeStatus, ComponentCapability,
    ComponentSignatureAlgorithm, ConsumerContractSuite, ConsumerCrosswalkRow,
    ConsumerProjectionLossEntry, ConsumerProjectionReport, ConsumerReturnEventKind, ContactOutcome,
    ContentSafetyFinding, CslConsumerReturnEvent, CslCorpusSidecars,
    DATA_HANDLING_DECISION_SCHEMA_VERSION, DATA_HANDLING_REQUEST_SCHEMA_VERSION,
    DIAGNOSTIC_SCHEMA_VERSION, DISCOVERY_RUN_SCHEMA_VERSION, DOCUMENT_EVIDENCE_SCHEMA_VERSION,
    DataClassification, DataHandlingDecision, DataHandlingRequest, DataOperationKind,
    DeploymentMode, Diagnostic, DiagnosticLocale, DiagnosticSeverity, DiscoveryAccessMode,
    DiscoveryCoverageAssessment, DiscoveryCoverageRisk, DiscoveryEdge, DiscoveryMethod,
    DiscoveryRun, DiscoverySourceKind, DiscoverySourceMethod, DocumentEvidence,
    DocumentExtractionProvenance, DocumentSpan, DownstreamConsumerKind,
    EXECUTION_ENVELOPE_SCHEMA_VERSION, EligibilityCriterion, EligibilitySet, EvidenceLink,
    EvidenceRelationship, ExecutionEnvelope, ExtractedFieldEvidence, ExtractedReferenceEvidence,
    ExtractionDiagnostic, FieldLossDisposition, FindingSeverity, FrameworkKind,
    GITHUB_ISSUE_HIERARCHY_SCHEMA_VERSION, GITHUB_PROJECT_SCHEMA_VERSION, GitHubIssueHierarchy,
    GitHubProjectManifest, INSTITUTIONAL_POLICY_SCHEMA_VERSION,
    INTEGRATION_PASSPORT_SCHEMA_VERSION, INTERCHANGE_RECEIPT_SCHEMA_VERSION,
    IdentityReconciliationStatus, IdentitySidecarEntry, IncidentRecord, IncidentSeverity,
    InformationSource, InformationSourceKind, InstitutionalPolicy, IntegrationPassport,
    InterchangeFormat, InterchangeReceipt, LIVING_UPDATE_SCHEMA_VERSION, LifecycleStage,
    LifecycleTransition, LineageSidecarEntry, LivingUpdateRun, ManualDiscoveryLog,
    NetworkCapability, PROVIDER_COMPONENT_RELEASE_SIGNATURE_SCHEMA_VERSION,
    PROVIDER_COMPONENT_SCHEMA_VERSION, PROVIDER_COMPONENT_TRUST_POLICY_SCHEMA_VERSION,
    ParityDimensionResult, PressFinding, PressReview, PressReviewDecision, ProtocolRegistration,
    ProviderComponentManifest, ProviderComponentReleaseSignature, ProviderComponentRevocation,
    ProviderComponentTrustKey, ProviderComponentTrustPolicy, QuestionFramework,
    REVIEW_PLAN_SCHEMA_VERSION, Report, ResearchQuestion, RetrievalAttempt, RetrievalStatus,
    ReviewGovernance, ReviewKind, ReviewPlan, RightsRedistributionStatus, RightsSidecarEntry,
    SCREENING_POLICY_SCHEMA_VERSION, SEARCH_VALIDATION_SCHEMA_VERSION, SOURCERIGHT_PARITY_CASE_IDS,
    SOURCERIGHT_PARITY_DIMENSIONS, SOURCERIGHT_PARITY_REPORT_SCHEMA_VERSION,
    STANDARD_ASSESSMENT_SCHEMA_VERSION, STANDARD_PACK_SCHEMA_VERSION, STUDY_GRAPH_SCHEMA_VERSION,
    ScreeningPolicy, ScreeningRound, ScreeningStage, SearchValidationReport, SecretHandling,
    SeedRecord, SourceRecordSidecarEntry, SourcerightParityReport, StandardAssessment,
    StandardFamily, StandardItem, StandardItemAssessment, StandardItemState, StandardPack, Study,
    StudyGraph, TELEMETRY_POLICY_SCHEMA_VERSION, TENANT_POLICY_SCHEMA_VERSION, TelemetryPolicy,
    TenantPolicy, TransitionActorKind, TranslationLossAssessment, UntrustedContentPolicy,
    UpdateRunStatus, Validate, WORKFLOW_TRACE_SCHEMA_VERSION, WorkflowTrace,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn roundtrip_json<T: DeserializeOwned + Serialize + Validate>(value: &Value) -> TestResult {
    let contract: T = serde_json::from_value(value.clone())?;
    contract.validate()?;
    let encoded = serde_json::to_value(&contract)?;
    let restored: T = serde_json::from_value(encoded.clone())?;
    restored.validate()?;
    assert_eq!(encoded, serde_json::to_value(restored)?);
    Ok(())
}

fn rejects_json<T: DeserializeOwned + Validate>(
    base: &Value,
    pointer: &str,
    replacement: Value,
    fragment: &str,
) -> TestResult {
    let mut value = base.clone();
    let slot = value.pointer_mut(pointer).ok_or("test pointer missing")?;
    *slot = replacement;
    let contract: T = serde_json::from_value(value)?;
    let error = contract
        .validate()
        .err()
        .ok_or("invalid contract accepted")?;
    assert!(error.to_string().contains(fragment), "{pointer}: {error}");
    Ok(())
}

fn expect_invalid<T: Validate>(value: &T, fragment: &str) -> TestResult {
    let error = value.validate().err().ok_or("invalid contract accepted")?;
    assert!(error.to_string().contains(fragment), "{error}");
    Ok(())
}

fn hex64(ch: char) -> String {
    std::iter::repeat_n(ch, 64).collect()
}

fn hex40(ch: char) -> String {
    std::iter::repeat_n(ch, 40).collect()
}

fn b64url(len: usize) -> String {
    std::iter::repeat_n('A', len).collect()
}

#[test]
fn integration_passport_validation_and_roundtrip() -> TestResult {
    let rev = hex40('a');
    let upstream_rev = hex40('b');
    let passport = json!({
        "schema_version": INTEGRATION_PASSPORT_SCHEMA_VERSION,
        "integration_id": "mirror-integration",
        "repository": "edithatogo/mirror",
        "revision": rev,
        "default_branch": "main",
        "canonical_upstream": {
            "repository": "upstream/source",
            "revision": upstream_rev,
            "default_branch": "main",
            "verification_status": "tag_verified"
        },
        "local_fork_role": "mirror",
        "code_license": "MIT",
        "content_license": "CC-BY-4.0",
        "model_license": "Apache-2.0",
        "redistribution": "Permitted with attribution.",
        "licence_review_status": "cleared",
        "drift_policy": "Report drift weekly.",
        "mode": "cli_json",
        "dependency_direction": "bidirectional_via_neutral_contract",
        "feature_flag": null,
        "inputs": [
            {
                "name": "input-a",
                "version": "v1",
                "path": "contracts/in.json",
                "required": true
            }
        ],
        "outputs": [
            {
                "name": "output-b",
                "version": "v1",
                "path": "contracts/out.json",
                "required": false
            }
        ],
        "default_network": false,
        "default_external_writes": false,
        "default_telemetry": false,
        "automatic_revision_updates": false,
        "allowed_capabilities": ["input_file_read"],
        "verification": [
            {
                "id": "gate-1",
                "command": "cargo test --locked",
                "evidence_level": "fixture_verified",
                "required": true
            }
        ],
        "rollback": ["Disable adapter feature."],
        "claim_boundary": "Fixtures only."
    });
    roundtrip_json::<IntegrationPassport>(&passport)?;

    for (pointer, val, msg) in [
        (
            "/schema_version",
            json!("bad"),
            "integration_passport.schema_version",
        ),
        (
            "/content_license",
            json!(" "),
            "integration_passport.content_license",
        ),
        (
            "/model_license",
            json!(" "),
            "integration_passport.model_license",
        ),
        ("/repository", json!("noslash"), "owner/name"),
        ("/repository", json!("a/b/c"), "owner/name"),
        ("/canonical_upstream/repository", json!("bad"), "owner/name"),
        (
            "/canonical_upstream/revision",
            json!("short"),
            "40-character hexadecimal",
        ),
        (
            "/canonical_upstream/default_branch",
            json!(" "),
            "default_branch",
        ),
        (
            "/canonical_upstream/verification_status",
            json!(" "),
            "verification_status",
        ),
        (
            "/canonical_upstream",
            Value::Null,
            "must declare a canonical upstream",
        ),
        (
            "/local_fork_role",
            json!("original"),
            "must not declare a canonical upstream",
        ),
        (
            "/verification",
            json!([]),
            "integration_passport.verification",
        ),
        ("/rollback", json!([]), "rollback steps must be non-empty"),
        (
            "/rollback",
            json!([" "]),
            "rollback steps must be non-empty",
        ),
    ] {
        rejects_json::<IntegrationPassport>(&passport, pointer, val, msg)?;
    }

    let mut no_io = passport.clone();
    *no_io.pointer_mut("/inputs").ok_or("missing")? = json!([]);
    *no_io.pointer_mut("/outputs").ok_or("missing")? = json!([]);
    expect_invalid(
        &serde_json::from_value::<IntegrationPassport>(no_io)?,
        "inputs_or_outputs",
    )?;

    let mut dup_contract = passport.clone();
    *dup_contract.pointer_mut("/outputs/0").ok_or("missing")? = json!({
        "name": "input-a",
        "version": "v1",
        "path": "contracts/in.json",
        "required": true
    });
    expect_invalid(
        &serde_json::from_value::<IntegrationPassport>(dup_contract)?,
        "must be unique",
    )?;

    let mut dup_gate = passport;
    let gate = dup_gate
        .pointer("/verification/0")
        .ok_or("missing")?
        .clone();
    dup_gate
        .pointer_mut("/verification")
        .ok_or("missing")?
        .as_array_mut()
        .ok_or("not array")?
        .push(gate);
    expect_invalid(
        &serde_json::from_value::<IntegrationPassport>(dup_gate)?,
        "duplicate integration verification gate",
    )
}

#[test]
fn integration_suite_hierarchy_and_project_validation() -> TestResult {
    let suite = json!({
        "schema_version": CONSUMER_CONTRACT_SUITE_SCHEMA_VERSION,
        "generated_at": "2026-12-01",
        "interactions": [
            {
                "id": "i-1",
                "integration_id": "int-1",
                "producer": "edithatogo/producer",
                "consumer": "edithatogo/consumer",
                "contract_version": "v1",
                "producer_contracts": ["external://p/c.json"],
                "consumer_contracts": ["contracts/c.json"],
                "fixture_paths": ["fixtures/f.json"],
                "producer_gates": ["p-gate"],
                "consumer_gates": ["c-gate"],
                "failure_semantics": "Fail closed.",
                "automatic_promotion": false,
                "status": "fixture_verified"
            }
        ],
        "claim_boundary": "Local fixtures only."
    });
    roundtrip_json::<ConsumerContractSuite>(&suite)?;
    for (pointer, val, msg) in [
        (
            "/schema_version",
            json!("bad"),
            "consumer_contract_suite.schema_version",
        ),
        (
            "/claim_boundary",
            json!(" "),
            "consumer_contract_suite.claim_boundary",
        ),
        (
            "/interactions",
            json!([]),
            "consumer_contract_suite.interactions",
        ),
        ("/interactions/0/producer", json!(" "), "producer"),
        ("/interactions/0/consumer", json!(" "), "consumer"),
        (
            "/interactions/0/contract_version",
            json!(" "),
            "contract_version",
        ),
        (
            "/interactions/0/failure_semantics",
            json!(" "),
            "failure_semantics",
        ),
        (
            "/interactions/0/consumer",
            json!("edithatogo/producer"),
            "repository boundary",
        ),
        (
            "/interactions/0/producer_contracts",
            json!([]),
            "requires non-empty",
        ),
        (
            "/interactions/0/consumer_contracts",
            json!([" "]),
            "requires non-empty",
        ),
        (
            "/interactions/0/fixture_paths",
            json!([]),
            "requires non-empty",
        ),
        (
            "/interactions/0/producer_gates",
            json!([" "]),
            "requires non-empty",
        ),
        (
            "/interactions/0/consumer_gates",
            json!([]),
            "requires non-empty",
        ),
    ] {
        rejects_json::<ConsumerContractSuite>(&suite, pointer, val, msg)?;
    }
    let mut dup_suite = suite;
    let first = dup_suite
        .pointer("/interactions/0")
        .ok_or("missing")?
        .clone();
    dup_suite
        .pointer_mut("/interactions")
        .ok_or("missing")?
        .as_array_mut()
        .ok_or("not array")?
        .push(first);
    expect_invalid(
        &serde_json::from_value::<ConsumerContractSuite>(dup_suite)?,
        "duplicate consumer interaction",
    )?;

    let hierarchy = json!({
        "schema_version": GITHUB_ISSUE_HIERARCHY_SCHEMA_VERSION,
        "repository": "edithatogo/searchright",
        "epic_key": "epic-1",
        "nodes": [
            {
                "key": "epic-1", "title": "Epic", "kind": "epic", "parent_key": null,
                "body_path": "b/epic.md", "labels": [], "status": "prepared_not_synced",
                "desired_state": "open", "track_id": null, "phase_number": null,
                "task_number": null, "project_fields": {"n": 1, "t": "x"}
            },
            {
                "key": "track-1", "title": "Track", "kind": "track", "parent_key": "epic-1",
                "body_path": "b/track.md", "labels": [], "status": "prepared_not_synced",
                "desired_state": "open", "track_id": "1", "phase_number": null,
                "task_number": null, "project_fields": {}
            },
            {
                "key": "phase-1", "title": "Phase", "kind": "phase", "parent_key": "track-1",
                "body_path": "b/phase.md", "labels": [], "status": "prepared_not_synced",
                "desired_state": "open", "track_id": "1", "phase_number": 1,
                "task_number": null, "project_fields": {}
            },
            {
                "key": "task-1", "title": "Task", "kind": "task", "parent_key": "phase-1",
                "body_path": "b/task.md", "labels": [], "status": "prepared_not_synced",
                "desired_state": "closed", "track_id": "1", "phase_number": 1,
                "task_number": 1, "project_fields": {}
            }
        ],
        "generated_at": "2026-12-01",
        "apply_permitted": false,
        "state_sync_policy": "task_issues_only",
        "project_manifest": "conductor/github/project.json"
    });
    roundtrip_json::<GitHubIssueHierarchy>(&hierarchy)?;
    for (pointer, val, msg) in [
        (
            "/schema_version",
            json!("bad"),
            "github_issue_hierarchy.schema_version",
        ),
        ("/state_sync_policy", json!("all"), "only task issue state"),
        ("/project_manifest", json!(" "), "project_manifest"),
        ("/nodes", json!([]), "github_issue_hierarchy.nodes"),
        ("/nodes/0/desired_state", json!(" "), "desired_state"),
        ("/nodes/0/status", json!("synced"), "prepared_not_synced"),
        (
            "/nodes/0/desired_state",
            json!("pending"),
            "invalid desired state",
        ),
        ("/nodes/1/key", json!("epic-1"), "duplicate issue key"),
        ("/nodes/0/kind", json!("track"), "exactly one root epic"),
        (
            "/nodes/0/parent_key",
            json!("other"),
            "exactly one root epic",
        ),
        (
            "/nodes/1/parent_key",
            json!("other"),
            "must be a child of the roadmap epic",
        ),
        (
            "/nodes/2/parent_key",
            json!(null),
            "requires a parent track",
        ),
        ("/nodes/2/parent_key", json!("missing"), "unknown parent"),
        (
            "/nodes/2/parent_key",
            json!("epic-1"),
            "parent must be a track",
        ),
        (
            "/nodes/3/parent_key",
            json!(null),
            "requires a parent phase",
        ),
        (
            "/nodes/3/parent_key",
            json!("track-1"),
            "parent must be a phase",
        ),
    ] {
        rejects_json::<GitHubIssueHierarchy>(&hierarchy, pointer, val, msg)?;
    }

    let project = json!({
        "schema_version": GITHUB_PROJECT_SCHEMA_VERSION,
        "owner": "edithatogo",
        "owner_type": "organization",
        "repository": "edithatogo/searchright",
        "title": "Roadmap",
        "short_description": "Tracking",
        "readme_path": "README.md",
        "visibility": "public",
        "project_number": null,
        "link_repository": false,
        "apply_permitted": false,
        "fields": [
            {"name": "Status", "data_type": "SINGLE_SELECT", "options": ["Todo", "Done"]},
            {"name": "Notes", "data_type": "TEXT", "options": []},
            {"name": "Count", "data_type": "NUMBER", "options": []},
            {"name": "Due", "data_type": "DATE", "options": []}
        ],
        "views": [
            {"name": "Board", "layout": "BOARD_LAYOUT", "filter": "is:open"},
            {"name": "Road", "layout": "ROADMAP_LAYOUT", "filter": "is:open"},
            {"name": "Table", "layout": "TABLE_LAYOUT", "filter": "is:open"}
        ],
        "sync": {
            "hierarchy_path": "h.json",
            "labels_path": "l.json",
            "identity_field": "Key",
            "state_policy": "task_issues_only",
            "delete_policy": "never",
            "archive_policy": "never_automatic",
            "field_policy": "manifest_owned",
            "promotion_policy": "remote_state_cannot_promote_evidence"
        }
    });
    roundtrip_json::<GitHubProjectManifest>(&project)?;
    for (pointer, val, msg) in [
        (
            "/schema_version",
            json!("bad"),
            "github_project.schema_version",
        ),
        ("/fields", json!([]), "fields_or_views"),
        ("/views", json!([]), "fields_or_views"),
        ("/fields/1/name", json!("Status"), "duplicate Project field"),
        (
            "/fields/0/options",
            json!([]),
            "github_project.field.options",
        ),
        ("/fields/1/options", json!(["extra"]), "declares options"),
        ("/sync/delete_policy", json!("auto"), "non-destructive"),
        ("/sync/archive_policy", json!("auto"), "non-destructive"),
        ("/sync/promotion_policy", json!("auto"), "non-destructive"),
    ] {
        rejects_json::<GitHubProjectManifest>(&project, pointer, val, msg)?;
    }
    Ok(())
}

#[test]
fn plugin_manifest_trust_policy_and_release_signature() -> TestResult {
    let manifest = ProviderComponentManifest {
        schema_version: PROVIDER_COMPONENT_SCHEMA_VERSION.to_owned(),
        component_id: "fixture-provider".to_owned(),
        component_version: "0.1.0".to_owned(),
        abi_version: "searchright-wasi-v1".to_owned(),
        capabilities: vec![
            ComponentCapability::Search,
            ComponentCapability::NetworkRead,
        ],
        allowed_hosts: vec!["fixture.example.test".to_owned()],
        max_memory_mib: 64,
        max_fuel: 100_000,
        component_digest: hex64('a'),
        fixture_mode: true,
        authority_rationale: vec!["Reads fixture endpoints only.".to_owned()],
    };
    manifest.validate()?;
    let round: ProviderComponentManifest =
        serde_json::from_str(&serde_json::to_string(&manifest)?)?;
    round.validate()?;

    let mut bad = manifest.clone();
    bad.component_version = " ".to_owned();
    expect_invalid(&bad, "component_version")?;
    bad = manifest.clone();
    bad.abi_version = String::new();
    expect_invalid(&bad, "abi_version")?;
    bad = manifest.clone();
    bad.capabilities.clear();
    expect_invalid(&bad, "provider_component.capabilities")?;
    bad = manifest.clone();
    bad.capabilities = vec![ComponentCapability::Search, ComponentCapability::Search];
    expect_invalid(&bad, "capabilities must be unique")?;
    bad = manifest.clone();
    bad.max_memory_mib = 0;
    expect_invalid(&bad, "budgets must be positive")?;
    bad = manifest.clone();
    bad.max_fuel = 0;
    expect_invalid(&bad, "budgets must be positive")?;
    bad = manifest.clone();
    bad.component_digest = "bad".to_owned();
    expect_invalid(&bad, "BLAKE3 hexadecimal digest")?;
    bad = manifest.clone();
    bad.allowed_hosts.clear();
    expect_invalid(&bad, "must declare allowed hosts")?;
    bad = manifest.clone();
    bad.capabilities = vec![ComponentCapability::MetadataRead];
    expect_invalid(&bad, "require the network-read capability")?;
    for bad_host in [
        " ",
        "fixture.example.test/v1",
        "user@fixture.example.test",
        "127.0.0.1",
    ] {
        bad = manifest.clone();
        bad.allowed_hosts = vec![bad_host.to_owned()];
        expect_invalid(&bad, "bare DNS names")?;
    }
    bad = manifest;
    bad.authority_rationale = vec![" ".to_owned()];
    expect_invalid(&bad, "authority_rationale")?;

    let policy = ProviderComponentTrustPolicy {
        schema_version: PROVIDER_COMPONENT_TRUST_POLICY_SCHEMA_VERSION.to_owned(),
        policy_id: "trust-policy-1".to_owned(),
        trusted_keys: vec![ProviderComponentTrustKey {
            key_id: "k1".to_owned(),
            algorithm: ComponentSignatureAlgorithm::Ed25519,
            public_key: b64url(43),
            component_ids: vec!["fixture-provider".to_owned()],
            valid_from: "2026-01-01T00:00:00Z".to_owned(),
            valid_until: "2027-01-01T00:00:00Z".to_owned(),
        }],
        revocations: vec![ProviderComponentRevocation {
            key_id: "k1".to_owned(),
            revoked_at: "2026-06-01T00:00:00Z".to_owned(),
            evidence_reference: "revocation-record-1".to_owned(),
        }],
    };
    policy.validate()?;

    let mut bad_p = policy.clone();
    bad_p.schema_version = "bad".to_owned();
    expect_invalid(&bad_p, "provider_component_trust_policy.schema_version")?;
    bad_p = policy.clone();
    bad_p.trusted_keys.clear();
    expect_invalid(&bad_p, "trusted_keys")?;
    bad_p = policy.clone();
    bad_p.trusted_keys.first_mut().ok_or("missing")?.public_key = "short".to_owned();
    expect_invalid(&bad_p, "base64url")?;
    bad_p = policy.clone();
    let dup_k = bad_p.trusted_keys.first().ok_or("missing")?.clone();
    bad_p.trusted_keys.push(dup_k);
    expect_invalid(&bad_p, "identifiers must be unique")?;
    bad_p = policy.clone();
    bad_p
        .trusted_keys
        .first_mut()
        .ok_or("missing")?
        .component_ids = vec!["a".to_owned(), "a".to_owned()];
    expect_invalid(&bad_p, "unique non-empty component identifiers")?;
    bad_p = policy.clone();
    bad_p
        .revocations
        .first_mut()
        .ok_or("missing")?
        .evidence_reference = " ".to_owned();
    expect_invalid(&bad_p, "evidence_reference")?;
    bad_p = policy.clone();
    bad_p.revocations.first_mut().ok_or("missing")?.key_id = "unknown".to_owned();
    expect_invalid(&bad_p, "must reference trusted keys")?;
    bad_p = policy;
    let dup_r = bad_p.revocations.first().ok_or("missing")?.clone();
    bad_p.revocations.push(dup_r);
    expect_invalid(&bad_p, "only one effective revocation")?;

    let sig = ProviderComponentReleaseSignature {
        schema_version: PROVIDER_COMPONENT_RELEASE_SIGNATURE_SCHEMA_VERSION.to_owned(),
        component_id: "fixture-provider".to_owned(),
        component_version: "0.1.0".to_owned(),
        manifest_digest: hex64('b'),
        component_digest: hex64('c'),
        key_id: "k1".to_owned(),
        trust_policy_id: "trust-policy-1".to_owned(),
        algorithm: ComponentSignatureAlgorithm::Ed25519,
        signed_at: "2026-02-01T00:00:00Z".to_owned(),
        expires_at: "2026-12-31T00:00:00Z".to_owned(),
        signature: b64url(86),
    };
    sig.validate()?;
    let mut bad_s = sig.clone();
    bad_s.schema_version = "bad".to_owned();
    expect_invalid(
        &bad_s,
        "provider_component_release_signature.schema_version",
    )?;
    bad_s = sig.clone();
    bad_s.component_version = " ".to_owned();
    expect_invalid(&bad_s, "component_version")?;
    bad_s = sig.clone();
    bad_s.manifest_digest = "BAD".to_owned();
    expect_invalid(
        &bad_s,
        "manifest_digest must be a canonical BLAKE3 hexadecimal digest",
    )?;
    bad_s = sig.clone();
    bad_s.component_digest = "short".to_owned();
    expect_invalid(
        &bad_s,
        "component_digest must be a canonical BLAKE3 hexadecimal digest",
    )?;
    bad_s = sig.clone();
    bad_s.trust_policy_id = " ".to_owned();
    expect_invalid(&bad_s, "trust_policy_id")?;
    bad_s = sig.clone();
    bad_s.signed_at = " ".to_owned();
    expect_invalid(&bad_s, "signed_at")?;
    bad_s = sig.clone();
    bad_s.expires_at = " ".to_owned();
    expect_invalid(&bad_s, "expires_at")?;
    bad_s = sig;
    bad_s.signature = b64url(10);
    expect_invalid(&bad_s, "canonical base64url")
}

#[test]
fn governance_policy_handling_request_and_decision() -> TestResult {
    let policy = InstitutionalPolicy {
        schema_version: INSTITUTIONAL_POLICY_SCHEMA_VERSION.to_owned(),
        policy_id: "inst-1".to_owned(),
        institution: "University Library".to_owned(),
        deployment_modes: vec![DeploymentMode::LocalOnly],
        allowed_classifications: vec![
            DataClassification::PublicMetadata,
            DataClassification::RestrictedFullText,
        ],
        permitted_regions: vec!["AU".to_owned()],
        maximum_retention_days: 90,
        telemetry_allowed: false,
        full_text_persistence_allowed: true,
        external_model_processing_allowed: false,
        cross_border_transfer_allowed: false,
        approved_by: "governance-chair".to_owned(),
        effective_from: "2026-01-01".to_owned(),
        review_by: Some("2027-01-01".to_owned()),
    };
    policy.validate()?;

    let mut bad_p = policy.clone();
    bad_p.schema_version = "bad".to_owned();
    expect_invalid(&bad_p, "institutional_policy.schema_version")?;
    bad_p = policy.clone();
    bad_p.deployment_modes.clear();
    expect_invalid(&bad_p, "deployment_modes")?;
    bad_p = policy.clone();
    bad_p.allowed_classifications.clear();
    expect_invalid(&bad_p, "allowed_classifications")?;
    bad_p = policy.clone();
    bad_p.maximum_retention_days = 0;
    expect_invalid(&bad_p, "at least one day")?;
    bad_p = policy.clone();
    bad_p.permitted_regions = vec!["au".to_owned()];
    expect_invalid(&bad_p, "ISO 3166-1 alpha-2")?;
    bad_p = policy.clone();
    bad_p.allowed_classifications = vec![DataClassification::PublicMetadata];
    expect_invalid(&bad_p, "restricted-full-text classification approval")?;
    bad_p = policy;
    bad_p.review_by = Some(" ".to_owned());
    expect_invalid(&bad_p, "institutional_policy.review_by")?;

    let req = DataHandlingRequest {
        schema_version: DATA_HANDLING_REQUEST_SCHEMA_VERSION.to_owned(),
        request_id: "req-1".to_owned(),
        review_id: "rev-1".to_owned(),
        classification: DataClassification::PublicMetadata,
        operation: DataOperationKind::Metadata,
        deployment_mode: DeploymentMode::LocalOnly,
        region: Some("AU".to_owned()),
        retention_days: 30,
        cross_border_transfer: false,
        dry_run: true,
    };
    req.validate()?;
    let mut bad_r = req.clone();
    bad_r.schema_version = "bad".to_owned();
    expect_invalid(&bad_r, "data_handling.schema_version")?;
    bad_r = req.clone();
    bad_r.retention_days = 0;
    expect_invalid(&bad_r, "at least one day")?;
    bad_r = req;
    bad_r.region = Some("AUS".to_owned());
    expect_invalid(&bad_r, "ISO alpha-2")?;

    let dec = DataHandlingDecision {
        schema_version: DATA_HANDLING_DECISION_SCHEMA_VERSION.to_owned(),
        request_id: "req-1".to_owned(),
        policy_id: "inst-1".to_owned(),
        permitted: true,
        blockers: Vec::new(),
        warnings: vec!["dry-run".to_owned()],
        human_approval_required: false,
    };
    dec.validate()?;
    let mut bad_d = dec.clone();
    bad_d.schema_version = "bad".to_owned();
    expect_invalid(&bad_d, "data_handling_decision.schema_version")?;
    bad_d = dec.clone();
    bad_d.blockers = vec!["blocked".to_owned()];
    expect_invalid(&bad_d, "cannot contain blockers")?;
    bad_d = dec.clone();
    bad_d.permitted = false;
    expect_invalid(&bad_d, "requires at least one blocker")?;
    bad_d = dec;
    bad_d.warnings = vec![" ".to_owned()];
    expect_invalid(&bad_d, "must be non-empty")
}

#[test]
fn ops_telemetry_backup_and_incident_contracts() -> TestResult {
    let disabled_tel = TelemetryPolicy {
        schema_version: TELEMETRY_POLICY_SCHEMA_VERSION.to_owned(),
        policy_id: "tel-off".to_owned(),
        enabled: false,
        endpoint: None,
        attribute_allowlist: vec!["run_id".to_owned()],
        prohibited_attributes: vec!["payload".to_owned()],
        sampling_per_million: 0,
        retention_days: 30,
        approved_by: None,
    };
    disabled_tel.validate()?;

    let mut bad_tel = disabled_tel.clone();
    bad_tel.sampling_per_million = 10;
    expect_invalid(&bad_tel, "disabled telemetry")?;
    bad_tel = disabled_tel.clone();
    bad_tel.enabled = true;
    expect_invalid(&bad_tel, "enabled telemetry requires")?;
    bad_tel.endpoint = Some("https://telemetry.example.invalid".to_owned());
    bad_tel.approved_by = Some("ops-lead".to_owned());
    bad_tel.validate()?;
    bad_tel.retention_days = 400;
    expect_invalid(&bad_tel, "exceeds bounded policy")?;
    bad_tel = disabled_tel;
    bad_tel.prohibited_attributes = vec!["run_id".to_owned()];
    expect_invalid(&bad_tel, "both allowed and prohibited")?;

    let backup = BackupManifest {
        schema_version: searchright_contracts::BACKUP_MANIFEST_SCHEMA_VERSION.to_owned(),
        backup_id: "bak-2".to_owned(),
        scope_id: "rev-1".to_owned(),
        kind: BackupKind::Incremental,
        parent_backup_id: Some("bak-1".to_owned()),
        digest_algorithm: "sha256".to_owned(),
        digest: hex64('d'),
        encrypted: true,
        key_reference: Some("kms-ref-1".to_owned()),
        content_classes: vec!["audit".to_owned()],
        created_at: "2026-12-01T00:00:00Z".to_owned(),
        retention_days: 30,
        restore_test_required: true,
    };
    backup.validate()?;
    let mut bad_bak = backup.clone();
    bad_bak.retention_days = 0;
    expect_invalid(&bad_bak, "positive retention")?;
    bad_bak = backup.clone();
    bad_bak.key_reference = None;
    expect_invalid(&bad_bak, "key reference")?;
    bad_bak = backup;
    bad_bak.parent_backup_id = None;
    expect_invalid(&bad_bak, "incremental backups require a parent")?;

    let incident = IncidentRecord {
        schema_version: searchright_contracts::INCIDENT_RECORD_SCHEMA_VERSION.to_owned(),
        incident_id: "inc-1".to_owned(),
        severity: IncidentSeverity::Critical,
        detected_at: "2026-12-01T00:00:00Z".to_owned(),
        components: vec!["store".to_owned()],
        impact: "Read-only fallback engaged.".to_owned(),
        containment: vec!["Disabled writes.".to_owned()],
        data_exposure_suspected: false,
        status: "contained".to_owned(),
        postmortem_required: true,
    };
    incident.validate()?;
    let mut bad_inc = incident.clone();
    bad_inc.containment.clear();
    expect_invalid(&bad_inc, "components_or_containment")?;
    bad_inc = incident;
    bad_inc.postmortem_required = false;
    expect_invalid(&bad_inc, "require a postmortem")
}

#[test]
fn discovery_manual_log_source_and_run_validation() -> TestResult {
    let source = DiscoverySourceMethod {
        source_id: "src-cite".to_owned(),
        source_name: "Citation Index".to_owned(),
        source_kind: DiscoverySourceKind::CitationIndex,
        method: DiscoveryMethod::ForwardCitation,
        access_mode: DiscoveryAccessMode::FixtureAdapter,
        procedure: "Forward citation lookup.".to_owned(),
        limitations: vec!["Fixture coverage only.".to_owned()],
        live_opt_in_required: true,
    };
    source.validate()?;
    let mut bad_src = source;
    bad_src.method = DiscoveryMethod::TrialRegistry;
    expect_invalid(&bad_src, "inconsistent")?;

    let contact_log = ManualDiscoveryLog {
        log_id: "log-1".to_owned(),
        source_id: "src-contact".to_owned(),
        method: DiscoveryMethod::Contact,
        conducted_on: "2026-08-01".to_owned(),
        exact_method_text: "Standardised author inquiry template.".to_owned(),
        operator_role: "reviewer".to_owned(),
        scope_details: vec!["2020-2026".to_owned()],
        total_results: None,
        results_inspected: 0,
        discovered_ids: vec!["cand-1".to_owned()],
        contact_outcome: Some(ContactOutcome::RespondedWithCandidates),
        last_follow_up_on: Some("2026-08-10".to_owned()),
        limitations: vec!["Single follow-up.".to_owned()],
    };
    contact_log.validate()?;

    let mut bad_log = contact_log.clone();
    bad_log.exact_method_text = " ".to_owned();
    expect_invalid(&bad_log, "exact_method_text")?;
    bad_log = contact_log.clone();
    bad_log.scope_details.clear();
    expect_invalid(&bad_log, "scope_details")?;
    bad_log = contact_log.clone();
    bad_log.scope_details = vec!["a".to_owned(), "a".to_owned()];
    expect_invalid(&bad_log, "entries must be unique")?;
    bad_log = contact_log.clone();
    bad_log.discovered_ids = vec!["cand-1".to_owned(), "cand-1".to_owned()];
    expect_invalid(&bad_log, "entries must be unique")?;
    bad_log = contact_log.clone();
    bad_log.contact_outcome = None;
    expect_invalid(&bad_log, "contact logs require an outcome")?;
    bad_log = contact_log.clone();
    bad_log.total_results = Some(1);
    expect_invalid(&bad_log, "must not use source result counts")?;
    bad_log = contact_log.clone();
    bad_log.contact_outcome = Some(ContactOutcome::NoResponse);
    expect_invalid(&bad_log, "must agree with discovered candidates")?;
    bad_log = contact_log.clone();
    bad_log.last_follow_up_on = Some("2026-07-01".to_owned());
    expect_invalid(&bad_log, "cannot precede contact")?;
    bad_log = contact_log.clone();
    bad_log.operator_role = "user@example.invalid".to_owned();
    expect_invalid(&bad_log, "exclude identities")?;

    let mut hand_log = ManualDiscoveryLog {
        method: DiscoveryMethod::Handsearch,
        contact_outcome: None,
        last_follow_up_on: None,
        total_results: Some(5),
        results_inspected: 5,
        ..contact_log
    };
    hand_log.validate()?;
    hand_log.contact_outcome = Some(ContactOutcome::Declined);
    expect_invalid(&hand_log, "only contact logs")?;
    hand_log.contact_outcome = None;
    hand_log.total_results = None;
    expect_invalid(&hand_log, "require a total result count")?;
    hand_log.total_results = Some(2);
    expect_invalid(&hand_log, "cannot exceed total results")?;

    let cov = DiscoveryCoverageAssessment {
        source_id: "src-1".to_owned(),
        executed: false,
        risk: DiscoveryCoverageRisk::High,
        rationale: vec!["Not executed.".to_owned()],
    };
    cov.validate()?;

    let mut run = DiscoveryRun {
        schema_version: DISCOVERY_RUN_SCHEMA_VERSION.to_owned(),
        review_id: "rev-1".to_owned(),
        run_id: "run-1".to_owned(),
        method: DiscoveryMethod::Other("snowball".to_owned()),
        seed_ids: vec!["s1".to_owned()],
        edges: vec![DiscoveryEdge {
            edge_id: "e1".to_owned(),
            seed_id: "s1".to_owned(),
            discovered_id: "s2".to_owned(),
            method: DiscoveryMethod::Other("snowball".to_owned()),
            provider_id: "prov-1".to_owned(),
            receipt_id: "rcpt-1".to_owned(),
        }],
        maximum_depth: 2,
        maximum_records: 50,
        requires_human_release: true,
    };
    run.validate()?;
    run.edges.first_mut().ok_or("missing")?.discovered_id = "s1".to_owned();
    expect_invalid(&run, "point a seed to itself")?;
    run.edges.first_mut().ok_or("missing")?.discovered_id = "s2".to_owned();
    run.schema_version = "bad".to_owned();
    expect_invalid(&run, "discovery.schema_version")?;
    run.schema_version = DISCOVERY_RUN_SCHEMA_VERSION.to_owned();
    run.seed_ids.clear();
    expect_invalid(&run, "discovery.seed_ids")?;
    run.seed_ids = vec!["s1".to_owned()];
    run.maximum_depth = 0;
    expect_invalid(&run, "budgets must be greater than zero")
}

#[test]
fn plan_validation_paths() -> TestResult {
    let mut elements = BTreeMap::new();
    elements.insert("population".to_owned(), "Adults".to_owned());
    let criterion = EligibilityCriterion {
        id: "c1".to_owned(),
        domain: "population".to_owned(),
        rule: "Include adults.".to_owned(),
        rationale: "Scope.".to_owned(),
        stage: ScreeningStage::TitleAbstract,
        priority: 1,
    };
    let plan = ReviewPlan {
        schema_version: REVIEW_PLAN_SCHEMA_VERSION.to_owned(),
        review_id: "rev-1".to_owned(),
        title: "Review".to_owned(),
        review_kind: ReviewKind::Systematic,
        question: ResearchQuestion {
            text: "Question?".to_owned(),
            framework: QuestionFramework {
                kind: FrameworkKind::Pico,
                elements,
            },
            notes: Vec::new(),
        },
        objectives: vec!["Objective 1".to_owned()],
        eligibility: EligibilitySet {
            include: vec![criterion.clone()],
            exclude: Vec::new(),
            version: "1".to_owned(),
        },
        information_sources: vec![InformationSource {
            id: "src-1".to_owned(),
            name: "Fixture DB".to_owned(),
            platform: Some("Local".to_owned()),
            kind: InformationSourceKind::Database,
            provider: "fixture".to_owned(),
            required: true,
            access_notes: vec!["Offline".to_owned()],
        }],
        strategy_ids: vec!["strat-1".to_owned()],
        protocol: ProtocolRegistration {
            registry: Some("OSF".to_owned()),
            identifier: Some("osf.io/example".to_owned()),
            version: "1.0".to_owned(),
            amendments: vec!["Initial".to_owned()],
        },
        governance: ReviewGovernance {
            title_abstract_reviewers: 2,
            full_text_reviewers: 2,
            press_review_required: true,
            protocol_amendment_roles: vec!["lead".to_owned()],
            conflict_resolution: "Adjudicator".to_owned(),
        },
    };
    plan.validate()?;

    let mut bad = plan.clone();
    bad.question.framework.elements.clear();
    expect_invalid(&bad, "question.framework.elements")?;
    bad = plan.clone();
    bad.question
        .framework
        .elements
        .insert(" ".to_owned(), "x".to_owned());
    expect_invalid(&bad, "names and values must be non-empty")?;
    bad = plan.clone();
    bad.eligibility.include.clear();
    expect_invalid(&bad, "eligibility.include")?;
    bad = plan.clone();
    bad.eligibility.exclude.push(criterion);
    expect_invalid(&bad, "is duplicated")?;
    bad = plan.clone();
    bad.information_sources
        .first_mut()
        .ok_or("missing")?
        .platform = Some(" ".to_owned());
    expect_invalid(&bad, "information_sources.platform")?;
    bad = plan.clone();
    bad.information_sources
        .first_mut()
        .ok_or("missing")?
        .access_notes = vec![" ".to_owned()];
    expect_invalid(&bad, "access notes must not contain empty values")?;
    bad = plan.clone();
    bad.protocol.identifier = None;
    expect_invalid(&bad, "supplied together")?;
    bad = plan.clone();
    bad.protocol.amendments = vec![" ".to_owned()];
    expect_invalid(&bad, "amendments must not contain empty values")?;
    bad = plan.clone();
    bad.governance.title_abstract_reviewers = 0;
    expect_invalid(&bad, "at least one reviewer")?;
    bad = plan.clone();
    bad.governance.protocol_amendment_roles.clear();
    expect_invalid(&bad, "protocol_amendment_roles")?;
    bad = plan.clone();
    bad.governance.protocol_amendment_roles = vec!["lead".to_owned(), "lead".to_owned()];
    expect_invalid(&bad, "roles must be unique")?;
    bad = plan.clone();
    bad.schema_version = "bad".to_owned();
    expect_invalid(&bad, "schema_version")?;
    bad = plan.clone();
    bad.objectives.clear();
    expect_invalid(&bad, "objectives")?;
    bad = plan.clone();
    bad.information_sources.clear();
    expect_invalid(&bad, "information_sources")?;
    bad = plan.clone();
    let dup_src = bad.information_sources.first().ok_or("missing")?.clone();
    bad.information_sources.push(dup_src);
    expect_invalid(&bad, "is duplicated")?;
    bad = plan;
    bad.strategy_ids.clear();
    expect_invalid(&bad, "strategy_ids")
}

#[test]
fn interchange_and_csl_sidecar_validation() -> TestResult {
    let mut receipt = InterchangeReceipt {
        schema_version: INTERCHANGE_RECEIPT_SCHEMA_VERSION.to_owned(),
        operation_id: "op-1".to_owned(),
        review_id: "rev-1".to_owned(),
        input_format: InterchangeFormat::Ris,
        output_format: InterchangeFormat::CslJson,
        input_digest: hex64('a'),
        output_digest: hex64('b'),
        records_read: 2,
        records_written: 3,
        warnings: vec!["records expanded during normalisation".to_owned()],
        lossless: false,
    };
    receipt.validate()?;
    receipt.warnings.clear();
    expect_invalid(&receipt, "expansion warning")?;
    receipt.schema_version = "bad".to_owned();
    expect_invalid(&receipt, "interchange.schema_version")?;

    let bib_rev = format!("blake3:{}", hex64('a'));
    let corpus_rev = format!("blake3:{}", hex64('b'));
    let sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-1".to_owned(),
        bibliography_revision: bib_rev.clone(),
        canonical_write_permitted: false,
        rights: vec![RightsSidecarEntry {
            csl_id: "csl-1".to_owned(),
            source_observation_id: "obs-1".to_owned(),
            redistribution_status: RightsRedistributionStatus::Permitted,
            licence_expression: Some("CC-BY-4.0".to_owned()),
            access_partition: "public".to_owned(),
            full_text_retained: false,
            policy_note: Some("Cleared".to_owned()),
        }],
        lineage: vec![LineageSidecarEntry {
            csl_id: "csl-1".to_owned(),
            field_path: "/title".to_owned(),
            source_observation_id: "obs-1".to_owned(),
            run_id: "run-1".to_owned(),
            attempt_id: "att-1".to_owned(),
            provider_id: "prov-1".to_owned(),
            captured_at: "2026-12-01T00:00:00Z".to_owned(),
            transform_note: Some("trimmed".to_owned()),
        }],
        source_records: vec![SourceRecordSidecarEntry {
            csl_id: "csl-1".to_owned(),
            source_observation_id: "obs-1".to_owned(),
            source_receipt_id: "rcpt-1".to_owned(),
            provider_id: "prov-1".to_owned(),
            native_id: "nat-1".to_owned(),
            raw_payload_digest: format!("sha256:{}", hex64('c')),
            media_type: "application/json".to_owned(),
            is_live_observation: false,
        }],
        citation_edges: vec![CitationEdgeSidecarEntry {
            citing_csl_id: "csl-1".to_owned(),
            cited_csl_id: Some("csl-2".to_owned()),
            cited_external_id: Some("doi:10.0000/test".to_owned()),
            source_observation_id: "obs-1".to_owned(),
            status: CitationEdgeStatus::Observed,
        }],
        affiliations: vec![AffiliationSidecarEntry {
            csl_id: "csl-1".to_owned(),
            author_index: 0,
            author_surface: "Author A".to_owned(),
            institution_name: "Inst".to_owned(),
            ror_id: Some("ror-1".to_owned()),
            orcid: Some("0000-0000-0000-0001".to_owned()),
            country_code: Some("AU".to_owned()),
            source_observation_id: "obs-1".to_owned(),
        }],
        identities: vec![IdentitySidecarEntry {
            csl_id: "csl-1".to_owned(),
            source_system: "crossref".to_owned(),
            external_id: "ext-1".to_owned(),
            reconciliation_owner: "curator".to_owned(),
            status: IdentityReconciliationStatus::Exact,
        }],
    };
    sidecars.validate()?;

    let mut bad_sc = sidecars.clone();
    bad_sc.schema_version = "bad".to_owned();
    expect_invalid(&bad_sc, "csl_corpus_sidecars.schema_version")?;
    bad_sc = sidecars.clone();
    bad_sc
        .rights
        .first_mut()
        .ok_or("missing")?
        .source_observation_id = " ".to_owned();
    expect_invalid(&bad_sc, "rights.source_observation_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .rights
        .first_mut()
        .ok_or("missing")?
        .licence_expression = Some(" ".to_owned());
    expect_invalid(&bad_sc, "licence_expression")?;
    bad_sc = sidecars.clone();
    bad_sc.rights.first_mut().ok_or("missing")?.access_partition = " ".to_owned();
    expect_invalid(&bad_sc, "access_partition")?;
    bad_sc = sidecars.clone();
    bad_sc
        .lineage
        .first_mut()
        .ok_or("missing")?
        .source_observation_id = " ".to_owned();
    expect_invalid(&bad_sc, "lineage.source_observation_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .source_records
        .first_mut()
        .ok_or("missing")?
        .source_observation_id = " ".to_owned();
    expect_invalid(&bad_sc, "source_records.source_observation_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .source_records
        .first_mut()
        .ok_or("missing")?
        .source_receipt_id = " ".to_owned();
    expect_invalid(&bad_sc, "source_receipt_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .source_records
        .first_mut()
        .ok_or("missing")?
        .provider_id = " ".to_owned();
    expect_invalid(&bad_sc, "source_records.provider_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .source_records
        .first_mut()
        .ok_or("missing")?
        .native_id = " ".to_owned();
    expect_invalid(&bad_sc, "source_records.native_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .citation_edges
        .first_mut()
        .ok_or("missing")?
        .citing_csl_id = " ".to_owned();
    expect_invalid(&bad_sc, "citing_csl_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .citation_edges
        .first_mut()
        .ok_or("missing")?
        .cited_csl_id = Some(" ".to_owned());
    expect_invalid(&bad_sc, "cited_csl_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .citation_edges
        .first_mut()
        .ok_or("missing")?
        .cited_external_id = Some(" ".to_owned());
    expect_invalid(&bad_sc, "cited_external_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .affiliations
        .first_mut()
        .ok_or("missing")?
        .author_surface = " ".to_owned();
    expect_invalid(&bad_sc, "author_surface")?;
    bad_sc = sidecars.clone();
    bad_sc
        .affiliations
        .first_mut()
        .ok_or("missing")?
        .institution_name = " ".to_owned();
    expect_invalid(&bad_sc, "institution_name")?;
    bad_sc = sidecars.clone();
    bad_sc.affiliations.first_mut().ok_or("missing")?.ror_id = Some(" ".to_owned());
    expect_invalid(&bad_sc, "ror_id")?;
    bad_sc = sidecars.clone();
    bad_sc
        .affiliations
        .first_mut()
        .ok_or("missing")?
        .country_code = Some(" ".to_owned());
    expect_invalid(&bad_sc, "country_code")?;
    bad_sc = sidecars.clone();
    bad_sc
        .identities
        .first_mut()
        .ok_or("missing")?
        .source_system = " ".to_owned();
    expect_invalid(&bad_sc, "source_system")?;
    bad_sc = sidecars;
    bad_sc.identities.first_mut().ok_or("missing")?.external_id = " ".to_owned();
    expect_invalid(&bad_sc, "external_id")?;

    let mut proj = ConsumerProjectionReport {
        consumer: DownstreamConsumerKind::GenericCsl,
        profile_version: "1".to_owned(),
        corpus_id: "corpus-1".to_owned(),
        bibliography_revision: bib_rev.clone(),
        corpus_revision: corpus_rev.clone(),
        canonical_write_permitted: false,
        exported_records: 1,
        preserved_citation_edges: 1,
        unresolved_citation_edges: 0,
        preserved_affiliations: 1,
        missing_affiliations_records: 0,
        crosswalk: vec![ConsumerCrosswalkRow {
            csl_id: "csl-1".to_owned(),
            consumer_record_id: "rec-1".to_owned(),
            bibliography_revision: bib_rev.clone(),
        }],
        losses: vec![ConsumerProjectionLossEntry {
            csl_id: "csl-1".to_owned(),
            field_path: "/note".to_owned(),
            disposition: FieldLossDisposition::Omitted,
            detail: "Not mapped.".to_owned(),
        }],
        limitations: vec!["Read-only export.".to_owned()],
    };
    proj.validate()?;
    proj.crosswalk
        .first_mut()
        .ok_or("missing")?
        .consumer_record_id = " ".to_owned();
    expect_invalid(&proj, "consumer_record_id")?;
    proj.crosswalk
        .first_mut()
        .ok_or("missing")?
        .consumer_record_id = "rec-1".to_owned();
    proj.bibliography_revision = "bad".to_owned();
    expect_invalid(&proj, "consumer_projection.bibliography_revision")?;

    let mut ret = CslConsumerReturnEvent {
        schema_version: CSL_CONSUMER_RETURN_EVENT_SCHEMA_VERSION.to_owned(),
        event_id: "ev-1".to_owned(),
        consumer: DownstreamConsumerKind::Asreview,
        consumer_version: "1.0".to_owned(),
        corpus_id: "corpus-1".to_owned(),
        bibliography_revision: bib_rev,
        corpus_revision: corpus_rev,
        csl_id: "csl-1".to_owned(),
        consumer_record_id: "rec-1".to_owned(),
        kind: ConsumerReturnEventKind::ScreeningLabelProposal,
        actor: "reviewer".to_owned(),
        recorded_at: "2026-12-01T00:00:00Z".to_owned(),
        canonical_write_permitted: false,
        human_confirmation_required: true,
        payload_digest: format!("blake3:{}", hex64('e')),
        summary: "Proposed label.".to_owned(),
    };
    ret.validate()?;
    ret.schema_version = "bad".to_owned();
    expect_invalid(&ret, "csl_consumer_return_event.schema_version")?;
    ret.schema_version = CSL_CONSUMER_RETURN_EVENT_SCHEMA_VERSION.to_owned();
    ret.consumer_version = " ".to_owned();
    expect_invalid(&ret, "consumer_version")?;
    ret.consumer_version = "1.0".to_owned();
    ret.corpus_revision = "bad".to_owned();
    expect_invalid(&ret, "corpus_revision")?;
    ret.corpus_revision = format!("blake3:{}", hex64('b'));
    ret.consumer_record_id = " ".to_owned();
    expect_invalid(&ret, "consumer_record_id")
}

#[test]
fn study_validation_document_and_ranking_coverage() -> TestResult {
    let graph = StudyGraph {
        schema_version: STUDY_GRAPH_SCHEMA_VERSION.to_owned(),
        review_id: "rev-1".to_owned(),
        reports: vec![Report {
            report_id: "rep-1".to_owned(),
            record_ids: vec!["rec-1".to_owned()],
            title: "Report 1".to_owned(),
            publication_year: Some(2026),
            doi: None,
            pmid: None,
            registry_ids: Vec::new(),
            retrieval_attempts: vec![RetrievalAttempt {
                attempt_id: "att-1".to_owned(),
                report_id: "rep-1".to_owned(),
                attempted_at: "2026-12-01T00:00:00Z".to_owned(),
                method: "repository".to_owned(),
                status: RetrievalStatus::Retrieved,
                note: "Open access".to_owned(),
                rights_basis: Some("CC-BY-4.0".to_owned()),
                content_digest: Some(hex64('f')),
            }],
        }],
        studies: vec![Study {
            study_id: "st-1".to_owned(),
            report_ids: vec!["rep-1".to_owned()],
            label: "Study 1".to_owned(),
            study_design: None,
            registration_ids: Vec::new(),
            notes: Vec::new(),
        }],
        links: vec![EvidenceLink {
            link_id: "lnk-1".to_owned(),
            from_id: "rep-1".to_owned(),
            to_id: "st-1".to_owned(),
            relationship: EvidenceRelationship::ReportOfStudy,
            confidence: 0.9,
            evidence: vec!["title match".to_owned()],
            asserted_by: "reviewer".to_owned(),
            asserted_at: "2026-12-01T00:00:00Z".to_owned(),
        }],
    };
    graph.validate()?;

    let mut bad_g = graph.clone();
    bad_g
        .reports
        .first_mut()
        .ok_or("missing")?
        .retrieval_attempts
        .first_mut()
        .ok_or("missing")?
        .rights_basis = Some(" ".to_owned());
    expect_invalid(&bad_g, "rights_basis")?;
    bad_g = graph.clone();
    bad_g
        .reports
        .first_mut()
        .ok_or("missing")?
        .retrieval_attempts
        .first_mut()
        .ok_or("missing")?
        .content_digest = Some(" ".to_owned());
    expect_invalid(&bad_g, "content_digest")?;
    bad_g = graph.clone();
    bad_g
        .reports
        .first_mut()
        .ok_or("missing")?
        .record_ids
        .clear();
    expect_invalid(&bad_g, "report.record_ids")?;
    bad_g = graph.clone();
    bad_g
        .reports
        .first_mut()
        .ok_or("missing")?
        .retrieval_attempts
        .first_mut()
        .ok_or("missing")?
        .report_id = "other".to_owned();
    expect_invalid(&bad_g, "instead of")?;
    bad_g = graph.clone();
    bad_g.links.first_mut().ok_or("missing")?.to_id = "rep-1".to_owned();
    expect_invalid(&bad_g, "self-referential")?;
    bad_g = graph.clone();
    bad_g.links.first_mut().ok_or("missing")?.confidence = 1.5;
    expect_invalid(&bad_g, "between zero and one")?;
    bad_g = graph.clone();
    bad_g.links.first_mut().ok_or("missing")?.evidence.clear();
    expect_invalid(&bad_g, "study_graph.links.evidence")?;
    bad_g = graph.clone();
    bad_g.schema_version = "bad".to_owned();
    expect_invalid(&bad_g, "study_graph.schema_version")?;
    bad_g = graph.clone();
    let dup_rep = bad_g.reports.first().ok_or("missing")?.clone();
    bad_g.reports.push(dup_rep);
    expect_invalid(&bad_g, "is duplicated")?;
    bad_g = graph.clone();
    let dup_st = bad_g.studies.first().ok_or("missing")?.clone();
    bad_g.studies.push(dup_st);
    expect_invalid(&bad_g, "is duplicated")?;
    bad_g = graph;
    bad_g.studies.first_mut().ok_or("missing")?.report_ids = vec!["missing".to_owned()];
    expect_invalid(&bad_g, "unknown report")?;

    assert!(PressReviewDecision::Approved.permits_execution());
    assert!(PressReviewDecision::ApprovedWithAdvisory.permits_execution());
    assert!(!PressReviewDecision::RevisionRequired.permits_execution());
    assert!(!PressReviewDecision::Rejected.permits_execution());

    let val_rep = SearchValidationReport {
        schema_version: SEARCH_VALIDATION_SCHEMA_VERSION.to_owned(),
        review_id: "rev-1".to_owned(),
        strategy_id: "strat-1".to_owned(),
        strategy_version: "1".to_owned(),
        press_reviews: vec![PressReview {
            press_review_id: "pr-1".to_owned(),
            strategy_id: "strat-1".to_owned(),
            strategy_version: "1".to_owned(),
            reviewer_id: "peer-1".to_owned(),
            reviewed_at: "2026-12-01T00:00:00Z".to_owned(),
            findings: vec![PressFinding {
                finding_id: "f1".to_owned(),
                element: searchright_contracts::PressElement::BooleanAndProximity,
                severity: FindingSeverity::Note,
                message: "Clear.".to_owned(),
                recommendation: "None.".to_owned(),
                resolved: true,
            }],
            decision: PressReviewDecision::Approved,
        }],
        seed_records: vec![SeedRecord {
            seed_id: "s1".to_owned(),
            identifier: "10.0000/seed".to_owned(),
            relevance_basis: "Protocol seed.".to_owned(),
            retrieved: true,
            source_id: "src-1".to_owned(),
        }],
        translation_assessments: vec![TranslationLossAssessment {
            strategy_id: "strat-1".to_owned(),
            target_dialect: "pubmed".to_owned(),
            maximum_material_warnings: 1,
            observed_material_warnings: 0,
            human_approved: true,
            notes: Vec::new(),
        }],
        minimum_seed_recall: Some(0.9),
        approved_for_execution: true,
        approved_by: Some("lead-1".to_owned()),
    };
    val_rep.validate()?;

    let mut bad_v = val_rep.clone();
    let dup_f = bad_v
        .press_reviews
        .first()
        .ok_or("missing")?
        .findings
        .first()
        .ok_or("missing")?
        .clone();
    bad_v
        .press_reviews
        .first_mut()
        .ok_or("missing")?
        .findings
        .push(dup_f);
    expect_invalid(&bad_v, "identifiers must be unique")?;
    bad_v = val_rep.clone();
    bad_v
        .seed_records
        .first_mut()
        .ok_or("missing")?
        .relevance_basis = " ".to_owned();
    expect_invalid(&bad_v, "relevance_basis")?;
    bad_v = val_rep.clone();
    bad_v
        .translation_assessments
        .first_mut()
        .ok_or("missing")?
        .strategy_id = " ".to_owned();
    expect_invalid(&bad_v, "translation.strategy_id")?;
    bad_v = val_rep.clone();
    bad_v
        .translation_assessments
        .first_mut()
        .ok_or("missing")?
        .target_dialect = " ".to_owned();
    expect_invalid(&bad_v, "target_dialect")?;
    bad_v = val_rep.clone();
    bad_v.schema_version = "bad".to_owned();
    expect_invalid(&bad_v, "search_validation.schema_version")?;
    bad_v = val_rep.clone();
    bad_v.minimum_seed_recall = Some(1.5);
    expect_invalid(&bad_v, "between zero and one")?;
    bad_v = val_rep.clone();
    bad_v
        .press_reviews
        .first_mut()
        .ok_or("missing")?
        .strategy_version = "2".to_owned();
    expect_invalid(&bad_v, "strategy version does not match")?;
    bad_v = val_rep.clone();
    bad_v
        .translation_assessments
        .first_mut()
        .ok_or("missing")?
        .strategy_id = "other".to_owned();
    expect_invalid(&bad_v, "translation assessment strategy identifier")?;
    bad_v = val_rep;
    bad_v.approved_by = None;
    expect_invalid(&bad_v, "human approver")?;

    let doc = DocumentEvidence {
        schema_version: DOCUMENT_EVIDENCE_SCHEMA_VERSION.to_owned(),
        document_id: "doc-1".to_owned(),
        upstream_schema_version: "u.v1".to_owned(),
        references: vec![ExtractedReferenceEvidence {
            reference_id: "ref-1".to_owned(),
            raw_citation: "Raw citation.".to_owned(),
            fields: vec![ExtractedFieldEvidence {
                field: "title".to_owned(),
                value: "Title".to_owned(),
                span: Some(DocumentSpan {
                    start_byte: Some(0),
                    end_byte: Some(5),
                    surface: "Title".to_owned(),
                    source_id: None,
                    page: Some(1),
                    bounding_box: vec![0.0, 0.0, 10.0, 10.0],
                }),
            }],
            span: None,
            confidence: Some(0.9),
            review_required: true,
        }],
        citation_callouts: vec![searchright_contracts::CitationCalloutEvidence {
            callout_id: "c1".to_owned(),
            surface: "[1]".to_owned(),
            span: DocumentSpan {
                start_byte: None,
                end_byte: None,
                surface: "[1]".to_owned(),
                source_id: None,
                page: Some(1),
                bounding_box: Vec::new(),
            },
            reference_id: Some("ref-1".to_owned()),
            confidence: Some(0.8),
            review_required: true,
        }],
        diagnostics: vec![ExtractionDiagnostic {
            code: "ok".to_owned(),
            severity: "info".to_owned(),
            message: "Done.".to_owned(),
            subject_id: None,
        }],
        provenance: DocumentExtractionProvenance {
            backend: "fixture".to_owned(),
            backend_version: None,
            configuration: "det".to_owned(),
            input_sha256: Some(hex64('a')),
            endpoint_class: None,
            route_trace_digest: None,
        },
        canonical_write_permitted: false,
        retained_full_text: false,
    };
    doc.validate()?;
    let mut bad_doc = doc.clone();
    bad_doc
        .citation_callouts
        .first_mut()
        .ok_or("missing")?
        .span
        .bounding_box = vec![1.0, 2.0];
    expect_invalid(&bad_doc, "four finite values")?;
    bad_doc = doc.clone();
    bad_doc.schema_version = "bad".to_owned();
    expect_invalid(&bad_doc, "document_evidence.schema_version")?;
    bad_doc = doc.clone();
    bad_doc.upstream_schema_version = " ".to_owned();
    expect_invalid(&bad_doc, "upstream_schema_version")?;
    bad_doc = doc.clone();
    bad_doc.provenance.backend = " ".to_owned();
    expect_invalid(&bad_doc, "provenance.backend")?;
    bad_doc = doc.clone();
    bad_doc.provenance.configuration = " ".to_owned();
    expect_invalid(&bad_doc, "provenance.configuration")?;
    bad_doc = doc.clone();
    bad_doc
        .references
        .first_mut()
        .ok_or("missing")?
        .reference_id = " ".to_owned();
    expect_invalid(&bad_doc, "reference.reference_id")?;
    bad_doc = doc.clone();
    bad_doc
        .references
        .first_mut()
        .ok_or("missing")?
        .raw_citation = " ".to_owned();
    expect_invalid(&bad_doc, "reference.raw_citation")?;
    bad_doc = doc.clone();
    let dup_c = bad_doc.citation_callouts.first().ok_or("missing")?.clone();
    bad_doc.citation_callouts.push(dup_c);
    expect_invalid(&bad_doc, "duplicate citation-callout")?;
    bad_doc = doc.clone();
    bad_doc
        .citation_callouts
        .first_mut()
        .ok_or("missing")?
        .reference_id = Some("missing".to_owned());
    expect_invalid(&bad_doc, "unknown reference")?;
    bad_doc = doc;
    bad_doc.diagnostics.first_mut().ok_or("missing")?.severity = " ".to_owned();
    expect_invalid(&bad_doc, "diagnostic.severity")?;

    let overflow_counts = CalibrationCounts {
        true_positive: u64::MAX,
        false_positive: 1,
        true_negative: 0,
        false_negative: 0,
    };
    expect_invalid(&overflow_counts, "overflowed u64")
}

#[test]
fn policy_standards_benchmark_migration_screening_and_access() -> TestResult {
    let mut env = ExecutionEnvelope {
        schema_version: EXECUTION_ENVELOPE_SCHEMA_VERSION.to_owned(),
        operation_id: "op-1".to_owned(),
        review_id: "rev-1".to_owned(),
        network: NetworkCapability::Disabled,
        allowed_hosts: Vec::new(),
        secret_handling: SecretHandling::None,
        full_text_handling: searchright_contracts::FullTextHandling::MetadataOnly,
        untrusted_content: UntrustedContentPolicy::DataOnly,
        maximum_records: 10,
        maximum_seconds: 30,
        dry_run: true,
        approved_by: None,
    };
    env.validate()?;
    env.allowed_hosts = vec!["fixture.example.test".to_owned()];
    expect_invalid(&env, "must not contain allowed hosts")?;
    env.network = NetworkCapability::AllowlistedHttps;
    expect_invalid(&env, "human approver")?;
    env.allowed_hosts.clear();
    expect_invalid(&env, "allowed_hosts")?;
    env.allowed_hosts = vec!["fixture.example.test".to_owned()];
    env.approved_by = Some("lead".to_owned());
    env.validate()?;
    env.maximum_records = 0;
    expect_invalid(&env, "greater than zero")?;

    let mut finding = ContentSafetyFinding {
        finding_id: "f1".to_owned(),
        subject_id: "rec-1".to_owned(),
        category: "prompt_injection".to_owned(),
        description: "Ignored directive.".to_owned(),
        disposition: "flagged".to_owned(),
    };
    finding.validate()?;
    finding.disposition = " ".to_owned();
    expect_invalid(&finding, "content_safety.disposition")?;

    let mut pack = StandardPack {
        schema_version: STANDARD_PACK_SCHEMA_VERSION.to_owned(),
        pack_id: "prisma-s".to_owned(),
        family: StandardFamily::PrismaS,
        version: "2021".to_owned(),
        source: "Reporting checklist".to_owned(),
        provenance_note: "Summary only.".to_owned(),
        items: vec![StandardItem {
            item_id: "1".to_owned(),
            label: "Database name".to_owned(),
            requirement_summary: "Name each database.".to_owned(),
            scope: "reporting".to_owned(),
            crosswalks: Vec::new(),
        }],
    };
    pack.validate()?;
    let mut bad_pack = pack.clone();
    bad_pack.schema_version = "bad".to_owned();
    expect_invalid(&bad_pack, "standards.schema_version")?;
    bad_pack = pack.clone();
    bad_pack
        .items
        .first_mut()
        .ok_or("missing")?
        .requirement_summary = " ".to_owned();
    expect_invalid(&bad_pack, "requirement_summary")?;
    let dup_item = pack.items.first().ok_or("missing")?.clone();
    pack.items.push(dup_item);
    expect_invalid(&pack, "is duplicated")?;
    pack.items.clear();
    expect_invalid(&pack, "standards.items")?;

    let mut assess = StandardAssessment {
        schema_version: STANDARD_ASSESSMENT_SCHEMA_VERSION.to_owned(),
        review_id: "rev-1".to_owned(),
        pack_id: "prisma-s".to_owned(),
        pack_version: "2021".to_owned(),
        assessed_at: "2026-12-01T00:00:00Z".to_owned(),
        assessed_by: "reviewer".to_owned(),
        items: vec![
            StandardItemAssessment {
                item_id: "1".to_owned(),
                state: StandardItemState::Met,
                evidence: vec!["ev-1".to_owned()],
                note: "Linked.".to_owned(),
            },
            StandardItemAssessment {
                item_id: "2".to_owned(),
                state: StandardItemState::NotApplicable,
                evidence: Vec::new(),
                note: "Not used.".to_owned(),
            },
        ],
    };
    assess.validate()?;
    let mut bad_a = assess.clone();
    bad_a.schema_version = "bad".to_owned();
    expect_invalid(&bad_a, "standard_assessment.schema_version")?;
    bad_a = assess.clone();
    bad_a.items.first_mut().ok_or("missing")?.evidence.clear();
    expect_invalid(&bad_a, "standard_assessment.evidence")?;
    bad_a = assess.clone();
    bad_a.items.get_mut(1).ok_or("missing")?.item_id = "1".to_owned();
    expect_invalid(&bad_a, "is duplicated")?;
    assess.items.clear();
    expect_invalid(&assess, "standard_assessment.items")?;

    let mut bench = BenchmarkReport {
        schema_version: BENCHMARK_REPORT_SCHEMA_VERSION.to_owned(),
        benchmark_id: "b-1".to_owned(),
        corpus_id: "c-1".to_owned(),
        corpus_version: "v1".to_owned(),
        rights_basis: "CC0".to_owned(),
        implementation_version: "0.1.0".to_owned(),
        configuration_digest: hex64('a'),
        leakage_controls: vec!["sealed_split".to_owned()],
        metrics: vec![BenchmarkMetric {
            name: "recall".to_owned(),
            value: 0.95,
            unit: "proportion".to_owned(),
            lower_bound: Some(0.90),
            upper_bound: Some(0.99),
            sample_size: 100,
        }],
        environment: vec!["linux".to_owned()],
        generated_at: "2026-12-01T00:00:00Z".to_owned(),
        claim_boundary: "Benchmark only.".to_owned(),
    };
    bench.validate()?;
    let mut bad_b = bench.clone();
    bad_b.metrics.first_mut().ok_or("missing")?.value = f64::NAN;
    expect_invalid(&bad_b, "must be finite")?;
    bad_b = bench.clone();
    bad_b.metrics.first_mut().ok_or("missing")?.lower_bound = Some(0.99);
    bad_b.metrics.first_mut().ok_or("missing")?.upper_bound = Some(0.50);
    expect_invalid(&bad_b, "lower bound")?;
    bad_b = bench.clone();
    bad_b.schema_version = "bad".to_owned();
    expect_invalid(&bad_b, "benchmark.schema_version")?;
    bad_b = bench.clone();
    bad_b.configuration_digest = "bad".to_owned();
    expect_invalid(&bad_b, "BLAKE3 hexadecimal")?;
    bad_b = bench.clone();
    let dup_m = bad_b.metrics.first().ok_or("missing")?.clone();
    bad_b.metrics.push(dup_m);
    expect_invalid(&bad_b, "is duplicated")?;
    bench.leakage_controls = vec![" ".to_owned()];
    expect_invalid(&bench, "benchmark.leakage_controls")?;

    let mut parity = SourcerightParityReport {
        schema_version: SOURCERIGHT_PARITY_REPORT_SCHEMA_VERSION.to_owned(),
        legacy_revision: hex40('a'),
        shared_revision: hex40('b'),
        case_ids: SOURCERIGHT_PARITY_CASE_IDS
            .iter()
            .map(|id| (*id).to_owned())
            .collect(),
        dimensions: SOURCERIGHT_PARITY_DIMENSIONS
            .iter()
            .map(|dim| ParityDimensionResult {
                dimension: (*dim).to_owned(),
                legacy_digest: hex64('a'),
                shared_digest: hex64('a'),
                equivalent: true,
                approved_difference_id: None,
                note: "Equivalent.".to_owned(),
            })
            .collect(),
        cutover_ready: true,
        blockers: Vec::new(),
        generated_at: "2026-12-01".to_owned(),
    };
    parity.validate()?;
    let mut bad_par = parity.clone();
    bad_par.schema_version = "bad".to_owned();
    expect_invalid(&bad_par, "sourceright_parity.schema_version")?;
    bad_par = parity.clone();
    bad_par.case_ids.clear();
    expect_invalid(&bad_par, "sourceright_parity.case_ids")?;
    bad_par = parity.clone();
    bad_par.dimensions.clear();
    expect_invalid(&bad_par, "sourceright_parity.dimensions")?;
    bad_par = parity.clone();
    bad_par.cutover_ready = false;
    expect_invalid(&bad_par, "cutover readiness must agree")?;
    parity.cutover_ready = false;
    parity.blockers = vec![" ".to_owned()];
    expect_invalid(&parity, "blockers must not be empty")?;

    assert_eq!(
        ScreeningStage::from(ScreeningRound::TitleAbstract),
        ScreeningStage::TitleAbstract
    );
    assert_eq!(
        ScreeningStage::from(ScreeningRound::FullText),
        ScreeningStage::FullText
    );
    let mut sp = ScreeningPolicy {
        schema_version: SCREENING_POLICY_SCHEMA_VERSION.to_owned(),
        title_abstract_reviewers: 2,
        full_text_reviewers: 2,
        agent_authority: AgentAuthority::AdvisoryOnly,
        minimum_agent_sensitivity: Some(0.95),
        independent_blinding: true,
        adjudication_rule: "Senior reviewer.".to_owned(),
    };
    sp.validate()?;
    sp.schema_version = "bad".to_owned();
    expect_invalid(&sp, "screening_policy.schema_version")?;
    sp.schema_version = SCREENING_POLICY_SCHEMA_VERSION.to_owned();
    sp.title_abstract_reviewers = 0;
    expect_invalid(&sp, "at least one reviewer")?;
    sp.title_abstract_reviewers = 2;
    sp.minimum_agent_sensitivity = Some(1.5);
    expect_invalid(&sp, "between zero and one")?;

    let mut tenant = TenantPolicy {
        schema_version: TENANT_POLICY_SCHEMA_VERSION.to_owned(),
        tenant_id: "t-1".to_owned(),
        allowed_regions: vec!["AU".to_owned()],
        allowed_scopes: vec![AccessScope::ReviewRead],
        maximum_concurrent_tasks: 2,
        external_model_processing_allowed: false,
        restricted_full_text_persistence_allowed: false,
        cross_tenant_aggregation_allowed: false,
        approved_by: "admin".to_owned(),
        policy_version: "1".to_owned(),
    };
    tenant.validate()?;
    tenant.maximum_concurrent_tasks = 0;
    expect_invalid(&tenant, "positive task bound")?;
    tenant.maximum_concurrent_tasks = 2;
    tenant.cross_tenant_aggregation_allowed = true;
    expect_invalid(&tenant, "cross-tenant aggregation")?;

    let mut acc_dec = AccessDecision {
        schema_version: ACCESS_DECISION_SCHEMA_VERSION.to_owned(),
        request_id: "req-1".to_owned(),
        tenant_id: "t-1".to_owned(),
        permitted: true,
        blockers: Vec::new(),
        human_approval_required: false,
    };
    acc_dec.validate()?;
    acc_dec.human_approval_required = true;
    expect_invalid(&acc_dec, "pending approval")?;
    acc_dec.schema_version = "bad".to_owned();
    expect_invalid(&acc_dec, "access_decision.schema_version")?;

    let mut trace = WorkflowTrace {
        schema_version: WORKFLOW_TRACE_SCHEMA_VERSION.to_owned(),
        review_id: "rev-1".to_owned(),
        initial_stage: LifecycleStage::Draft,
        transitions: vec![LifecycleTransition {
            transition_id: "tr-1".to_owned(),
            from: LifecycleStage::Draft,
            to: LifecycleStage::PlanApproved,
            actor_kind: TransitionActorKind::Human,
            actor_id: "lead".to_owned(),
            occurred_at: "2026-12-01T00:00:00Z".to_owned(),
            evidence_ids: vec![" ".to_owned()],
            approved: true,
        }],
    };
    expect_invalid(&trace, "evidence identifiers must not be empty")?;
    trace.schema_version = "bad".to_owned();
    expect_invalid(&trace, "workflow.schema_version")?;

    let diag = Diagnostic {
        schema_version: DIAGNOSTIC_SCHEMA_VERSION.to_owned(),
        code: "review.evidence.missing".to_owned(),
        severity: DiagnosticSeverity::Warning,
        message: "Missing evidence.".to_owned(),
        remediation: None,
        evidence_ids: vec![" ".to_owned()],
        path: None,
        line: None,
        column: None,
        locale: DiagnosticLocale::EnAu,
        blocking: false,
    };
    expect_invalid(&diag, "diagnostic evidence identifiers must not be empty")?;

    let failed_run = LivingUpdateRun {
        schema_version: LIVING_UPDATE_SCHEMA_VERSION.to_owned(),
        review_id: "rev-1".to_owned(),
        run_id: "run-2".to_owned(),
        parent_run_id: Some("run-1".to_owned()),
        status: UpdateRunStatus::Failed,
        started_at: "2026-12-01T00:00:00Z".to_owned(),
        completed_at: Some("2026-12-01T00:05:00Z".to_owned()),
        protocol_version: "1".to_owned(),
        cursors_before: Vec::new(),
        cursors_after: Vec::new(),
        changes: Vec::new(),
        requires_human_release: true,
        supersedes_run_id: None,
    };
    failed_run.validate()?;
    Ok(())
}
