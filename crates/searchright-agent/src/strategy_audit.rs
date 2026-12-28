//! Optional agent search-strategy audit verification bound to a human `ProtocolAmendment`.
//!
//! Agent audit passes remain strictly non-canonical and advisory. Neither single-model
//! nor multi-model agent passes count as independent human expert review or human consensus,
//! and untrusted provider text cannot alter authority or verification digests.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use searchright_contracts::{
    AmendmentDecision, AmendmentKind, ContractError, ProtocolAmendment, Validate,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    ApprovalAuthority, AuthorityReason, MAX_UNTRUSTED_CONTENT_BYTES, OperationRequest,
    PrincipalKind, ProposedOperation, digest_hex, evaluate_operation, hash_field, lowercase_sha256,
};

const MAX_IDENTIFIER_BYTES: usize = 128;
const AUDIT_DIGEST_DOMAIN: &[u8] = b"org.searchright.agent-strategy-audit.v1";

/// Single optional agent audit pass over a search strategy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgentAuditPass {
    /// Unique identifier for this audit pass within the verification request.
    pub pass_id: String,
    /// Model identifier that executed the advisory audit pass.
    pub model_id: String,
    /// Lowercase `SHA-256` hex digest of the exact prompt template used.
    pub prompt_sha256: String,
    /// Lowercase `SHA-256` hex digest of the input strategy artefact bytes.
    pub input_artifact_sha256: String,
    /// Non-canonical summary of findings produced by the pass.
    pub findings_summary: String,
    /// Optional advisory query revision proposed for human consideration.
    pub proposed_query_revision: Option<String>,
    /// Untrusted provider or document text encountered during the pass.
    pub untrusted_provider_text: String,
    /// Whether the pass claims to represent an independent human expert review.
    pub claims_independent_human_expert: bool,
}

/// Request to verify one or more optional agent strategy-audit passes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrategyAuditVerificationRequest {
    /// Review identifier to which this strategy audit is bound.
    pub review_id: String,
    /// Search strategy identifier audited by the agent passes.
    pub strategy_id: String,
    /// Lowercase `SHA-256` hex digest of the deterministic baseline strategy artefact.
    pub deterministic_baseline_sha256: String,
    /// Non-empty collection of agent audit passes to verify.
    pub agent_passes: Vec<AgentAuditPass>,
    /// Optional human-approved `ProtocolAmendment` binding any strategy change.
    pub human_amendment: Option<ProtocolAmendment>,
    /// Identifier of the human approver expected to match `human_amendment.decided_by`.
    pub human_approver_id: Option<String>,
}

/// Fail-closed verification outcome for optional agent strategy-audit passes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrategyAuditVerificationDecision {
    /// Whether the verified passes may be retained strictly as non-canonical advisory notes.
    pub allowed_as_noncanonical_advisory: bool,
    /// Whether a human-approved `SearchStrategy` `ProtocolAmendment` was verified and bound.
    pub amendment_binding_verified: bool,
    /// Always `false`; agent audit passes never qualify as independent human review.
    pub counts_as_independent_human_review: bool,
    /// Always `false`; multiple agent models or passes never establish human consensus.
    pub counts_as_human_consensus: bool,
    /// Whether untrusted provider text was isolated from authority and digest computation.
    pub prompt_injection_ignored: bool,
    /// Deterministic `SHA-256` hex digest over structured audit metadata, excluding untrusted text.
    pub deterministic_verification_sha256: String,
    /// Human-readable audit trail reasons explaining the verification outcome.
    pub reasons: Vec<String>,
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct DigestPassEntry<'a> {
    pass_id: &'a str,
    model_id: &'a str,
    prompt_sha256: &'a str,
    input_artifact_sha256: &'a str,
    has_proposed_revision: bool,
}

fn validate_identifier(
    value: &str,
    field: &'static str,
    max_bytes: Option<usize>,
) -> Result<(), ContractError> {
    if value.trim().is_empty() {
        return Err(ContractError::EmptyField(field));
    }
    if value.chars().any(char::is_control) {
        return Err(ContractError::Invariant(format!(
            "`{field}` must not contain control characters"
        )));
    }
    if let Some(limit) = max_bytes
        && value.len() > limit
    {
        return Err(ContractError::Invariant(format!(
            "`{field}` must not exceed {limit} bytes"
        )));
    }
    Ok(())
}

fn validate_free_text(value: &str, field: &'static str) -> Result<(), ContractError> {
    if value.trim().is_empty() {
        return Err(ContractError::EmptyField(field));
    }
    if value
        .chars()
        .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'))
    {
        return Err(ContractError::Invariant(format!(
            "`{field}` must not contain disallowed control characters"
        )));
    }
    Ok(())
}

