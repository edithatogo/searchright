//! Integration tests for temporal source-observation waves and deterministic deltas.

use std::error::Error;

use searchright_contracts::{
    BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION, BibliographicRecord, RecordIdentifiers, RecordKind,
};
use searchright_living::{
    LivingError,
    observations::{
        RecordLifecycleState, SourceObservationEnvelope, TemporalDeltaEntry,
        TemporalObservationKind, TemporalWaveLedger,
    },
};

fn sample_record(id: &str, title: &str, year: Option<i32>) -> BibliographicRecord {
    BibliographicRecord {
        schema_version: BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION.to_owned(),
        record_id: id.to_owned(),
        source_receipt_id: format!("receipt-{id}"),
        native_id: id.to_owned(),
        kind: RecordKind::JournalArticle,
        identifiers: RecordIdentifiers::default(),
        title: title.to_owned(),
        abstract_text: Some(format!("Abstract for {title}")),
        authors: vec!["Author, A.".to_owned()],
        container_title: Some("Journal of Evidence Synthesis".to_owned()),
        publication_year: year,
        publication_date: year.map(|yr| format!("{yr}-05-01")),
        languages: vec!["eng".to_owned()],
        subjects: vec!["Systematic Review".to_owned()],
        urls: vec![format!("https://example.org/records/{id}")],
        provider_metadata: serde_json::Value::Null,
    }
}

fn active_envelope(
    observation_id: &str,
    record_id: &str,
    title: &str,
    published_year: Option<u16>,
    indexed_through_before: Option<u16>,
    prior_observation_id: Option<&str>,
    is_live_observation: bool,
) -> SourceObservationEnvelope {
    SourceObservationEnvelope {
        observation_id: observation_id.to_owned(),
        record_id: record_id.to_owned(),
        provider_id: "pubmed".to_owned(),
        run_id: "run-1".to_owned(),
        attempt_id: "attempt-1".to_owned(),
        observed_at: "2026-08-01T00:00:00Z".to_owned(),
        published_year,
        indexed_through_before,
        record: Some(sample_record(
            record_id,
            title,
            published_year.map(i32::from),
        )),
        prior_observation_id: prior_observation_id.map(str::to_owned),
        correction_note: None,
        is_explicit_withdrawal: false,
        is_authoritative_correction: false,
        is_live_observation,
    }
}

fn withdrawal_envelope(
    observation_id: &str,
    record_id: &str,
    prior_observation_id: Option<&str>,
    is_live_observation: bool,
) -> SourceObservationEnvelope {
    SourceObservationEnvelope {
        observation_id: observation_id.to_owned(),
        record_id: record_id.to_owned(),
        provider_id: "pubmed".to_owned(),
        run_id: "run-2".to_owned(),
        attempt_id: "attempt-1".to_owned(),
        observed_at: "2026-08-15T00:00:00Z".to_owned(),
        published_year: None,
        indexed_through_before: None,
        record: None,
        prior_observation_id: prior_observation_id.map(str::to_owned),
        correction_note: None,
        is_explicit_withdrawal: true,
        is_authoritative_correction: false,
        is_live_observation,
    }
}

fn correction_envelope(
    observation_id: &str,
    record_id: &str,
    title: &str,
    published_year: Option<u16>,
    prior_observation_id: Option<&str>,
    correction_note: &str,
    is_live_observation: bool,
) -> SourceObservationEnvelope {
    SourceObservationEnvelope {
        observation_id: observation_id.to_owned(),
        record_id: record_id.to_owned(),
        provider_id: "pubmed".to_owned(),
        run_id: "run-3".to_owned(),
        attempt_id: "attempt-1".to_owned(),
        observed_at: "2026-09-01T00:00:00Z".to_owned(),
        published_year,
        indexed_through_before: None,
        record: Some(sample_record(
            record_id,
            title,
            published_year.map(i32::from),
        )),
        prior_observation_id: prior_observation_id.map(str::to_owned),
        correction_note: Some(correction_note.to_owned()),
        is_explicit_withdrawal: false,
        is_authoritative_correction: true,
        is_live_observation,
    }
}

