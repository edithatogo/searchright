//! Integration tests for non-canonical `Covidence` and `Rayyan` screening-decision imports.

use searchright_contracts::{
    CSL_CORPUS_SIDECARS_SCHEMA_VERSION, CslCorpusSidecars, RightsRedistributionStatus,
    RightsSidecarEntry,
};
use searchright_interchange::consumers::ConsumerInteropError;
use searchright_interchange::consumers::screening_tools::{
    ExternalScreeningTool, ScreeningVerdict, import_covidence_decisions_csv,
    import_rayyan_decisions_csv,
};
use searchright_interchange::csl_corpus::{CslBibliography, canonical_csl_bibliography};

fn sample_corpus() -> Result<(CslBibliography, CslCorpusSidecars), ConsumerInteropError> {
    let bib = canonical_csl_bibliography(
        r#"[
            {
                "id": "csl-1",
                "type": "article-journal",
                "title": "Alpha intervention trial",
                "DOI": "10.1000/alpha",
                "issued": {"date-parts": [[2024]]}
            },
            {
                "id": "csl-2",
                "type": "article-journal",
                "title": "Beta cohort study",
                "DOI": "10.1000/beta",
                "issued": {"date-parts": [[2023]]}
            },
            {
                "id": "csl-3",
                "type": "article-journal",
                "title": "Gamma protocol paper",
                "issued": {"date-parts": [[2025]]}
            }
        ]"#,
    )?;

    let sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-screen-1".to_owned(),
        bibliography_revision: bib.revision.clone(),
        canonical_write_permitted: false,
        rights: vec![
            RightsSidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_observation_id: "obs-1".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "open".to_owned(),
                full_text_retained: false,
                policy_note: None,
            },
            RightsSidecarEntry {
                csl_id: "csl-2".to_owned(),
                source_observation_id: "obs-2".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "open".to_owned(),
                full_text_retained: false,
                policy_note: None,
            },
            RightsSidecarEntry {
                csl_id: "csl-3".to_owned(),
                source_observation_id: "obs-3".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "open".to_owned(),
                full_text_retained: false,
                policy_note: None,
            },
        ],
        lineage: Vec::new(),
        source_records: Vec::new(),
        citation_edges: Vec::new(),
        affiliations: Vec::new(),
        identities: Vec::new(),
    };

    Ok((bib, sidecars))
}

#[test]
fn covidence_import_matches_doi_title_and_tallies_prisma_reasons()
-> Result<(), ConsumerInteropError> {
    let (bib, sidecars) = sample_corpus()?;
    let csv = "\
Covidence #,DOI,Title,Status,Exclusion Reason,Tags,Notes
#101,https://doi.org/10.1000/ALPHA,Ignored alt title,Include,,rct;priority,Good fit
#102,,Beta cohort study,Exclude,Wrong intervention,out-of-scope,
#103,,Gamma protocol paper,Maybe,,,Need full text
#104,10.9999/unmatched,Unmatched study,Exclude,,off-topic,
";

    let report = import_covidence_decisions_csv(csv, &bib, &sidecars)?;
    let report_repeat = import_covidence_decisions_csv(csv, &bib, &sidecars)?;

    assert_eq!(report.tool, ExternalScreeningTool::Covidence);
    assert!(!report.canonical_write_permitted);
    assert!(report.human_confirmation_required);
    assert_eq!(report.payload_digest, report_repeat.payload_digest);
    assert!(report.payload_digest.starts_with("blake3:"));
    assert_eq!(report.total_rows, 4);
    assert_eq!(report.matched_csl_records, 3);
    assert_eq!(report.unmatched_rows, 1);
    assert_eq!(report.included_count, 1);
    assert_eq!(report.excluded_count, 2);
    assert_eq!(report.maybe_count, 1);
    assert_eq!(report.conflict_count, 0);
    assert_eq!(report.unlabeled_count, 0);

    assert_eq!(
        report.exclusion_reason_tallies.get("Wrong intervention"),
        Some(&1)
    );
    assert_eq!(report.exclusion_reason_tallies.get("Unspecified"), Some(&1));

    assert_eq!(
        report.rows.first().and_then(|r| r.csl_id.as_deref()),
        Some("csl-1")
    );
    assert_eq!(
        report.rows.get(1).and_then(|r| r.csl_id.as_deref()),
        Some("csl-2")
    );
    assert_eq!(
        report.rows.get(2).and_then(|r| r.csl_id.as_deref()),
        Some("csl-3")
    );
    assert_eq!(report.rows.get(3).and_then(|r| r.csl_id.as_deref()), None);
    assert_eq!(
        report.rows.first().map(|r| r.labels.clone()),
        Some(vec!["rct".to_owned(), "priority".to_owned()])
    );
    Ok(())
}

