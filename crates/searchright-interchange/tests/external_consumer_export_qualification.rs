//! External consumer export qualification tests for Track 40 and Track 44.
//!
//! Always runs deterministic offline export, policy, and negative round-trip assertions.
//! When `SEARCHRIGHT_QUAL_OUT_DIR` is set, emits exact Rust-produced artifacts for
//! independent ingestion by pinned downstream tools (`ASReview`, `PyBibX`, `bibliometrix`,
//! `tobac`, and `voiage`).

use std::fs;
use std::path::PathBuf;

use searchright_contracts::{
    AffiliationSidecarEntry, CSL_CORPUS_SIDECARS_SCHEMA_VERSION, CitationEdgeSidecarEntry,
    CitationEdgeStatus, ConsumerCrosswalkRow, ConsumerReturnEventKind, CslConsumerReturnEvent,
    CslCorpusSidecars, DownstreamConsumerKind, FieldLossDisposition, IdentityReconciliationStatus,
    IdentitySidecarEntry, LineageSidecarEntry, RightsRedistributionStatus, RightsSidecarEntry,
    SourceRecordSidecarEntry,
};
use searchright_interchange::consumers::asreview::{
    ASREVIEW_CSV_PROFILE_VERSION, ASREVIEW_RIS_PROFILE_VERSION, export_asreview_csv,
    export_asreview_ris, import_asreview_labels_csv,
};
use searchright_interchange::consumers::bibliometrics::{
    BIBLIOMETRIX_PROFILE_VERSION, VOSVIEWER_PROFILE_VERSION, export_bibliometrix_csv,
    export_vosviewer_json,
};
use searchright_interchange::consumers::generic::{
    GENERIC_HANDOFF_CONTRACT_VERSION, GenericHandoffOptions, check_handoff_semver_compatible,
    export_generic_csl_handoff, verify_generic_csl_handoff,
};
use searchright_interchange::consumers::pybibx::{
    PYBIBX_NEUTRAL_PROFILE_VERSION, PybibxProfile, export_pybibx,
};
use searchright_interchange::consumers::tobac_voiage::{
    AnalyticsHandoffOptions, DownstreamAnalyticsTarget, TOBAC_VOIAGE_PROFILE_VERSION,
    export_tobac_voiage_handoff,
};
use searchright_interchange::consumers::{
    ConsumerExportPolicy, ConsumerInteropError, verify_consumer_return_event,
};
use searchright_interchange::csl_corpus::{CslBibliography, canonical_csl_bibliography};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn qualification_bibliography() -> Result<CslBibliography, Box<dyn std::error::Error>> {
    let bib = canonical_csl_bibliography(
        r#"[
            {
                "id": "study-002",
                "type": "paper-conference",
                "title": "Systematic screening benchmarks with reproducible stopping",
                "abstract": "We compare reproducible stopping criteria across synthetic systematic review datasets.",
                "author": [
                    {"family": "Chen", "given": "Wei"},
                    {"family": "Patel", "given": "Ananya"}
                ],
                "issued": {"date-parts": [[2025]]},
                "container-title": "Proceedings of Evidence Methods",
                "DOI": "10.1000/sr-qual-002",
                "PMID": "40000002",
                "URL": "https://example.org/sr-qual-002"
            },
            {
                "id": "study-001",
                "type": "article-journal",
                "title": "Canonical bibliographic exchange for living evidence synthesis",
                "abstract": "Deterministic CSL-JSON interchange preserves identifiers, rights sidecars, and citation edges.",
                "author": [
                    {"family": "Lovelace", "given": "Ada"},
                    {"literal": "Open Evidence Consortium"}
                ],
                "issued": {"date-parts": [[2024]]},
                "container-title": "Journal of Evidence Synthesis",
                "DOI": "10.1000/sr-qual-001",
                "PMID": "40000001",
                "URL": "https://example.org/sr-qual-001",
                "publisher": "Neutral Press"
            },
            {
                "id": "study-003",
                "type": "article-journal",
                "title": "Provenance-preserving value of information handoffs",
                "abstract": "Neutral handoff payloads avoid fabricating effect sizes or risk-of-bias scores.",
                "author": [
                    {"family": "Okafor", "given": "Ngozi"}
                ],
                "issued": {"date-parts": [[2026]]},
                "container-title": "Journal of Decision Analytics",
                "DOI": "10.1000/sr-qual-003",
                "PMID": "40000003",
                "URL": "https://example.org/sr-qual-003"
            }
        ]"#,
    )?;
    Ok(bib)
}