fn find_delta<'a>(
    deltas: &'a [TemporalDeltaEntry],
    record_id: &str,
) -> Result<&'a TemporalDeltaEntry, Box<dyn Error>> {
    deltas
        .iter()
        .find(|delta| delta.record_id == record_id)
        .ok_or_else(|| format!("missing delta for `{record_id}`").into())
}

#[test]
fn three_wave_fixture_covers_all_five_kinds_and_withdrawn_restoration() -> Result<(), Box<dyn Error>>
{
    let mut ledger = TemporalWaveLedger::new();
    assert!(ledger.last_wave_index().is_none());

    // Wave 1: initial new records, preserving both live=true and live=false faithfully.
    let wave1 = vec![
        active_envelope(
            "obs-w1-a",
            "rec-a",
            "Alpha v1",
            Some(2026),
            Some(2025),
            None,
            true,
        ),
        active_envelope("obs-w1-b", "rec-b", "Beta v1", Some(2026), None, None, true),
        active_envelope(
            "obs-w1-c",
            "rec-c",
            "Gamma v1",
            Some(2026),
            Some(2025),
            None,
            false,
        ),
    ];
    let receipt1 = ledger.apply_wave(1, &wave1)?;
    assert_eq!(receipt1.wave_index, 1);
    assert_eq!(receipt1.deltas.len(), 3);
    assert!(receipt1.corpus_state_digest.starts_with("blake3:"));
    assert_eq!(receipt1.corpus_state_digest.len(), 71);
    assert_eq!(
        find_delta(&receipt1.deltas, "rec-a")?.kind,
        TemporalObservationKind::New
    );
    assert!(find_delta(&receipt1.deltas, "rec-a")?.is_live_observation);
    assert_eq!(
        find_delta(&receipt1.deltas, "rec-b")?.kind,
        TemporalObservationKind::New
    );
    assert_eq!(
        find_delta(&receipt1.deltas, "rec-c")?.kind,
        TemporalObservationKind::New
    );
    assert!(!find_delta(&receipt1.deltas, "rec-c")?.is_live_observation);

    // Wave 2: Changed, Corrected, and Withdrawn.
    let wave2 = vec![
        active_envelope(
            "obs-w2-a",
            "rec-a",
            "Alpha v2 revised",
            Some(2026),
            Some(2026),
            Some("obs-w1-a"),
            true,
        ),
        correction_envelope(
            "obs-w2-b",
            "rec-b",
            "Beta v2 erratum",
            Some(2026),
            Some("obs-w1-b"),
            "publisher erratum corrected title",
            true,
        ),
        withdrawal_envelope("obs-w2-c", "rec-c", Some("obs-w1-c"), true),
    ];
    let receipt2 = ledger.apply_wave(2, &wave2)?;
    assert_eq!(receipt2.deltas.len(), 3);

    let delta_a2 = find_delta(&receipt2.deltas, "rec-a")?;
    assert_eq!(delta_a2.kind, TemporalObservationKind::Changed);
    assert_eq!(delta_a2.prior_observation_id.as_deref(), Some("obs-w1-a"));
    assert!(delta_a2.prior_digest.is_some());
    assert!(delta_a2.current_digest.is_some());
    assert_ne!(delta_a2.prior_digest, delta_a2.current_digest);

    let corrected_b = find_delta(&receipt2.deltas, "rec-b")?;
    assert_eq!(corrected_b.kind, TemporalObservationKind::Corrected);
    assert_eq!(corrected_b.note, "publisher erratum corrected title");

    let withdrawn_c = find_delta(&receipt2.deltas, "rec-c")?;
    assert_eq!(withdrawn_c.kind, TemporalObservationKind::Withdrawn);
    assert_eq!(
        withdrawn_c.prior_observation_id.as_deref(),
        Some("obs-w1-c")
    );
    assert!(withdrawn_c.prior_digest.is_some());
    assert!(withdrawn_c.current_digest.is_none());

    let state_c_after_w2 = ledger
        .records()
        .get("rec-c")
        .ok_or("rec-c missing after wave 2")?;
    assert_eq!(state_c_after_w2.lifecycle, RecordLifecycleState::Withdrawn);
    assert!(state_c_after_w2.latest_digest.is_none());
    assert_eq!(
        state_c_after_w2.observation_history,
        vec!["obs-w1-c".to_owned(), "obs-w2-c".to_owned()]
    );

    // Wave 3: DelayedIndex + authoritative restoration of withdrawn rec-c.
    let wave3 = vec![
        active_envelope(
            "obs-w3-d",
            "rec-d",
            "Delta backfilled",
            Some(2024),
            Some(2025),
            None,
            false,
        ),
        correction_envelope(
            "obs-w3-c",
            "rec-c",
            "Gamma reinstated",
            Some(2026),
            Some("obs-w2-c"),
            "publisher reinstated retracted article",
            true,
        ),
    ];
    let receipt3 = ledger.apply_wave(3, &wave3)?;
    assert_eq!(receipt3.deltas.len(), 2);

    let delayed_d_wave3 = find_delta(&receipt3.deltas, "rec-d")?;
    assert_eq!(delayed_d_wave3.kind, TemporalObservationKind::DelayedIndex);
    assert!(!delayed_d_wave3.is_live_observation);

    let restored_c_wave3 = find_delta(&receipt3.deltas, "rec-c")?;
    assert_eq!(restored_c_wave3.kind, TemporalObservationKind::Corrected);
    assert_eq!(
        restored_c_wave3.prior_observation_id.as_deref(),
        Some("obs-w2-c")
    );
    assert!(restored_c_wave3.prior_digest.is_none());
    assert!(restored_c_wave3.current_digest.is_some());

    let state_c_after_w3 = ledger
        .records()
        .get("rec-c")
        .ok_or("rec-c missing after wave 3")?;
    assert_eq!(state_c_after_w3.lifecycle, RecordLifecycleState::Active);
    assert_eq!(
        state_c_after_w3.last_kind,
        TemporalObservationKind::Corrected
    );
    assert!(state_c_after_w3.latest_digest.is_some());
    assert_eq!(
        state_c_after_w3.observation_history,
        vec![
            "obs-w1-c".to_owned(),
            "obs-w2-c".to_owned(),
            "obs-w3-c".to_owned()
        ]
    );

    assert_eq!(ledger.last_wave_index(), Some(3));
    assert_eq!(ledger.deltas().len(), 8);
    assert_eq!(ledger.seen_observations().len(), 8);
    assert_eq!(ledger.corpus_state_digest()?, receipt3.corpus_state_digest);
    Ok(())
}

