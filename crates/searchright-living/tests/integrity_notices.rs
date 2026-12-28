//! Integration tests for Track 42.3 integrity notice propagation without
//! mutating historical downstream screening or synthesis conclusions.

use std::collections::BTreeSet;
use std::error::Error;

use searchright_contracts::ContractError;
use searchright_living::LivingError;
use searchright_living::notices::{
    IntegrityNotice, IntegrityNoticeKind, NoticePropagationReport, PropagatedNoticeRecord,
    RecordConclusionSnapshot, propagate_integrity_notices,
};

fn hex64(ch: char) -> String {
    std::iter::repeat_n(ch, 64).collect()
}

fn snapshot(
    record_id: &str,
    doi: Option<&str>,
    pmid: Option<&str>,
    study_id: Option<&str>,
    screening_status: &str,
    synthesis_status: &str,
    conclusion_digest: String,
) -> RecordConclusionSnapshot {
    RecordConclusionSnapshot {
        record_id: record_id.to_owned(),
        doi: doi.map(str::to_owned),
        pmid: pmid.map(str::to_owned),
        study_id: study_id.map(str::to_owned),
        screening_status: screening_status.to_owned(),
        synthesis_status: synthesis_status.to_owned(),
        conclusion_digest,
    }
}

fn notice(
    notice_id: &str,
    kind: IntegrityNoticeKind,
    target_record_ids: Vec<&str>,
    target_dois: Vec<&str>,
    target_pmids: Vec<&str>,
    requires_human_adjudication: bool,
) -> IntegrityNotice {
    IntegrityNotice {
        notice_id: notice_id.to_owned(),
        kind,
        target_record_ids: target_record_ids.into_iter().map(str::to_owned).collect(),
        target_dois: target_dois.into_iter().map(str::to_owned).collect(),
        target_pmids: target_pmids.into_iter().map(str::to_owned).collect(),
        issued_at: "2026-10-01T12:00:00Z".to_owned(),
        source_authority: "publisher-registry".to_owned(),
        source_observation_id: format!("obs-{notice_id}"),
        summary: format!("Integrity notice `{notice_id}` issued by publisher registry"),
        requires_human_adjudication,
    }
}

fn find_propagated<'a>(
    records: &'a [PropagatedNoticeRecord],
    notice_id: &str,
    record_id: &str,
) -> Result<&'a PropagatedNoticeRecord, Box<dyn Error>> {
    records
        .iter()
        .find(|entry| entry.notice_id == notice_id && entry.affected_record_id == record_id)
        .ok_or_else(|| format!("missing propagated record for ({notice_id}, {record_id})").into())
}