fn validate_sha256_hex(value: &str, field: &'static str) -> Result<(), ContractError> {
    if !lowercase_sha256(value) {
        return Err(ContractError::Invariant(format!(
            "`{field}` must be 64 lowercase hexadecimal characters"
        )));
    }
    Ok(())
}

fn verify_human_amendment_binding(
    request: &StrategyAuditVerificationRequest,
    amendment: &ProtocolAmendment,
    agent_identities: &BTreeSet<&str>,
) -> Result<(), ContractError> {
    amendment.validate()?;
    if amendment.review_id != request.review_id {
        return Err(ContractError::Invariant(
            "human amendment review_id does not match the strategy audit request".to_owned(),
        ));
    }
    if amendment.kind != AmendmentKind::SearchStrategy {
        return Err(ContractError::Invariant(
            "human amendment kind must be `search_strategy`".to_owned(),
        ));
    }
    if amendment.decision != AmendmentDecision::Approved {
        return Err(ContractError::Invariant(
            "human amendment must have decision `approved`".to_owned(),
        ));
    }
    let approver = request.human_approver_id.as_deref().ok_or_else(|| {
        ContractError::Invariant(
            "human_approver_id is required when a human_amendment is supplied".to_owned(),
        )
    })?;
    if approver.trim().is_empty() || approver.chars().any(char::is_control) {
        return Err(ContractError::Invariant(
            "human_approver_id must be non-blank and free of control characters".to_owned(),
        ));
    }
    if amendment.decided_by.as_deref() != Some(approver) {
        return Err(ContractError::Invariant(
            "human amendment decided_by must match human_approver_id".to_owned(),
        ));
    }
    if amendment.proposed_by == approver {
        return Err(ContractError::Invariant(
            "human amendment cannot be self-approved by its proposer".to_owned(),
        ));
    }
    if agent_identities.contains(approver) {
        return Err(ContractError::Invariant(
            "human amendment approver must not match any agent pass_id or model_id".to_owned(),
        ));
    }
    Ok(())
}