#[test]
fn intra_wave_permutation_invariance() -> Result<(), Box<dyn Error>> {
    let mut ledger_forward = TemporalWaveLedger::new();
    let mut ledger_shuffled = TemporalWaveLedger::new();

    let baseline = vec![
        active_envelope("obs-01", "rec-1", "One", Some(2026), None, None, true),
        active_envelope("obs-02", "rec-2", "Two", Some(2026), None, None, true),
        active_envelope("obs-03", "rec-3", "Three", Some(2026), None, None, true),
    ];
    let baseline_rev: Vec<_> = baseline.iter().rev().cloned().collect();

    let r1_fwd = ledger_forward.apply_wave(1, &baseline)?;
    let r1_rev = ledger_shuffled.apply_wave(1, &baseline_rev)?;
    assert_eq!(r1_fwd, r1_rev);
    assert_eq!(ledger_forward, ledger_shuffled);

    let wave2_fwd = vec![
        active_envelope(
            "obs-04",
            "rec-1",
            "One updated",
            Some(2026),
            None,
            Some("obs-01"),
            true,
        ),
        withdrawal_envelope("obs-05", "rec-2", Some("obs-02"), true),
        correction_envelope(
            "obs-06",
            "rec-3",
            "Three corrected",
            Some(2026),
            Some("obs-03"),
            "title corrected",
            true,
        ),
        active_envelope(
            "obs-07",
            "rec-4",
            "Four delayed",
            Some(2023),
            Some(2023),
            None,
            false,
        ),
    ];
    let wave2_shuffled = vec![
        wave2_fwd.get(3).ok_or("missing index 3")?.clone(),
        wave2_fwd.get(1).ok_or("missing index 1")?.clone(),
        wave2_fwd.get(2).ok_or("missing index 2")?.clone(),
        wave2_fwd.first().ok_or("missing index 0")?.clone(),
    ];

    let r2_fwd = ledger_forward.apply_wave(2, &wave2_fwd)?;
    let r2_shuf = ledger_shuffled.apply_wave(2, &wave2_shuffled)?;
    assert_eq!(r2_fwd, r2_shuf);
    assert_eq!(r2_fwd.corpus_state_digest, r2_shuf.corpus_state_digest);
    assert_eq!(ledger_forward, ledger_shuffled);

    let ordered_ids: Vec<&str> = r2_fwd
        .deltas
        .iter()
        .map(|entry| entry.record_id.as_str())
        .collect();
    assert_eq!(ordered_ids, vec!["rec-1", "rec-2", "rec-3", "rec-4"]);
    Ok(())
}