#[test]
fn propagates_all_four_notice_kinds_without_mutating_conclusions() -> Result<(), Box<dyn Error>> {
    let d1 = format!("blake3:{}", hex64('a'));
    let d2 = format!("sha256:{}", hex64('b'));
    let d3 = hex64('c');
    let d4 = format!("blake3:{}", hex64('d'));
    let d5 = format!("sha256:{}", hex64('e'));

    let snapshots = vec![
        snapshot(
            "rec-1",
            Some("10.1000/rec1"),
            Some("10001"),
            Some("study-1"),
            "included_historical",
            "synthesized_historical",
            d1.clone(),
        ),
        snapshot(
            "rec-2",
            Some("10.1000/rec2"),
            Some("10002"),
            None,
            "included_historical",
            "synthesized_historical",
            d2.clone(),
        ),
        snapshot(
            "rec-3",
            None,
            Some(" 10003 "),
            Some("study-3"),
            "pending_review",
            "awaiting_adjudication",
            d3.clone(),
        ),
        snapshot(
            "rec-4",
            Some("10.1000/rec4"),
            None,
            None,
            "included_historical",
            "synthesized_historical",
            d4.clone(),
        ),
        snapshot(
            "rec-5",
            Some("10.1000/rec5"),
            Some("10005"),
            Some("study-5"),
            "included_historical",
            "synthesized_historical",
            d5.clone(),
        ),
    ];
    let snapshots_before = snapshots.clone();

    // Notice n-1 matches rec-1 on record_id, doi, and pmid simultaneously: must prefer "record_id".
    let notices = vec![
        notice(
            "n-1",
            IntegrityNoticeKind::Correction,
            vec!["rec-1"],
            vec!["10.1000/rec1"],
            vec!["10001"],
            false,
        ),
        notice(
            "n-2",
            IntegrityNoticeKind::Withdrawal,
            vec![],
            vec!["https://doi.org/10.1000/REC2"],
            vec![],
            true,
        ),
        notice(
            "n-3",
            IntegrityNoticeKind::Retraction,
            vec![],
            vec![],
            vec!["10003"],
            true,
        ),
        notice(
            "n-4",
            IntegrityNoticeKind::ExpressionOfConcern,
            vec!["rec-4"],
            vec![],
            vec![],
            true,
        ),
    ];

    let report = propagate_integrity_notices(&snapshots, &notices)?;

    // Explicit proof that input snapshots and historical digests are untouched.
    assert_eq!(snapshots, snapshots_before);
    assert!(!report.downstream_conclusions_mutated);
    assert_eq!(report.total_notices, 4);
    assert_eq!(report.propagated_records.len(), 4);

    let r1 = find_propagated(&report.propagated_records, "n-1", "rec-1")?;
    assert_eq!(r1.kind, IntegrityNoticeKind::Correction);
    assert_eq!(r1.matched_by, "record_id");
    assert_eq!(r1.historical_conclusion_digest, d1);
    assert!(!r1.requires_human_adjudication);
    assert!(!r1.downstream_conclusion_mutated);

    let r2 = find_propagated(&report.propagated_records, "n-2", "rec-2")?;
    assert_eq!(r2.kind, IntegrityNoticeKind::Withdrawal);
    assert_eq!(r2.matched_by, "doi");
    assert_eq!(r2.historical_conclusion_digest, d2);
    assert!(r2.requires_human_adjudication);
    assert!(!r2.downstream_conclusion_mutated);

    let r3 = find_propagated(&report.propagated_records, "n-3", "rec-3")?;
    assert_eq!(r3.kind, IntegrityNoticeKind::Retraction);
    assert_eq!(r3.matched_by, "pmid");
    assert_eq!(r3.historical_conclusion_digest, d3);
    assert!(r3.requires_human_adjudication);
    assert!(!r3.downstream_conclusion_mutated);

    let r4 = find_propagated(&report.propagated_records, "n-4", "rec-4")?;
    assert_eq!(r4.kind, IntegrityNoticeKind::ExpressionOfConcern);
    assert_eq!(r4.matched_by, "record_id");
    assert_eq!(r4.historical_conclusion_digest, d4);
    assert!(r4.requires_human_adjudication);
    assert!(!r4.downstream_conclusion_mutated);

    let expected_affected_records: BTreeSet<String> = ["rec-1", "rec-2", "rec-3", "rec-4"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let expected_affected_studies: BTreeSet<String> = ["study-1", "study-3"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let expected_unaffected_records: BTreeSet<String> =
        std::iter::once("rec-5").map(str::to_owned).collect();

    assert_eq!(report.affected_record_ids, expected_affected_records);
    assert_eq!(report.affected_study_ids, expected_affected_studies);
    assert_eq!(report.unaffected_record_ids, expected_unaffected_records);
    assert!(report.report_digest.starts_with("blake3:"));
    assert_eq!(report.report_digest.len(), 71);
    assert_eq!(
        snapshots_before.get(4).map(|s| &s.conclusion_digest),
        Some(&d5)
    );

    Ok(())
}

#[test]
fn propagates_across_multi_report_study_leaving_unrelated_studies_unaffected()
-> Result<(), Box<dyn Error>> {
    let d_m1 = format!("blake3:{}", hex64('1'));
    let d_m2 = format!("blake3:{}", hex64('2'));
    let unrelated_digest_a = format!("blake3:{}", hex64('3'));
    let unrelated_digest_b = format!("blake3:{}", hex64('4'));
    let d_solo = format!("blake3:{}", hex64('5'));

    let snapshots = vec![
        snapshot(
            "rec-m1",
            None,
            Some("99001"),
            Some("study-multi"),
            "included_historical",
            "synthesized_historical",
            d_m1.clone(),
        ),
        snapshot(
            "rec-m2",
            Some("10.1000/sibling-report"),
            None,
            Some("study-multi"),
            "included_historical",
            "synthesized_historical",
            d_m2.clone(),
        ),
        snapshot(
            "rec-u1",
            None,
            Some("88001"),
            Some("study-unrelated"),
            "included_historical",
            "synthesized_historical",
            unrelated_digest_a,
        ),
        snapshot(
            "rec-u2",
            None,
            None,
            Some("study-unrelated"),
            "pending_review",
            "awaiting_adjudication",
            unrelated_digest_b,
        ),
        snapshot(
            "rec-solo",
            None,
            None,
            None,
            "included_historical",
            "synthesized_historical",
            d_solo,
        ),
    ];

    let notices = vec![notice(
        "n-retract-multi",
        IntegrityNoticeKind::Retraction,
        vec![],
        vec![],
        vec!["99001"],
        true,
    )];

    let report = propagate_integrity_notices(&snapshots, &notices)?;

    assert!(!report.downstream_conclusions_mutated);
    assert_eq!(report.propagated_records.len(), 2);

    let primary = find_propagated(&report.propagated_records, "n-retract-multi", "rec-m1")?;
    assert_eq!(primary.matched_by, "pmid");
    assert_eq!(primary.affected_study_id.as_deref(), Some("study-multi"));
    assert_eq!(primary.historical_conclusion_digest, d_m1);
    assert!(!primary.downstream_conclusion_mutated);

    let sibling = find_propagated(&report.propagated_records, "n-retract-multi", "rec-m2")?;
    assert_eq!(sibling.matched_by, "study_link");
    assert_eq!(sibling.affected_study_id.as_deref(), Some("study-multi"));
    assert_eq!(sibling.historical_conclusion_digest, d_m2);
    assert!(!sibling.downstream_conclusion_mutated);

    let expected_affected: BTreeSet<String> = ["rec-m1", "rec-m2"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let expected_unaffected: BTreeSet<String> = ["rec-solo", "rec-u1", "rec-u2"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let expected_studies: BTreeSet<String> =
        std::iter::once("study-multi").map(str::to_owned).collect();

    assert_eq!(report.affected_record_ids, expected_affected);
    assert_eq!(report.unaffected_record_ids, expected_unaffected);
    assert_eq!(report.affected_study_ids, expected_studies);

    Ok(())
}

#[test]
fn normalizes_doi_prefixes_whitespace_and_case() -> Result<(), Box<dyn Error>> {
    let snapshots = vec![
        snapshot(
            "rec-doi-1",
            Some("10.1000/abc"),
            None,
            None,
            "included_historical",
            "synthesized_historical",
            format!("blake3:{}", hex64('a')),
        ),
        snapshot(
            "rec-doi-2",
            Some("  HTTP://DOI.ORG/10.1000/XYZ  "),
            None,
            None,
            "included_historical",
            "synthesized_historical",
            format!("sha256:{}", hex64('b')),
        ),
        snapshot(
            "rec-doi-3",
            Some("DOI: 10.1000/Def"),
            None,
            None,
            "pending_review",
            "awaiting_adjudication",
            hex64('c'),
        ),
    ];

    let notices = vec![notice(
        "n-doi",
        IntegrityNoticeKind::Correction,
        vec![],
        vec![
            " https://doi.org/10.1000/ABC ",
            "doi:10.1000/xyz",
            "https://DOI.org/10.1000/DEF",
        ],
        vec![],
        false,
    )];

    let report = propagate_integrity_notices(&snapshots, &notices)?;
    assert_eq!(report.propagated_records.len(), 3);
    for entry in &report.propagated_records {
        assert_eq!(entry.matched_by, "doi");
        assert!(!entry.downstream_conclusion_mutated);
    }

    Ok(())
}

#[test]
fn report_digest_is_order_invariant_across_input_permutations() -> Result<(), Box<dyn Error>> {
    let s1 = snapshot(
        "rec-1",
        Some("https://doi.org/10.1000/One"),
        Some("111"),
        Some("study-a"),
        "included_historical",
        "synthesized_historical",
        format!("blake3:{}", hex64('1')),
    );
    let s2 = snapshot(
        "rec-2",
        None,
        None,
        Some("study-a"),
        "included_historical",
        "synthesized_historical",
        format!("blake3:{}", hex64('2')),
    );
    let s3 = snapshot(
        "rec-3",
        Some("10.1000/three"),
        Some("333"),
        None,
        "pending_review",
        "awaiting_adjudication",
        format!("sha256:{}", hex64('3')),
    );

    let n1 = notice(
        "notice-b",
        IntegrityNoticeKind::ExpressionOfConcern,
        vec!["rec-3"],
        vec!["10.1000/three"],
        vec!["333"],
        true,
    );
    let n2 = notice(
        "notice-a",
        IntegrityNoticeKind::Retraction,
        vec![],
        vec!["10.1000/one", "https://doi.org/10.1000/missing"],
        vec![],
        true,
    );

    let n1_permuted = notice(
        "notice-b",
        IntegrityNoticeKind::ExpressionOfConcern,
        vec!["rec-3"],
        vec!["DOI:10.1000/THREE"],
        vec![" 333 "],
        true,
    );
    let n2_permuted = notice(
        "notice-a",
        IntegrityNoticeKind::Retraction,
        vec![],
        vec!["https://doi.org/10.1000/missing", "10.1000/ONE"],
        vec![],
        true,
    );

    let report_forward =
        propagate_integrity_notices(&[s1.clone(), s2.clone(), s3.clone()], &[n1, n2])?;
    let report_permuted = propagate_integrity_notices(&[s3, s2, s1], &[n2_permuted, n1_permuted])?;

    assert_eq!(report_forward, report_permuted);
    assert_eq!(report_forward.report_digest, report_permuted.report_digest);
    assert!(report_forward.report_digest.starts_with("blake3:"));
    assert_eq!(report_forward.report_digest.len(), 71);

    Ok(())
}

#[test]
fn serde_json_roundtrip_preserves_report_and_denies_unknown_fields() -> Result<(), Box<dyn Error>> {
    let snapshots = vec![snapshot(
        "rec-1",
        Some("10.1000/roundtrip"),
        Some("555"),
        Some("study-rt"),
        "included_historical",
        "synthesized_historical",
        format!("blake3:{}", hex64('f')),
    )];
    let notices = vec![notice(
        "n-eoc",
        IntegrityNoticeKind::ExpressionOfConcern,
        vec![],
        vec!["10.1000/roundtrip"],
        vec![],
        true,
    )];

    let report = propagate_integrity_notices(&snapshots, &notices)?;
    let encoded_report = serde_json::to_string(&report)?;
    assert!(encoded_report.contains("\"expression_of_concern\""));
    let decoded_report: NoticePropagationReport = serde_json::from_str(&encoded_report)?;
    assert_eq!(decoded_report, report);

    let encoded_notice = serde_json::to_string(&notices)?;
    let decoded_notices: Vec<IntegrityNotice> = serde_json::from_str(&encoded_notice)?;
    assert_eq!(decoded_notices, notices);

    let encoded_snapshots = serde_json::to_string(&snapshots)?;
    let decoded_snapshots: Vec<RecordConclusionSnapshot> =
        serde_json::from_str(&encoded_snapshots)?;
    assert_eq!(decoded_snapshots, snapshots);

    let unknown_field_snapshot = format!(
        "{{\"record_id\":\"rec-1\",\"doi\":null,\"pmid\":null,\"study_id\":null,\"screening_status\":\"included_historical\",\"synthesis_status\":\"synthesized_historical\",\"conclusion_digest\":\"{}\",\"extra_field\":true}}",
        hex64('0')
    );
    assert!(serde_json::from_str::<RecordConclusionSnapshot>(&unknown_field_snapshot).is_err());

    Ok(())
}

#[test]
fn rejects_empty_targets_and_duplicate_identifiers_fail_closed() -> Result<(), Box<dyn Error>> {
    let base_snapshot = snapshot(
        "rec-1",
        Some("10.1000/dup"),
        None,
        None,
        "included_historical",
        "synthesized_historical",
        hex64('a'),
    );

    // Empty targets on notice.
    let empty_target_notice = notice(
        "n-empty",
        IntegrityNoticeKind::Correction,
        vec![],
        vec![],
        vec![],
        false,
    );
    let empty_err =
        propagate_integrity_notices(std::slice::from_ref(&base_snapshot), &[empty_target_notice]);
    assert!(matches!(
        empty_err,
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // Duplicate notice_id.
    let n_dup_1 = notice(
        "n-dup",
        IntegrityNoticeKind::Correction,
        vec!["rec-1"],
        vec![],
        vec![],
        false,
    );
    let n_dup_2 = notice(
        "n-dup",
        IntegrityNoticeKind::Retraction,
        vec!["rec-1"],
        vec![],
        vec![],
        true,
    );
    let dup_notice_err =
        propagate_integrity_notices(std::slice::from_ref(&base_snapshot), &[n_dup_1, n_dup_2]);
    assert!(matches!(
        dup_notice_err,
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // Duplicate record_id.
    let dup_record_err = propagate_integrity_notices(&[base_snapshot.clone(), base_snapshot], &[]);
    assert!(matches!(
        dup_record_err,
        Err(LivingError::DuplicateRecord(id)) if id == "rec-1"
    ));

    // DOI that becomes empty after stripping prefix.
    let empty_doi_notice = notice(
        "n-bad-doi",
        IntegrityNoticeKind::Correction,
        vec![],
        vec!["https://doi.org/"],
        vec![],
        false,
    );
    let bad_doi_err = propagate_integrity_notices(&[], &[empty_doi_notice]);
    assert!(matches!(
        bad_doi_err,
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    Ok(())
}

#[test]
fn rejects_malformed_conclusion_digests_fail_closed() -> Result<(), Box<dyn Error>> {
    let malformed_digests = vec![
        String::new(),
        "   ".to_owned(),
        hex64('A'),
        format!("blake3:{}", hex64('A')),
        format!("sha256:{}", "a".repeat(63)),
        format!("blake3:{}", "a".repeat(65)),
        format!("md5:{}", hex64('a')),
        format!("blake3:{}z", "a".repeat(63)),
    ];

    for bad_digest in malformed_digests {
        let bad_snapshot = snapshot(
            "rec-bad-digest",
            None,
            None,
            None,
            "included_historical",
            "synthesized_historical",
            bad_digest,
        );
        let result = propagate_integrity_notices(&[bad_snapshot], &[]);
        assert!(matches!(
            result,
            Err(LivingError::Contract(ContractError::Invariant(_)))
        ));
    }

    Ok(())
}

#[test]
fn rejects_unadjudicated_retraction_withdrawal_and_expression_of_concern()
-> Result<(), Box<dyn Error>> {
    let base_snapshot = snapshot(
        "rec-1",
        None,
        None,
        None,
        "included_historical",
        "synthesized_historical",
        format!("blake3:{}", hex64('7')),
    );

    for kind in [
        IntegrityNoticeKind::Retraction,
        IntegrityNoticeKind::Withdrawal,
        IntegrityNoticeKind::ExpressionOfConcern,
    ] {
        let bad_notice = notice("n-unadj", kind, vec!["rec-1"], vec![], vec![], false);
        let result =
            propagate_integrity_notices(std::slice::from_ref(&base_snapshot), &[bad_notice]);
        assert!(matches!(
            result,
            Err(LivingError::Contract(ContractError::Invariant(_)))
        ));
    }

    let ok_correction = notice(
        "n-corr",
        IntegrityNoticeKind::Correction,
        vec!["rec-1"],
        vec![],
        vec![],
        false,
    );
    let report = propagate_integrity_notices(&[base_snapshot], &[ok_correction])?;
    assert_eq!(report.propagated_records.len(), 1);
    assert!(!report.downstream_conclusions_mutated);

    Ok(())
}
