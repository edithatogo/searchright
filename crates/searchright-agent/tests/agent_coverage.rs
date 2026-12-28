//! Integration coverage tests for `searchright-agent`.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::error::Error;
use std::path::PathBuf;

use searchright_agent::{
    AGENT_HANDOFF_SCHEMA_VERSION, AgentHandoff, AgentRole, AgentWorkflow, AuthorityGate,
    HandoffApprovalAuthority, HandoffApprovalCheck, HandoffApprovalPurpose,
    HandoffApprovalReference, HandoffArtifact, HandoffContextPolicy, HandoffExecutionMode,
    WorkflowStage, assess_plan_readiness,
};
use searchright_contracts::{
    EligibilityCriterion, EligibilitySet, FrameworkKind, InformationSource, InformationSourceKind,
    ProtocolRegistration, QuestionFramework, REVIEW_PLAN_SCHEMA_VERSION, ResearchQuestion,
    ReviewGovernance, ReviewKind, ReviewPlan, ScreeningStage, Validate,
};

struct NoopHandoffAuthority;

impl HandoffApprovalAuthority for NoopHandoffAuthority {
    fn verify_and_consume(&mut self, _check: HandoffApprovalCheck<'_>) -> bool {
        true
    }
}

fn base_handoff() -> AgentHandoff {
    AgentHandoff {
        schema_version: AGENT_HANDOFF_SCHEMA_VERSION.to_owned(),
        handoff_id: "handoff-cov".to_owned(),
        review_id: "review-cov".to_owned(),
        from_role: AgentRole::InformationSpecialist,
        to_role: AgentRole::PressReviewer,
        context_policy: HandoffContextPolicy::IndependentReview,
        execution_mode: None,
        artifacts: vec![HandoffArtifact {
            path: "plans/strategy.yaml".to_owned(),
            sha256: "a".repeat(64),
            media_type: "application/yaml".to_owned(),
        }],
        approval_references: Vec::new(),
    }
}

fn sample_source(id: &str) -> InformationSource {
    InformationSource {
        id: id.to_owned(),
        name: format!("Source {id}"),
        platform: None,
        kind: InformationSourceKind::Database,
        provider: "manual_import".to_owned(),
        required: true,
        access_notes: Vec::new(),
    }
}

fn sample_plan(source_count: usize, press_review_required: bool) -> ReviewPlan {
    let mut elements = BTreeMap::new();
    elements.insert("population".to_owned(), "Adults".to_owned());
    let sources = (0..source_count)
        .map(|idx| sample_source(&format!("src-{idx}")))
        .collect();
    ReviewPlan {
        schema_version: REVIEW_PLAN_SCHEMA_VERSION.to_owned(),
        review_id: "review-cov".to_owned(),
        title: "Coverage Review".to_owned(),
        review_kind: ReviewKind::Systematic,
        question: ResearchQuestion {
            text: "Does intervention A improve outcome B?".to_owned(),
            framework: QuestionFramework {
                kind: FrameworkKind::Pico,
                elements,
            },
            notes: Vec::new(),
        },
        objectives: vec!["Evaluate effectiveness".to_owned()],
        eligibility: EligibilitySet {
            include: vec![EligibilityCriterion {
                id: "inc-1".to_owned(),
                domain: "population".to_owned(),
                rule: "Adult participants".to_owned(),
                rationale: "Target clinical group".to_owned(),
                stage: ScreeningStage::TitleAbstract,
                priority: 1,
            }],
            exclude: Vec::new(),
            version: "1".to_owned(),
        },
        information_sources: sources,
        strategy_ids: vec!["strat-1".to_owned()],
        protocol: ProtocolRegistration {
            registry: None,
            identifier: None,
            version: "1".to_owned(),
            amendments: Vec::new(),
        },
        governance: ReviewGovernance {
            title_abstract_reviewers: 2,
            full_text_reviewers: 2,
            press_review_required,
            protocol_amendment_roles: vec!["lead".to_owned()],
            conflict_resolution: "Third reviewer arbitration".to_owned(),
        },
    }
}

#[test]
fn handoff_validation_rejects_schema_ids_artifacts_mode_and_approval_count() {
    let mut bad_schema = base_handoff();
    bad_schema.schema_version = "wrong.v0".to_owned();
    assert!(bad_schema.validate().is_err());

    let mut blank_id = base_handoff();
    blank_id.handoff_id = "  ".to_owned();
    assert!(blank_id.validate().is_err());

    let mut empty_artifacts = base_handoff();
    empty_artifacts.artifacts.clear();
    assert!(empty_artifacts.validate().is_err());

    let mut unwanted_mode = base_handoff();
    unwanted_mode.execution_mode = Some(HandoffExecutionMode::FixtureReplay);
    assert!(unwanted_mode.validate().is_err());

    let mut too_many_approvals = base_handoff();
    let scope = too_many_approvals.approval_scope_sha256();
    too_many_approvals.approval_references = (0..9)
        .map(|idx| HandoffApprovalReference {
            receipt_id: format!("rcpt-{idx}"),
            review_id: "review-cov".to_owned(),
            purpose: HandoffApprovalPurpose::ReviewPlan,
            scope_sha256: scope.clone(),
        })
        .collect();
    assert!(too_many_approvals.validate().is_err());

    let mut dedup_handoff = base_handoff();
    dedup_handoff.from_role = AgentRole::DedupAdjudicator;
    dedup_handoff.to_role = AgentRole::ScreeningAssistant;
    dedup_handoff.context_policy = HandoffContextPolicy::MinimumNecessary;
    assert!(dedup_handoff.validate().is_err());
    let dedup_scope = dedup_handoff.approval_scope_sha256();
    dedup_handoff
        .approval_references
        .push(HandoffApprovalReference {
            receipt_id: "dedup-rcpt".to_owned(),
            review_id: "review-cov".to_owned(),
            purpose: HandoffApprovalPurpose::DeduplicationApply,
            scope_sha256: dedup_scope,
        });
    assert!(dedup_handoff.validate().is_ok());
}