#[test]
fn unchanged_active_reobservation_emits_zero_spurious_changed_deltas() -> Result<(), Box<dyn Error>>
{
    let mut ledger = TemporalWaveLedger::new();
    let wave1 = vec![active_envelope(
        "obs-1",
        "rec-1",
        "Stable Title",
        Some(2026),
        None,
        None,
        true,
    )];
    let receipt1 = ledger.apply_wave(1, &wave1)?;
    assert_eq!(receipt1.deltas.len(), 1);
    let initial_digest = ledger
        .records()
        .get("rec-1")
        .ok_or("missing rec-1")?
        .latest_digest
        .clone();

    let wave2 = vec![active_envelope(
        "obs-2",
        "rec-1",
        "Stable Title",
        Some(2026),
        None,
        Some("obs-1"),
        false,
    )];
    let receipt2 = ledger.apply_wave(2, &wave2)?;
    assert!(receipt2.deltas.is_empty());
    assert_eq!(ledger.deltas().len(), 1);
    assert!(ledger.seen_observations().contains("obs-2"));

    let state = ledger.records().get("rec-1").ok_or("missing rec-1")?;
    assert_eq!(state.lifecycle, RecordLifecycleState::Active);
    assert_eq!(state.last_kind, TemporalObservationKind::New);
    assert_eq!(state.latest_observation_id, "obs-2");
    assert_eq!(state.latest_digest, initial_digest);
    assert_eq!(
        state.observation_history,
        vec!["obs-1".to_owned(), "obs-2".to_owned()]
    );
    Ok(())
}