#[test]
fn rayyan_import_parses_notes_metadata_and_flags_conflicts() -> Result<(), ConsumerInteropError> {
    let (bib, sidecars) = sample_corpus()?;
    let csv = "\
key,doi,title,notes
ray-1,10.1000/alpha,Alpha intervention trial,\"RAYYAN-INCLUSION: {\"\"alice\"\"=>\"\"Included\"\", \"\"bob\"\"=>\"\"Included\"\"} | RAYYAN-LABELS: primary,clinical\"
ray-2,10.1000/beta,Beta cohort study,\"RAYYAN-INCLUSION: {\"\"alice\"\"=>\"\"Excluded\"\"} | RAYYAN-EXCLUSION-REASONS: Wrong population | RAYYAN-LABELS: excluded-ta\"
ray-3,,Gamma protocol paper,\"RAYYAN-INCLUSION: {\"\"alice\"\"=>\"\"Included\"\", \"\"bob\"\"=>\"\"Excluded\"\"}\"
";

    let report = import_rayyan_decisions_csv(csv, &bib, &sidecars)?;

    assert_eq!(report.tool, ExternalScreeningTool::Rayyan);
    assert!(!report.canonical_write_permitted);
    assert!(report.human_confirmation_required);
    assert_eq!(report.total_rows, 3);
    assert_eq!(report.matched_csl_records, 3);
    assert_eq!(report.included_count, 1);
    assert_eq!(report.excluded_count, 1);
    assert_eq!(report.conflict_count, 1);
    assert_eq!(
        report.exclusion_reason_tallies.get("Wrong population"),
        Some(&1)
    );
    assert_eq!(
        report.rows.first().map(|r| r.verdict),
        Some(ScreeningVerdict::Included)
    );
    assert_eq!(
        report.rows.first().map(|r| r.labels.clone()),
        Some(vec!["primary".to_owned(), "clinical".to_owned()])
    );
    assert_eq!(
        report.rows.get(2).map(|r| r.verdict),
        Some(ScreeningVerdict::Conflict)
    );
    Ok(())
}

#[test]
fn rejects_conflicting_rows_and_malformed_inputs() -> Result<(), ConsumerInteropError> {
    let (bib, sidecars) = sample_corpus()?;

    let conflict_csv = "\
csl_id,Status
csl-1,Include
csl-1,Exclude
";
    assert!(matches!(
        import_covidence_decisions_csv(conflict_csv, &bib, &sidecars),
        Err(ConsumerInteropError::ConflictingConsumerLabel)
    ));

    let bad_status_csv = "\
csl_id,Status
csl-1,UnknownDecision
";
    assert!(matches!(
        import_covidence_decisions_csv(bad_status_csv, &bib, &sidecars),
        Err(ConsumerInteropError::MalformedConsumerInput(_))
    ));

    assert!(matches!(
        import_rayyan_decisions_csv("", &bib, &sidecars),
        Err(ConsumerInteropError::MalformedConsumerInput(_))
    ));

    Ok(())
}