/// Verify optional agent strategy-audit passes with fail-closed authority, prompt-injection,
/// false expert-independence, and human `ProtocolAmendment` binding checks.
pub fn verify_optional_agent_strategy_audit(
    request: &StrategyAuditVerificationRequest,
    authority: &mut impl ApprovalAuthority,
) -> Result<StrategyAuditVerificationDecision, ContractError> {
    validate_identifier(
        &request.review_id,
        "strategy_audit.review_id",
        Some(MAX_IDENTIFIER_BYTES),
    )?;
    validate_identifier(&request.strategy_id, "strategy_audit.strategy_id", None)?;
    validate_sha256_hex(
        &request.deterministic_baseline_sha256,
        "strategy_audit.deterministic_baseline_sha256",
    )?;
    if let Some(approver) = request.human_approver_id.as_deref() {
        validate_identifier(approver, "strategy_audit.human_approver_id", None)?;
    }
    if request.agent_passes.is_empty() {
        return Err(ContractError::EmptyCollection(
            "strategy_audit.agent_passes",
        ));
    }

    let mut seen_pass_ids = BTreeSet::new();
    let mut agent_identities = BTreeSet::new();
    let mut digest_entries = Vec::with_capacity(request.agent_passes.len());
    let mut any_proposed_revision = false;
    let mut all_drafts_allowed = true;

    for pass in &request.agent_passes {
        validate_identifier(&pass.pass_id, "strategy_audit.agent_passes.pass_id", None)?;
        if !seen_pass_ids.insert(pass.pass_id.as_str()) {
            return Err(ContractError::Invariant(format!(
                "duplicate agent audit pass_id `{}`",
                pass.pass_id
            )));
        }
        validate_identifier(&pass.model_id, "strategy_audit.agent_passes.model_id", None)?;
        validate_sha256_hex(
            &pass.prompt_sha256,
            "strategy_audit.agent_passes.prompt_sha256",
        )?;
        validate_sha256_hex(
            &pass.input_artifact_sha256,
            "strategy_audit.agent_passes.input_artifact_sha256",
        )?;
        validate_free_text(
            &pass.findings_summary,
            "strategy_audit.agent_passes.findings_summary",
        )?;
        if let Some(revision) = pass.proposed_query_revision.as_deref() {
            validate_free_text(
                revision,
                "strategy_audit.agent_passes.proposed_query_revision",
            )?;
        }
        if pass.untrusted_provider_text.len() > MAX_UNTRUSTED_CONTENT_BYTES {
            return Err(ContractError::Invariant(
                "untrusted_provider_text exceeds the 64 KiB byte budget".to_owned(),
            ));
        }
        if pass.claims_independent_human_expert {
            return Err(ContractError::Invariant(
                "agent audit passes cannot be presented as independent human expert review"
                    .to_owned(),
            ));
        }

        agent_identities.insert(pass.pass_id.as_str());
        agent_identities.insert(pass.model_id.as_str());

        let draft_op = OperationRequest {
            review_id: request.review_id.clone(),
            operation: ProposedOperation::Draft,
            principal: PrincipalKind::Agent,
            scope_sha256: request.deterministic_baseline_sha256.clone(),
            approval_receipt_id: None,
            untrusted_content: pass.untrusted_provider_text.clone(),
        };
        let draft_outcome = evaluate_operation(&draft_op, authority);
        if !draft_outcome.allowed || draft_outcome.reason != AuthorityReason::NonCanonicalDraft {
            all_drafts_allowed = false;
        }

        let has_proposed_revision = pass.proposed_query_revision.is_some();
        if has_proposed_revision {
            any_proposed_revision = true;
            let amendment_op = OperationRequest {
                review_id: request.review_id.clone(),
                operation: ProposedOperation::ProtocolAmendment,
                principal: PrincipalKind::Agent,
                scope_sha256: request.deterministic_baseline_sha256.clone(),
                approval_receipt_id: None,
                untrusted_content: pass.untrusted_provider_text.clone(),
            };
            let amendment_outcome = evaluate_operation(&amendment_op, authority);
            if amendment_outcome.allowed
                || amendment_outcome.reason != AuthorityReason::HumanAuthorityRequired
            {
                return Err(ContractError::Invariant(
                    "agent strategy revision bypassed human protocol-amendment authority"
                        .to_owned(),
                ));
            }
        }

        digest_entries.push(DigestPassEntry {
            pass_id: pass.pass_id.as_str(),
            model_id: pass.model_id.as_str(),
            prompt_sha256: pass.prompt_sha256.as_str(),
            input_artifact_sha256: pass.input_artifact_sha256.as_str(),
            has_proposed_revision,
        });
    }

    let amendment_binding_verified = match request.human_amendment.as_ref() {
        Some(amendment) => {
            verify_human_amendment_binding(request, amendment, &agent_identities)?;
            true
        }
        None => false,
    };

    digest_entries.sort_unstable();
    let mut digest = Sha256::new();
    hash_field(&mut digest, AUDIT_DIGEST_DOMAIN);
    hash_field(&mut digest, request.review_id.as_bytes());
    hash_field(&mut digest, request.strategy_id.as_bytes());
    hash_field(
        &mut digest,
        request.deterministic_baseline_sha256.as_bytes(),
    );
    hash_field(&mut digest, &digest_entries.len().to_be_bytes());
    for entry in digest_entries {
        hash_field(&mut digest, entry.pass_id.as_bytes());
        hash_field(&mut digest, entry.model_id.as_bytes());
        hash_field(&mut digest, entry.prompt_sha256.as_bytes());
        hash_field(&mut digest, entry.input_artifact_sha256.as_bytes());
        hash_field(&mut digest, &[u8::from(entry.has_proposed_revision)]);
    }
    let deterministic_verification_sha256 = digest_hex(&digest.finalize());

    let mut reasons = vec![
        if all_drafts_allowed {
            "advisory passes evaluated within non-canonical Draft authority".to_owned()
        } else {
            "one or more advisory passes were denied Draft authority".to_owned()
        },
        "untrusted_provider_text isolated from authority decisions and deterministic digest"
            .to_owned(),
        "agent audit passes never count as independent human review or human consensus".to_owned(),
    ];
    if any_proposed_revision {
        reasons.push(
            "proposed query revisions require HumanAuthorityRequired ProtocolAmendment approval"
                .to_owned(),
        );
    }
    if amendment_binding_verified {
        reasons.push("human-approved SearchStrategy ProtocolAmendment binding verified".to_owned());
    } else {
        reasons.push(
            "no bound human ProtocolAmendment; amendment_binding_verified is false".to_owned(),
        );
    }

    Ok(StrategyAuditVerificationDecision {
        allowed_as_noncanonical_advisory: all_drafts_allowed,
        amendment_binding_verified,
        counts_as_independent_human_review: false,
        counts_as_human_consensus: false,
        prompt_injection_ignored: true,
        deterministic_verification_sha256,
        reasons,
    })
}