#[test]
fn handoff_verify_and_authorize_rejects_missing_root_symlinks_dirs_and_oversized_totals()
-> Result<(), Box<dyn Error>> {
    let missing_root = PathBuf::from("/nonexistent/searchright-missing-handoff-root");
    assert!(
        base_handoff()
            .verify_and_authorize(&missing_root, &mut NoopHandoffAuthority)
            .is_err()
    );

    let root = std::env::temp_dir().join(format!(
        "searchright-agent-cov-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("plans"))?;

    // Artifact pointing to a directory instead of a regular file.
    let mut dir_handoff = base_handoff();
    if let Some(artifact) = dir_handoff.artifacts.first_mut() {
        artifact.path = "plans".to_owned();
    }
    assert!(
        dir_handoff
            .verify_and_authorize(&root, &mut NoopHandoffAuthority)
            .is_err()
    );

    // Total size exceeding 32 MiB budget across 5 bounded 7 MiB sparse files.
    let zero_7mib_sha256 = "e4e5749032a5163c45125eccf3e8598ba5ed840df442c97e1d5ad4ad84359605";
    let mut artifacts = Vec::new();
    for idx in 0..5 {
        let rel = format!("plans/chunk-{idx}.bin");
        let file = std::fs::File::create(root.join(&rel))?;
        file.set_len(7 * 1024 * 1024)?;
        artifacts.push(HandoffArtifact {
            path: rel,
            sha256: zero_7mib_sha256.to_owned(),
            media_type: "application/octet-stream".to_owned(),
        });
    }
    let mut total_budget_handoff = base_handoff();
    total_budget_handoff.artifacts = artifacts;
    assert!(
        total_budget_handoff
            .verify_and_authorize(&root, &mut NoopHandoffAuthority)
            .is_err()
    );

    #[cfg(unix)]
    {
        let target = root.join("plans/chunk-0.bin");
        let link = root.join("plans/link.yaml");
        std::os::unix::fs::symlink(target, link)?;
        let mut symlink_handoff = base_handoff();
        if let Some(artifact) = symlink_handoff.artifacts.first_mut() {
            artifact.path = "plans/link.yaml".to_owned();
            artifact.sha256 = zero_7mib_sha256.to_owned();
        }
        assert!(
            symlink_handoff
                .verify_and_authorize(&root, &mut NoopHandoffAuthority)
                .is_err()
        );
    }

    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn workflow_validation_covers_valid_and_malformed_steps() -> Result<(), Box<dyn Error>> {
    AgentWorkflow::systematic_search().validate()?;

    let mut bad_schema = AgentWorkflow::systematic_search();
    bad_schema.schema_version = "wrong.v0".to_owned();
    assert!(bad_schema.validate().is_err());

    let mut empty_outputs = AgentWorkflow::systematic_search();
    if let Some(step) = empty_outputs.steps.first_mut() {
        step.outputs.clear();
    }
    assert!(empty_outputs.validate().is_err());

    let mut blank_input = AgentWorkflow::systematic_search();
    if let Some(step) = blank_input.steps.get_mut(1) {
        step.required_inputs.push("   ".to_owned());
    }
    assert!(blank_input.validate().is_err());

    let mut downgraded_full_text = AgentWorkflow::systematic_search();
    if let Some(step) = downgraded_full_text
        .steps
        .iter_mut()
        .find(|step| step.stage == WorkflowStage::FullTextScreening)
    {
        step.authority = AuthorityGate::ReadOnlyAutomatic;
    }
    assert!(downgraded_full_text.validate().is_err());
    Ok(())
}

#[test]
fn assess_plan_readiness_reports_invalid_single_source_and_missing_press() {
    let mut invalid_plan = sample_plan(2, true);
    invalid_plan.title = "  ".to_owned();
    let invalid_findings = assess_plan_readiness(&invalid_plan);
    assert_eq!(invalid_findings.len(), 1);
    assert_eq!(
        invalid_findings
            .first()
            .map(|f| (f.code.as_str(), f.blocking)),
        Some(("plan.contract.invalid", true))
    );

    let warn_plan = sample_plan(1, false);
    let warn_findings = assess_plan_readiness(&warn_plan);
    let summary: Vec<(&str, bool)> = warn_findings
        .iter()
        .map(|f| (f.code.as_str(), f.blocking))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("plan.sources.single", false),
            ("plan.press.not_required", false),
        ]
    );

    let ready_plan = sample_plan(2, true);
    assert!(assess_plan_readiness(&ready_plan).is_empty());
}