#[test]
fn non_destructive_tombstone_preserves_full_observation_history() -> Result<(), Box<dyn Error>> {
    let mut ledger = TemporalWaveLedger::new();
    ledger.apply_wave(
        1,
        &[active_envelope(
            "obs-1",
            "rec-1",
            "Title v1",
            Some(2026),
            None,
            None,
            true,
        )],
    )?;
    ledger.apply_wave(
        2,
        &[active_envelope(
            "obs-2",
            "rec-1",
            "Title v2",
            Some(2026),
            None,
            Some("obs-1"),
            true,
        )],
    )?;
    ledger.apply_wave(
        3,
        &[withdrawal_envelope("obs-3", "rec-1", Some("obs-2"), true)],
    )?;

    let withdrawn_state = ledger.records().get("rec-1").ok_or("missing rec-1")?;
    assert_eq!(withdrawn_state.lifecycle, RecordLifecycleState::Withdrawn);
    assert!(withdrawn_state.latest_digest.is_none());
    assert_eq!(
        withdrawn_state.last_kind,
        TemporalObservationKind::Withdrawn
    );
    assert_eq!(
        withdrawn_state.observation_history,
        vec!["obs-1".to_owned(), "obs-2".to_owned(), "obs-3".to_owned()]
    );

    // Re-appearing without explicit authoritative correction still restores Active as Changed.
    let restore_receipt = ledger.apply_wave(
        4,
        &[active_envelope(
            "obs-4",
            "rec-1",
            "Title v2",
            Some(2026),
            None,
            Some("obs-3"),
            true,
        )],
    )?;
    assert_eq!(
        find_delta(&restore_receipt.deltas, "rec-1")?.kind,
        TemporalObservationKind::Changed
    );
    let restored_state = ledger.records().get("rec-1").ok_or("missing rec-1")?;
    assert_eq!(restored_state.lifecycle, RecordLifecycleState::Active);
    assert_eq!(
        restored_state.observation_history,
        vec![
            "obs-1".to_owned(),
            "obs-2".to_owned(),
            "obs-3".to_owned(),
            "obs-4".to_owned()
        ]
    );
    Ok(())
}

