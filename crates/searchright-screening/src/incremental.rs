//! Replay adapters for explicitly bound, recorded human criterion evidence.

use searchright_contracts::{
    CriterionOutcome, CriterionScreeningState, DecisionValue, RecordedCriterionDecision,
    ReviewerKind, ScreeningPolicy, ScreeningRound,
};

use crate::{ScreeningBoard, ScreeningError, ScreeningStatus, validate_decision};

/// Validate an original human criterion decision without changing it.
///
/// Content bindings are checked by the incremental caller; existing authority and
/// field checks remain in the screening engine.
pub fn validate_recorded_criterion_decision(
    recorded: &RecordedCriterionDecision,
    policy: &ScreeningPolicy,
) -> Result<(), ScreeningError> {
    validate_decision(&recorded.decision, policy)?;
    if recorded.decision.reviewer_kind != ReviewerKind::Human
        || recorded.decision.round != ScreeningRound::TitleAbstract
        || recorded.criterion_id.trim().is_empty()
    {
        return Err(ScreeningError::InvalidCriterionEvidence);
    }
    if let Some(reason) = &recorded.decision.exclusion_reason
        && reason.criterion_id != recorded.criterion_id
    {
        return Err(ScreeningError::InvalidCriterionEvidence);
    }
    Ok(())
}

/// Replay current matching evidence using the existing screening board.
///
/// Callers must check content bindings first. Conflicts and insufficient evidence
/// remain unresolved; this function creates no decisions or adjudications.
pub fn replay_criterion_decisions(
    policy: &ScreeningPolicy,
    cluster_id: &str,
    criterion_id: &str,
    records: &[RecordedCriterionDecision],
) -> Result<CriterionScreeningState, ScreeningError> {
    let mut board = ScreeningBoard::new(policy.clone())?;
    let mut decision_ids = Vec::new();
    for record in records {
        validate_recorded_criterion_decision(record, policy)?;
        if record.decision.subject_id != cluster_id
            || record.criterion_id != criterion_id
            || records.first().is_some_and(|first| {
                record.decision.review_id != first.decision.review_id
                    || record.criterion_sha256 != first.criterion_sha256
                    || record.cluster_content_sha256 != first.cluster_content_sha256
            })
        {
            return Err(ScreeningError::InvalidCriterionEvidence);
        }
        board.submit(record.decision.clone())?;
        decision_ids.push(record.decision.decision_id.clone());
    }
    decision_ids.sort();
    let outcome = match board.status(cluster_id, ScreeningRound::TitleAbstract) {
        ScreeningStatus::Pending { .. } => CriterionOutcome::Pending,
        ScreeningStatus::Conflict => CriterionOutcome::Conflict,
        ScreeningStatus::Consensus(value) | ScreeningStatus::Resolved(value) => match value {
            DecisionValue::Include => CriterionOutcome::Satisfied,
            DecisionValue::Exclude => CriterionOutcome::NotSatisfied,
            DecisionValue::Unclear => CriterionOutcome::Unclear,
        },
    };
    Ok(CriterionScreeningState {
        outcome,
        decision_ids,
    })
}