fn qualification_sidecars(bib: &CslBibliography) -> CslCorpusSidecars {
    CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-external-qual-001".to_owned(),
        bibliography_revision: bib.revision.clone(),
        canonical_write_permitted: false,
        rights: vec![
            RightsSidecarEntry {
                csl_id: "study-001".to_owned(),
                source_observation_id: "obs-qual-001".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "public-qual".to_owned(),
                full_text_retained: false,
                policy_note: Some("Permitted synthetic qualification record.".to_owned()),
            },
            RightsSidecarEntry {
                csl_id: "study-002".to_owned(),
                source_observation_id: "obs-qual-002".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC0-1.0".to_owned()),
                access_partition: "public-qual".to_owned(),
                full_text_retained: false,
                policy_note: None,
            },
            RightsSidecarEntry {
                csl_id: "study-003".to_owned(),
                source_observation_id: "obs-qual-003".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "public-qual".to_owned(),
                full_text_retained: false,
                policy_note: None,
            },
        ],
        lineage: vec![
            LineageSidecarEntry {
                csl_id: "study-001".to_owned(),
                field_path: "/title".to_owned(),
                source_observation_id: "obs-qual-001".to_owned(),
                run_id: "run-qual-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "synthetic".to_owned(),
                captured_at: "2026-12-28T00:00:00Z".to_owned(),
                transform_note: None,
            },
            LineageSidecarEntry {
                csl_id: "study-002".to_owned(),
                field_path: "/title".to_owned(),
                source_observation_id: "obs-qual-002".to_owned(),
                run_id: "run-qual-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "synthetic".to_owned(),
                captured_at: "2026-12-28T00:00:00Z".to_owned(),
                transform_note: None,
            },
            LineageSidecarEntry {
                csl_id: "study-003".to_owned(),
                field_path: "/title".to_owned(),
                source_observation_id: "obs-qual-003".to_owned(),
                run_id: "run-qual-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "synthetic".to_owned(),
                captured_at: "2026-12-28T00:00:00Z".to_owned(),
                transform_note: None,
            },
        ],
        source_records: vec![
            SourceRecordSidecarEntry {
                csl_id: "study-001".to_owned(),
                source_observation_id: "obs-qual-001".to_owned(),
                source_receipt_id: "rcpt-qual-001".to_owned(),
                provider_id: "synthetic".to_owned(),
                native_id: "nat-qual-001".to_owned(),
                raw_payload_digest:
                    "sha256:1111111111111111111111111111111111111111111111111111111111111111"
                        .to_owned(),
                media_type: "application/json".to_owned(),
                is_live_observation: false,
            },
            SourceRecordSidecarEntry {
                csl_id: "study-002".to_owned(),
                source_observation_id: "obs-qual-002".to_owned(),
                source_receipt_id: "rcpt-qual-002".to_owned(),
                provider_id: "synthetic".to_owned(),
                native_id: "nat-qual-002".to_owned(),
                raw_payload_digest:
                    "sha256:2222222222222222222222222222222222222222222222222222222222222222"
                        .to_owned(),
                media_type: "application/json".to_owned(),
                is_live_observation: false,
            },
            SourceRecordSidecarEntry {
                csl_id: "study-003".to_owned(),
                source_observation_id: "obs-qual-003".to_owned(),
                source_receipt_id: "rcpt-qual-003".to_owned(),
                provider_id: "synthetic".to_owned(),
                native_id: "nat-qual-003".to_owned(),
                raw_payload_digest:
                    "sha256:3333333333333333333333333333333333333333333333333333333333333333"
                        .to_owned(),
                media_type: "application/json".to_owned(),
                is_live_observation: false,
            },
        ],
        citation_edges: vec![
            CitationEdgeSidecarEntry {
                citing_csl_id: "study-002".to_owned(),
                cited_csl_id: Some("study-001".to_owned()),
                cited_external_id: None,
                source_observation_id: "obs-qual-002".to_owned(),
                status: CitationEdgeStatus::Observed,
            },
            CitationEdgeSidecarEntry {
                citing_csl_id: "study-003".to_owned(),
                cited_csl_id: Some("study-001".to_owned()),
                cited_external_id: None,
                source_observation_id: "obs-qual-003".to_owned(),
                status: CitationEdgeStatus::Observed,
            },
            CitationEdgeSidecarEntry {
                citing_csl_id: "study-003".to_owned(),
                cited_csl_id: None,
                cited_external_id: Some("doi:10.1000/external-anchor".to_owned()),
                source_observation_id: "obs-qual-003".to_owned(),
                status: CitationEdgeStatus::Observed,
            },
        ],
        affiliations: vec![
            AffiliationSidecarEntry {
                csl_id: "study-001".to_owned(),
                author_index: 0,
                author_surface: "Lovelace, Ada".to_owned(),
                institution_name: "Institute of Systematic Methods".to_owned(),
                ror_id: Some("https://ror.org/000000001".to_owned()),
                orcid: None,
                country_code: Some("AU".to_owned()),
                source_observation_id: "obs-qual-001".to_owned(),
            },
            AffiliationSidecarEntry {
                csl_id: "study-002".to_owned(),
                author_index: 0,
                author_surface: "Chen, Wei".to_owned(),
                institution_name: "Centre for Reproducible Synthesis".to_owned(),
                ror_id: Some("https://ror.org/000000002".to_owned()),
                orcid: None,
                country_code: Some("GB".to_owned()),
                source_observation_id: "obs-qual-002".to_owned(),
            },
        ],
        identities: vec![
            IdentitySidecarEntry {
                csl_id: "study-001".to_owned(),
                source_system: "synthetic".to_owned(),
                external_id: "nat-qual-001".to_owned(),
                reconciliation_owner: "searchright_local".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            },
            IdentitySidecarEntry {
                csl_id: "study-002".to_owned(),
                source_system: "synthetic".to_owned(),
                external_id: "nat-qual-002".to_owned(),
                reconciliation_owner: "searchright_local".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            },
            IdentitySidecarEntry {
                csl_id: "study-003".to_owned(),
                source_system: "synthetic".to_owned(),
                external_id: "nat-qual-003".to_owned(),
                reconciliation_owner: "searchright_local".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            },
        ],
    }
}

