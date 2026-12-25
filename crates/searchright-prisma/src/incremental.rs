//! Partial living-review counts before final PRISMA-flow reconciliation.

use std::collections::BTreeSet;

use searchright_contracts::{ClusterScreeningState, LivingScreeningCounts, ScreeningDisposition};

use crate::PrismaError;

/// Derive partial counts without treating proposed duplicates as removals.
///
/// Candidate screening units do not fill the frozen PRISMA flow, which requires
/// approved duplicate removal, retrieval outcomes and full-text reconciliation.
pub fn living_screening_counts(
    observations: u64,
    proposed_duplicate_records: u64,
    units: &[ClusterScreeningState],
) -> Result<LivingScreeningCounts, PrismaError> {
    let mut counts = LivingScreeningCounts {
        observations,
        proposed_duplicate_records,
        screening_units: 0,
        pending_units: 0,
        eligible_units: 0,
        excluded_units: 0,
    };
    let mut seen = BTreeSet::new();
    for unit in units {
        if !seen.insert(&unit.cluster_id) {
            return Err(PrismaError::DuplicateScreeningUnit(unit.cluster_id.clone()));
        }
        counts.screening_units = increment(counts.screening_units)?;
        let target = match unit.disposition {
            ScreeningDisposition::Pending => &mut counts.pending_units,
            ScreeningDisposition::Eligible => &mut counts.eligible_units,
            ScreeningDisposition::Excluded => &mut counts.excluded_units,
        };
        *target = increment(*target)?;
    }
    let expected = observations
        .checked_sub(proposed_duplicate_records)
        .ok_or(PrismaError::RemovedExceedsIdentified)?;
    if expected != counts.screening_units {
        return Err(PrismaError::CountMismatch {
            field: "candidate_screening_units",
            expected,
            actual: counts.screening_units,
        });
    }
    Ok(counts)
}

fn increment(value: u64) -> Result<u64, PrismaError> {
    value.checked_add(1).ok_or(PrismaError::CountOverflow {
        field: "living_screening_units",
    })
}