#[test]
fn fail_closed_negative_cases_roll_back_atomically() -> Result<(), Box<dyn Error>> {
    let mut ledger = TemporalWaveLedger::new();
    ledger.apply_wave(
        1,
        &[active_envelope(
            "obs-1",
            "rec-1",
            "Title 1",
            Some(2026),
            None,
            None,
            true,
        )],
    )?;
    let baseline = ledger.clone();
    let baseline_digest = ledger.corpus_state_digest()?;

    // 1. Duplicate observation_id across waves.
    let dup_obs_across = ledger.apply_wave(
        2,
        &[active_envelope(
            "obs-1",
            "rec-2",
            "Title 2",
            Some(2026),
            None,
            None,
            true,
        )],
    );
    assert!(matches!(dup_obs_across, Err(LivingError::Contract(_))));
    assert_eq!(ledger, baseline);

    // 2. Duplicate observation_id within the same wave.
    let dup_obs_within = ledger.apply_wave(
        2,
        &[
            active_envelope("obs-2", "rec-2", "Title 2", Some(2026), None, None, true),
            active_envelope("obs-2", "rec-3", "Title 3", Some(2026), None, None, true),
        ],
    );
    assert!(matches!(dup_obs_within, Err(LivingError::Contract(_))));
    assert_eq!(ledger, baseline);

    // 3. Duplicate record_id within the same wave.
    let dup_rec_within = ledger.apply_wave(
        2,
        &[
            active_envelope("obs-2", "rec-2", "Title 2a", Some(2026), None, None, true),
            active_envelope("obs-3", "rec-2", "Title 2b", Some(2026), None, None, true),
        ],
    );
    assert!(matches!(dup_rec_within, Err(LivingError::Contract(_))));
    assert_eq!(ledger, baseline);

    // 4. Non-increasing wave_index (equal or smaller).
    let same_wave = ledger.apply_wave(
        1,
        &[active_envelope(
            "obs-2",
            "rec-2",
            "Title 2",
            Some(2026),
            None,
            None,
            true,
        )],
    );
    assert!(matches!(same_wave, Err(LivingError::Contract(_))));
    let earlier_wave = ledger.apply_wave(
        0,
        &[active_envelope(
            "obs-2",
            "rec-2",
            "Title 2",
            Some(2026),
            None,
            None,
            true,
        )],
    );
    assert!(matches!(earlier_wave, Err(LivingError::Contract(_))));
    assert_eq!(ledger, baseline);

    // 5. Withdrawing an unknown record.
    let withdraw_unknown = ledger.apply_wave(
        2,
        &[withdrawal_envelope("obs-2", "rec-unknown", None, true)],
    );
    assert!(matches!(withdraw_unknown, Err(LivingError::Contract(_))));
    assert_eq!(ledger, baseline);

    // 6. Mismatched prior_observation_id (on seen update, withdrawal, and unseen record).
    let mismatch_seen = ledger.apply_wave(
        2,
        &[active_envelope(
            "obs-2",
            "rec-1",
            "Title 1b",
            Some(2026),
            None,
            Some("obs-wrong"),
            true,
        )],
    );
    assert!(matches!(mismatch_seen, Err(LivingError::Contract(_))));

    let mismatch_withdraw = ledger.apply_wave(
        2,
        &[withdrawal_envelope(
            "obs-2",
            "rec-1",
            Some("obs-wrong"),
            true,
        )],
    );
    assert!(matches!(mismatch_withdraw, Err(LivingError::Contract(_))));

    let mismatch_unseen = ledger.apply_wave(
        2,
        &[active_envelope(
            "obs-2",
            "rec-unseen",
            "Title unseen",
            Some(2026),
            None,
            Some("obs-wrong"),
            true,
        )],
    );
    assert!(matches!(mismatch_unseen, Err(LivingError::Contract(_))));
    assert_eq!(ledger, baseline);

    // 7. Conflicting withdrawal + authoritative correction flags.
    let mut conflicting = withdrawal_envelope("obs-2", "rec-1", Some("obs-1"), true);
    conflicting.is_authoritative_correction = true;
    conflicting.correction_note = Some("invalid flag combo".to_owned());
    assert!(matches!(
        ledger.apply_wave(2, &[conflicting]),
        Err(LivingError::Contract(_))
    ));
    assert_eq!(ledger, baseline);

    // 8. Missing or blank correction_note when is_authoritative_correction is true.
    let mut missing_note = correction_envelope(
        "obs-2",
        "rec-1",
        "Title 1c",
        Some(2026),
        Some("obs-1"),
        "placeholder",
        true,
    );
    missing_note.correction_note = None;
    assert!(matches!(
        ledger.apply_wave(2, &[missing_note]),
        Err(LivingError::Contract(_))
    ));

    let blank_note = correction_envelope(
        "obs-2",
        "rec-1",
        "Title 1c",
        Some(2026),
        Some("obs-1"),
        "   \t ",
        true,
    );
    assert!(matches!(
        ledger.apply_wave(2, &[blank_note]),
        Err(LivingError::Contract(_))
    ));
    assert_eq!(ledger, baseline);

    // 9. Envelope record_id mismatch against inner BibliographicRecord.record_id.
    let mut rec_mismatch = active_envelope(
        "obs-2",
        "rec-1",
        "Title 1d",
        Some(2026),
        None,
        Some("obs-1"),
        true,
    );
    rec_mismatch.record = Some(sample_record("rec-other", "Title 1d", Some(2026)));
    assert!(matches!(
        ledger.apply_wave(2, &[rec_mismatch]),
        Err(LivingError::Contract(_))
    ));

    // 10. Non-withdrawal missing record, withdrawal carrying record, and control chars in IDs.
    let mut missing_rec =
        active_envelope("obs-2", "rec-2", "Title 2", Some(2026), None, None, true);
    missing_rec.record = None;
    assert!(matches!(
        ledger.apply_wave(2, &[missing_rec]),
        Err(LivingError::Contract(_))
    ));

    let mut withdrawal_with_rec = withdrawal_envelope("obs-2", "rec-1", Some("obs-1"), true);
    withdrawal_with_rec.record = Some(sample_record("rec-1", "Title 1", Some(2026)));
    assert!(matches!(
        ledger.apply_wave(2, &[withdrawal_with_rec]),
        Err(LivingError::Contract(_))
    ));

    let control_char_id =
        active_envelope("obs-\n2", "rec-2", "Title 2", Some(2026), None, None, true);
    assert!(matches!(
        ledger.apply_wave(2, &[control_char_id]),
        Err(LivingError::Contract(_))
    ));

    assert_eq!(ledger, baseline);
    assert_eq!(ledger.corpus_state_digest()?, baseline_digest);
    Ok(())
}