#[test]
fn external_consumer_exports_qualify_and_reject_tampering() -> TestResult {
    let bib = qualification_bibliography()?;
    let sidecars = qualification_sidecars(&bib);
    let policy = ConsumerExportPolicy::default();

    // 1. ASReview CSV & RIS + label return round-trip + negative checks
    let asreview_csv = export_asreview_csv(&bib, &sidecars, policy)?;
    let asreview_ris = export_asreview_ris(&bib, &sidecars, policy)?;
    assert_eq!(
        asreview_csv.report.consumer,
        DownstreamConsumerKind::Asreview
    );
    assert_eq!(
        asreview_csv.report.profile_version,
        ASREVIEW_CSV_PROFILE_VERSION
    );
    assert_eq!(
        asreview_ris.report.profile_version,
        ASREVIEW_RIS_PROFILE_VERSION
    );
    assert!(!asreview_csv.report.canonical_write_permitted);
    assert_eq!(asreview_csv.report.crosswalk.len(), 3);

    let labels_csv =
        "record_id,included\nasreview-000001,1\nasreview-000002,0\nasreview-000003,1\n";
    let returned = import_asreview_labels_csv(
        labels_csv,
        &bib,
        &sidecars,
        &asreview_csv.report.crosswalk,
        "asreview-qual",
        "qual-runner",
        "2026-12-28T01:00:00Z",
    )?;
    assert_eq!(returned.len(), 3);
    let first_event = returned.first().ok_or("expected first return event")?;
    assert_eq!(
        first_event.kind,
        ConsumerReturnEventKind::ScreeningLabelProposal
    );
    assert!(!first_event.canonical_write_permitted);
    verify_consumer_return_event(first_event, &bib, &sidecars, &asreview_csv.report.crosswalk)?;

    // Negative: unknown consumer ID fails closed
    let bad_labels = "record_id,included\nasreview-999999,1\n";
    let unknown_err = import_asreview_labels_csv(
        bad_labels,
        &bib,
        &sidecars,
        &asreview_csv.report.crosswalk,
        "asreview-qual",
        "qual-runner",
        "2026-12-28T01:00:00Z",
    );
    assert!(matches!(
        unknown_err,
        Err(ConsumerInteropError::CrosswalkMismatch)
    ));

    // Negative: tampered revision on return event fails closed
    let mut tampered_event: CslConsumerReturnEvent = first_event.clone();
    tampered_event.bibliography_revision =
        "blake3:0000000000000000000000000000000000000000000000000000000000000000".to_owned();
    assert!(
        verify_consumer_return_event(
            &tampered_event,
            &bib,
            &sidecars,
            &asreview_csv.report.crosswalk
        )
        .is_err()
    );

    // Negative: tampered crosswalk row fails closed
    let mut bad_crosswalk: Vec<ConsumerCrosswalkRow> = asreview_csv.report.crosswalk.clone();
    let first_row = bad_crosswalk
        .get_mut(0)
        .ok_or("expected first crosswalk row")?;
    first_row.csl_id = "nonexistent-id".to_owned();
    assert!(
        import_asreview_labels_csv(
            labels_csv,
            &bib,
            &sidecars,
            &bad_crosswalk,
            "asreview-qual",
            "qual-runner",
            "2026-12-28T01:00:00Z",
        )
        .is_err()
    );

    // 2. pybibx neutral export + refuse impersonation
    let pybibx = export_pybibx(&bib, &sidecars, PybibxProfile::NeutralJson, policy)?;
    assert_eq!(
        pybibx.report.profile_version,
        PYBIBX_NEUTRAL_PROFILE_VERSION
    );
    let pybibx_json: Value = serde_json::from_str(&pybibx.payload)?;
    assert_eq!(
        pybibx_json.get("source_origin").and_then(Value::as_str),
        Some("searchright_neutral_csl")
    );
    for refused in [
        PybibxProfile::ImpersonateScopus,
        PybibxProfile::ImpersonateWos,
        PybibxProfile::ImpersonateOpenAlex,
    ] {
        assert!(matches!(
            export_pybibx(&bib, &sidecars, refused, policy),
            Err(ConsumerInteropError::UnsupportedProfile(_))
        ));
    }

    // 3. bibliometrix CSV & VOSviewer JSON
    let bibliometrix = export_bibliometrix_csv(&bib, &sidecars, policy)?;
    assert_eq!(
        bibliometrix.report.profile_version,
        BIBLIOMETRIX_PROFILE_VERSION
    );
    assert!(
        bibliometrix
            .report
            .losses
            .iter()
            .any(|loss| loss.disposition == FieldLossDisposition::MissingExplicit)
    );
    let vosviewer = export_vosviewer_json(&bib, &sidecars, policy)?;
    assert_eq!(vosviewer.report.profile_version, VOSVIEWER_PROFILE_VERSION);
    let vos_json: Value = serde_json::from_str(&vosviewer.payload)?;
    assert_eq!(
        vos_json
            .pointer("/network/items")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(3)
    );
    assert_eq!(
        vos_json
            .pointer("/network/links")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(2)
    );

    // 4. tobac / voiage neutral handoff + refuse invented analytics
    let tobac_handoff = export_tobac_voiage_handoff(
        &bib,
        &sidecars,
        DownstreamAnalyticsTarget::Tobac,
        AnalyticsHandoffOptions {
            export_policy: policy,
            request_effect_estimation: false,
            request_risk_of_bias_scoring: false,
            request_voi_calculation: false,
        },
    )?;
    assert_eq!(
        tobac_handoff.report.profile_version,
        TOBAC_VOIAGE_PROFILE_VERSION
    );
    let tobac_val: Value = serde_json::from_str(&tobac_handoff.payload)?;
    assert_eq!(
        tobac_val
            .get("invented_effect_or_rob_calculation")
            .and_then(Value::as_bool),
        Some(false)
    );
    assert_eq!(
        tobac_val
            .get("voi_calculation_performed")
            .and_then(Value::as_bool),
        Some(false)
    );
    let voiage_handoff = export_tobac_voiage_handoff(
        &bib,
        &sidecars,
        DownstreamAnalyticsTarget::Voiage,
        AnalyticsHandoffOptions::default(),
    )?;
    assert!(
        export_tobac_voiage_handoff(
            &bib,
            &sidecars,
            DownstreamAnalyticsTarget::Voiage,
            AnalyticsHandoffOptions {
                export_policy: policy,
                request_effect_estimation: true,
                request_risk_of_bias_scoring: false,
                request_voi_calculation: false,
            },
        )
        .is_err()
    );

    // 5. generic CSL handoff + SemVer compatibility + tamper verification
    let generic_opts = GenericHandoffOptions {
        export_policy: policy,
        ..GenericHandoffOptions::default()
    };
    let generic = export_generic_csl_handoff(&bib, &sidecars, &generic_opts)?;
    assert_eq!(
        generic.manifest.contract_version,
        GENERIC_HANDOFF_CONTRACT_VERSION
    );
    verify_generic_csl_handoff(&generic, "1.0.0")?;
    assert!(check_handoff_semver_compatible("1.0.0", "1.2.0").is_ok());
    assert!(check_handoff_semver_compatible("1.0.0", "2.0.0").is_err());
    let mut tampered_generic = generic.clone();
    tampered_generic.manifest.corpus_id = "corpus-tampered-999".to_owned();
    assert!(verify_generic_csl_handoff(&tampered_generic, "1.0.0").is_err());

    // Optionally emit exact exported bytes for real downstream consumer qualification.
    if let Some(out_dir) = std::env::var_os("SEARCHRIGHT_QUAL_OUT_DIR") {
        let dir = PathBuf::from(out_dir);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("asreview.csv"), &asreview_csv.payload)?;
        fs::write(dir.join("asreview.ris"), &asreview_ris.payload)?;
        fs::write(dir.join("asreview_labels.csv"), labels_csv)?;
        fs::write(
            dir.join("asreview_crosswalk.json"),
            serde_json::to_string_pretty(&asreview_csv.report.crosswalk)?,
        )?;
        fs::write(dir.join("pybibx.json"), &pybibx.payload)?;
        fs::write(dir.join("bibliometrix.csv"), &bibliometrix.payload)?;
        fs::write(dir.join("vosviewer.json"), &vosviewer.payload)?;
        fs::write(dir.join("tobac_handoff.json"), &tobac_handoff.payload)?;
        fs::write(dir.join("voiage_handoff.json"), &voiage_handoff.payload)?;
        fs::write(
            dir.join("generic_handoff.json"),
            serde_json::to_string_pretty(&generic)?,
        )?;
        let summary = json!({
            "corpus_id": sidecars.corpus_id,
            "bibliography_revision": bib.revision,
            "record_count": bib.references.len(),
            "artifacts": {
                "asreview_csv": asreview_csv.payload_digest,
                "asreview_ris": asreview_ris.payload_digest,
                "pybibx_json": pybibx.payload_digest,
                "bibliometrix_csv": bibliometrix.payload_digest,
                "vosviewer_json": vosviewer.payload_digest,
                "tobac_handoff_json": tobac_handoff.payload_digest,
                "voiage_handoff_json": voiage_handoff.payload_digest,
                "generic_handoff_manifest_digest": generic.manifest.manifest_digest,
            },
            "loss_counts": {
                "asreview_csv": asreview_csv.report.losses.len(),
                "asreview_ris": asreview_ris.report.losses.len(),
                "pybibx": pybibx.report.losses.len(),
                "bibliometrix": bibliometrix.report.losses.len(),
                "vosviewer": vosviewer.report.losses.len(),
                "tobac": tobac_handoff.report.losses.len(),
                "voiage": voiage_handoff.report.losses.len(),
                "generic": generic.report.losses.len(),
            }
        });
        fs::write(
            dir.join("corpus_summary.json"),
            serde_json::to_string_pretty(&summary)?,
        )?;
    }

    Ok(())
}
