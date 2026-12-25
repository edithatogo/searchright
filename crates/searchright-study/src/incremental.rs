//! Screening frontiers over existing, evidence-bearing study membership.

use std::collections::{BTreeMap, BTreeSet};

use searchright_contracts::{
    Report, ReportScreeningFrontier, RetrievalStatus, ScreeningDisposition, Study,
    StudyScreeningFrontier, Validate,
};

use crate::StudyGraphError;

/// Recompute a study's frontier using only its already-linked reports.
///
/// The caller validates the full graph and linkage evidence before selecting this
/// subset. Missing source records stay pending. All linked records must agree
/// before a report is projected as eligible or excluded. No links are edited.
pub fn study_screening_frontier(
    study: &Study,
    reports: &[Report],
    record_states: &BTreeMap<String, ScreeningDisposition>,
) -> Result<StudyScreeningFrontier, StudyGraphError> {
    study.validate()?;
    let required: BTreeSet<&str> = study.report_ids.iter().map(String::as_str).collect();
    let supplied: BTreeSet<&str> = reports
        .iter()
        .map(|report| report.report_id.as_str())
        .collect();
    if required != supplied || supplied.len() != reports.len() {
        return Err(StudyGraphError::InvalidOperationEvidence(
            "study screening projection",
        ));
    }
    let mut frontiers = Vec::new();
    for report in reports {
        report.validate()?;
        let states: Vec<ScreeningDisposition> = report
            .record_ids
            .iter()
            .map(|record_id| {
                record_states
                    .get(record_id)
                    .copied()
                    .unwrap_or(ScreeningDisposition::Pending)
            })
            .collect();
        let screening = if !states.is_empty()
            && states
                .iter()
                .all(|state| *state == ScreeningDisposition::Eligible)
        {
            ScreeningDisposition::Eligible
        } else if !states.is_empty()
            && states
                .iter()
                .all(|state| *state == ScreeningDisposition::Excluded)
        {
            ScreeningDisposition::Excluded
        } else {
            ScreeningDisposition::Pending
        };
        let retrieval = report
            .retrieval_attempts
            .last()
            .map_or(RetrievalStatus::NotAttempted, |attempt| {
                attempt.status.clone()
            });
        frontiers.push(ReportScreeningFrontier {
            report_id: report.report_id.clone(),
            screening,
            retrieval,
        });
    }
    frontiers.sort_by(|left, right| left.report_id.cmp(&right.report_id));
    Ok(StudyScreeningFrontier {
        study_id: study.study_id.clone(),
        reports: frontiers,
    })
}
