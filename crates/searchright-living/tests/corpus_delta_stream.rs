//! Integration tests for Track 44.2 deterministic full and delta corpus streams
//! with typed change notices and full-replay parity verification.

use std::error::Error;

use searchright_contracts::ContractError;
use searchright_living::LivingError;
use searchright_living::corpus_delta::{
    CORPUS_STREAM_CONTRACT_VERSION, CorpusChangeNotice, CorpusChangeOp, CorpusItemSnapshot,
    VersionedCorpusDelta, VersionedCorpusSnapshot, apply_corpus_delta, build_full_corpus_snapshot,
    emit_corpus_delta, verify_corpus_delta_replay_parity,
};
use serde_json::{Map, Value, json};

fn tamper_hex_char(digest: &str) -> Result<String, Box<dyn Error>> {
    let prefix = "blake3:";
    let hex = digest
        .strip_prefix(prefix)
        .ok_or("expected blake3: prefix on digest")?;
    let mut chars = hex.chars();
    let first = chars.next().ok_or("empty hex digest")?;
    let flipped = if first == '0' { '1' } else { '0' };
    let mut out = String::from(prefix);
    out.push(flipped);
    out.extend(chars);
    Ok(out)
}

#[test]
fn multi_epoch_full_replay_matches_delta_parity_and_retract_preserves_payload()
-> Result<(), Box<dyn Error>> {
    let corpus_id = "living-corpus-alpha";

    // Epoch 0: initial empty corpus.
    let epoch_zero = build_full_corpus_snapshot(corpus_id, 0, &[])?;
    assert_eq!(epoch_zero.contract_version, CORPUS_STREAM_CONTRACT_VERSION);
    assert_eq!(epoch_zero.epoch, 0);
    assert!(epoch_zero.items.is_empty());

    // Epoch 1: insert three items via Upsert.
    let trial_item_v1 = CorpusItemSnapshot::new(
        "csl-101",
        json!({
            "id": "csl-101",
            "title": "Baseline trial report",
            "issued": { "date-parts": [[2024, 3, 15]] },
            "authors": ["Alice", "Bob"]
        }),
    )?;
    let cohort_item_v1 = CorpusItemSnapshot::new(
        "csl-102",
        json!({
            "id": "csl-102",
            "title": "Secondary cohort study",
            "issued": { "date-parts": [[2024, 7, 1]] }
        }),
    )?;
    let pilot_item_v1 = CorpusItemSnapshot::new(
        "csl-103",
        json!({
            "id": "csl-103",
            "title": "Preliminary pilot note",
            "issued": { "date-parts": [[2025, 1, 10]] }
        }),
    )?;

    let epoch_one = build_full_corpus_snapshot(
        corpus_id,
        1,
        &[
            trial_item_v1.clone(),
            cohort_item_v1.clone(),
            pilot_item_v1.clone(),
        ],
    )?;
    let delta_one = emit_corpus_delta(
        &epoch_zero,
        &epoch_one,
        vec![
            CorpusChangeNotice {
                sequence: 1,
                op: CorpusChangeOp::Upsert,
                csl_id: "csl-101".to_owned(),
                prior_digest: None,
                after_digest: Some(trial_item_v1.content_digest.clone()),
                payload: Some(trial_item_v1.payload.clone()),
                reason: "initial indexing wave".to_owned(),
                source_observation_id: "obs-1".to_owned(),
            },
            CorpusChangeNotice {
                sequence: 2,
                op: CorpusChangeOp::Upsert,
                csl_id: "csl-102".to_owned(),
                prior_digest: None,
                after_digest: Some(cohort_item_v1.content_digest.clone()),
                payload: Some(cohort_item_v1.payload.clone()),
                reason: "initial indexing wave".to_owned(),
                source_observation_id: "obs-2".to_owned(),
            },
            CorpusChangeNotice {
                sequence: 3,
                op: CorpusChangeOp::Upsert,
                csl_id: "csl-103".to_owned(),
                prior_digest: None,
                after_digest: Some(pilot_item_v1.content_digest.clone()),
                payload: Some(pilot_item_v1.payload.clone()),
                reason: "initial indexing wave".to_owned(),
                source_observation_id: "obs-3".to_owned(),
            },
        ],
    )?;

    // Epoch 2: Correct csl-101, non-destructively Retract csl-102, Delete csl-103.
    let mut trial_item_v2 = CorpusItemSnapshot::new(
        "csl-101",
        json!({
            "id": "csl-101",
            "title": "Baseline trial report (erratum applied)",
            "issued": { "date-parts": [[2024, 3, 15]] },
            "authors": ["Alice", "Bob", "Carol"]
        }),
    )?;
    trial_item_v2.correction_note = Some("author list erratum".to_owned());

    let mut cohort_retracted = cohort_item_v1.clone();
    cohort_retracted.retracted = true;
    cohort_retracted.retraction_reason = Some("publisher retraction notice 2025-02".to_owned());

    let epoch_two = build_full_corpus_snapshot(
        corpus_id,
        2,
        &[trial_item_v2.clone(), cohort_retracted.clone()],
    )?;
    let delta_two = emit_corpus_delta(
        &epoch_one,
        &epoch_two,
        vec![
            CorpusChangeNotice {
                sequence: 1,
                op: CorpusChangeOp::Correct,
                csl_id: "csl-101".to_owned(),
                prior_digest: Some(trial_item_v1.content_digest),
                after_digest: Some(trial_item_v2.content_digest.clone()),
                payload: Some(trial_item_v2.payload.clone()),
                reason: "author list erratum".to_owned(),
                source_observation_id: "obs-4".to_owned(),
            },
            CorpusChangeNotice {
                sequence: 2,
                op: CorpusChangeOp::Retract,
                csl_id: "csl-102".to_owned(),
                prior_digest: Some(cohort_item_v1.content_digest.clone()),
                after_digest: Some(cohort_item_v1.content_digest.clone()),
                payload: None,
                reason: "publisher retraction notice 2025-02".to_owned(),
                source_observation_id: "obs-5".to_owned(),
            },
            CorpusChangeNotice {
                sequence: 3,
                op: CorpusChangeOp::Delete,
                csl_id: "csl-103".to_owned(),
                prior_digest: Some(pilot_item_v1.content_digest),
                after_digest: None,
                payload: None,
                reason: "duplicate stub removed".to_owned(),
                source_observation_id: "obs-6".to_owned(),
            },
        ],
    )?;

    // Verify Retract preserved cohort_item_v1 payload and digest non-destructively.
    let applied_two = apply_corpus_delta(&epoch_one, &delta_two)?;
    let retracted_entry = applied_two
        .items
        .get("csl-102")
        .ok_or("retracted item csl-102 must remain present in snapshot")?;
    assert!(retracted_entry.retracted);
    assert_eq!(
        retracted_entry.retraction_reason.as_deref(),
        Some("publisher retraction notice 2025-02")
    );
    assert_eq!(retracted_entry.payload, cohort_item_v1.payload);
    assert_eq!(
        retracted_entry.content_digest,
        cohort_item_v1.content_digest
    );

    // Epoch 3: Upsert new csl-104, Upsert existing csl-101 cleanly, and Correct retracted csl-102.
    let meta_item_v1 = CorpusItemSnapshot::new(
        "csl-104",
        json!({
            "id": "csl-104",
            "title": "Follow-up meta-analysis",
            "year": 2026
        }),
    )?;
    let trial_item_v3 = CorpusItemSnapshot::new(
        "csl-101",
        json!({
            "id": "csl-101",
            "title": "Baseline trial report (reindexed clean)",
            "issued": { "date-parts": [[2024, 3, 15]] },
            "authors": ["Alice", "Bob", "Carol"]
        }),
    )?;
    let mut cohort_retracted_corrected = CorpusItemSnapshot::new(
        "csl-102",
        json!({
            "id": "csl-102",
            "title": "Secondary cohort study [RETRACTED]",
            "issued": { "date-parts": [[2024, 7, 1]] }
        }),
    )?;
    cohort_retracted_corrected.retracted = true;
    cohort_retracted_corrected.retraction_reason =
        Some("publisher retraction notice 2025-02".to_owned());
    cohort_retracted_corrected.correction_note = Some("append retraction title marker".to_owned());

    let epoch_three = build_full_corpus_snapshot(
        corpus_id,
        3,
        &[
            trial_item_v3.clone(),
            cohort_retracted_corrected.clone(),
            meta_item_v1.clone(),
        ],
    )?;
    let delta_three = emit_corpus_delta(
        &epoch_two,
        &epoch_three,
        vec![
            CorpusChangeNotice {
                sequence: 1,
                op: CorpusChangeOp::Upsert,
                csl_id: "csl-104".to_owned(),
                prior_digest: None,
                after_digest: Some(meta_item_v1.content_digest.clone()),
                payload: Some(meta_item_v1.payload),
                reason: "new wave discovery".to_owned(),
                source_observation_id: "obs-7".to_owned(),
            },
            CorpusChangeNotice {
                sequence: 2,
                op: CorpusChangeOp::Upsert,
                csl_id: "csl-101".to_owned(),
                prior_digest: Some(trial_item_v2.content_digest),
                after_digest: Some(trial_item_v3.content_digest.clone()),
                payload: Some(trial_item_v3.payload),
                reason: "clean reindex of corrected record".to_owned(),
                source_observation_id: "obs-8".to_owned(),
            },
            CorpusChangeNotice {
                sequence: 3,
                op: CorpusChangeOp::Correct,
                csl_id: "csl-102".to_owned(),
                prior_digest: Some(cohort_retracted.content_digest),
                after_digest: Some(cohort_retracted_corrected.content_digest.clone()),
                payload: Some(cohort_retracted_corrected.payload),
                reason: "append retraction title marker".to_owned(),
                source_observation_id: "obs-9".to_owned(),
            },
        ],
    )?;

    verify_corpus_delta_replay_parity(
        &epoch_zero,
        &[delta_one.clone(), delta_two, delta_three],
        &epoch_three,
    )?;

    // Serde round-trip preservation and deny_unknown_fields check.
    let serialized_delta = serde_json::to_string(&delta_one)?;
    let roundtripped_delta: VersionedCorpusDelta = serde_json::from_str(&serialized_delta)?;
    assert_eq!(roundtripped_delta, delta_one);

    let serialized_snapshot = serde_json::to_string(&epoch_three)?;
    let roundtripped_snapshot: VersionedCorpusSnapshot =
        serde_json::from_str(&serialized_snapshot)?;
    assert_eq!(roundtripped_snapshot, epoch_three);

    assert!(
        serde_json::from_str::<VersionedCorpusSnapshot>(
            r#"{"contract_version":"1.0.0","corpus_id":"c","epoch":0,"items":{},"snapshot_digest":"x","unexpected":1}"#
        )
        .is_err()
    );

    Ok(())
}

#[test]
fn input_slice_and_json_key_ordering_are_digest_invariant() -> Result<(), Box<dyn Error>> {
    let mut nested_first = Map::new();
    nested_first.insert("z_key".to_owned(), json!(1));
    nested_first.insert("a_key".to_owned(), json!(2));

    let mut object_first = Map::new();
    object_first.insert("meta".to_owned(), Value::Object(nested_first));
    object_first.insert("alpha".to_owned(), json!("value"));

    let mut nested_second = Map::new();
    nested_second.insert("a_key".to_owned(), json!(2));
    nested_second.insert("z_key".to_owned(), json!(1));

    let mut object_second = Map::new();
    object_second.insert("alpha".to_owned(), json!("value"));
    object_second.insert("meta".to_owned(), Value::Object(nested_second));

    let first_variant = CorpusItemSnapshot::new("csl-1", Value::Object(object_first))?;
    let second_variant = CorpusItemSnapshot::new("csl-1", Value::Object(object_second.clone()))?;
    assert_eq!(first_variant.content_digest, second_variant.content_digest);
    assert_eq!(first_variant.payload, second_variant.payload);

    let trailing_item = CorpusItemSnapshot::new("csl-2", json!({"title": "Second"}))?;

    let snap_order_one = build_full_corpus_snapshot(
        "corpus-order",
        1,
        &[first_variant.clone(), trailing_item.clone()],
    )?;
    let snap_order_two =
        build_full_corpus_snapshot("corpus-order", 1, &[trailing_item, second_variant])?;
    assert_eq!(
        snap_order_one.snapshot_digest,
        snap_order_two.snapshot_digest
    );

    let base_empty = build_full_corpus_snapshot("corpus-order", 0, &[])?;
    let snap_single =
        build_full_corpus_snapshot("corpus-order", 1, std::slice::from_ref(&first_variant))?;

    let mut unsorted_nested = Map::new();
    unsorted_nested.insert("z_key".to_owned(), json!(1));
    unsorted_nested.insert("a_key".to_owned(), json!(2));
    let mut unsorted_outer = Map::new();
    unsorted_outer.insert("meta".to_owned(), Value::Object(unsorted_nested));
    unsorted_outer.insert("alpha".to_owned(), json!("value"));

    let delta_unsorted = emit_corpus_delta(
        &base_empty,
        &snap_single,
        vec![CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-1".to_owned(),
            prior_digest: None,
            after_digest: Some(first_variant.content_digest.clone()),
            payload: Some(Value::Object(unsorted_outer)),
            reason: "insert".to_owned(),
            source_observation_id: "obs-order-1".to_owned(),
        }],
    )?;
    let delta_sorted = emit_corpus_delta(
        &base_empty,
        &snap_single,
        vec![CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-1".to_owned(),
            prior_digest: None,
            after_digest: Some(first_variant.content_digest),
            payload: Some(Value::Object(object_second)),
            reason: "insert".to_owned(),
            source_observation_id: "obs-order-1".to_owned(),
        }],
    )?;

    assert_eq!(delta_unsorted.delta_digest, delta_sorted.delta_digest);
    Ok(())
}

#[test]
fn rejects_duplicate_csl_id_and_invalid_item_metadata() -> Result<(), Box<dyn Error>> {
    let item = CorpusItemSnapshot::new("csl-dup", json!({"title": "Item"}))?;
    let dup_err = build_full_corpus_snapshot("corpus-dup", 0, &[item.clone(), item]);
    assert!(matches!(
        dup_err,
        Err(LivingError::DuplicateRecord(id)) if id == "csl-dup"
    ));

    let blank_item = CorpusItemSnapshot::new("   ", json!({}));
    assert!(matches!(
        blank_item,
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    let mut bad_digest_item = CorpusItemSnapshot::new("csl-bad", json!({"title": "Ok"}))?;
    bad_digest_item.content_digest = tamper_hex_char(&bad_digest_item.content_digest)?;
    assert!(matches!(
        build_full_corpus_snapshot("corpus-bad", 0, &[bad_digest_item]),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    Ok(())
}

#[test]
fn rejects_wrong_base_snapshot_digest_and_non_contiguous_sequence() -> Result<(), Box<dyn Error>> {
    let base = build_full_corpus_snapshot("corpus-seq", 0, &[])?;
    let item = CorpusItemSnapshot::new("csl-1", json!({"title": "New"}))?;
    let target = build_full_corpus_snapshot("corpus-seq", 1, std::slice::from_ref(&item))?;

    // Non-contiguous sequence numbers fail in emit_corpus_delta.
    let bad_seq_emit = emit_corpus_delta(
        &base,
        &target,
        vec![CorpusChangeNotice {
            sequence: 2,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-1".to_owned(),
            prior_digest: None,
            after_digest: Some(item.content_digest.clone()),
            payload: Some(item.payload.clone()),
            reason: "insert".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        }],
    );
    assert!(matches!(
        bad_seq_emit,
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    let valid_delta = emit_corpus_delta(
        &base,
        &target,
        vec![CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-1".to_owned(),
            prior_digest: None,
            after_digest: Some(item.content_digest),
            payload: Some(item.payload),
            reason: "insert".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        }],
    )?;

    // Wrong base_snapshot_digest fails in apply_corpus_delta.
    let other_item = CorpusItemSnapshot::new("csl-other", json!({"title": "Other"}))?;
    let wrong_base = build_full_corpus_snapshot("corpus-seq", 0, &[other_item])?;
    assert!(matches!(
        apply_corpus_delta(&wrong_base, &valid_delta),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    Ok(())
}

#[test]
fn rejects_semver_major_mismatch_and_one_byte_tampers() -> Result<(), Box<dyn Error>> {
    let base = build_full_corpus_snapshot("corpus-tamper", 0, &[])?;
    let item = CorpusItemSnapshot::new("csl-1", json!({"title": "Original"}))?;
    let target = build_full_corpus_snapshot("corpus-tamper", 1, std::slice::from_ref(&item))?;

    let valid_delta = emit_corpus_delta(
        &base,
        &target,
        vec![CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-1".to_owned(),
            prior_digest: None,
            after_digest: Some(item.content_digest),
            payload: Some(item.payload),
            reason: "insert".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        }],
    )?;

    // SemVer major mismatch (2.0.0 vs 1.0.0).
    let mut major_mismatch_delta = valid_delta.clone();
    major_mismatch_delta.contract_version = "2.0.0".to_owned();
    assert!(matches!(
        apply_corpus_delta(&base, &major_mismatch_delta),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // Zero-major SemVer mismatch (0.1.0 vs 1.0.0).
    let mut zero_major_delta = valid_delta.clone();
    zero_major_delta.contract_version = "0.1.0".to_owned();
    assert!(matches!(
        apply_corpus_delta(&base, &zero_major_delta),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // Malformed SemVer string.
    let mut malformed_semver_delta = valid_delta.clone();
    malformed_semver_delta.contract_version = "1.0".to_owned();
    assert!(matches!(
        apply_corpus_delta(&base, &malformed_semver_delta),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // 1-byte tamper on delta_digest.
    let mut tampered_digest_delta = valid_delta.clone();
    tampered_digest_delta.delta_digest = tamper_hex_char(&tampered_digest_delta.delta_digest)?;
    assert!(matches!(
        apply_corpus_delta(&base, &tampered_digest_delta),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // 1-byte tamper on notice payload without updating delta_digest.
    let mut tampered_payload_delta = valid_delta.clone();
    if let Some(first_notice) = tampered_payload_delta.notices.get_mut(0) {
        first_notice.payload = Some(json!({"title": "OriginaX"}));
    }
    assert!(matches!(
        apply_corpus_delta(&base, &tampered_payload_delta),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // Verify replay parity also rejects tampered final target.
    let mut tampered_target = target;
    tampered_target.snapshot_digest = tamper_hex_char(&tampered_target.snapshot_digest)?;
    assert!(matches!(
        verify_corpus_delta_replay_parity(&base, &[valid_delta], &tampered_target),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    Ok(())
}

#[test]
fn precondition_failures_and_delta_mismatch_matrix() -> Result<(), Box<dyn Error>> {
    let item_a = CorpusItemSnapshot::new("csl-a", json!({"id": "csl-a", "title": "Alpha"}))?;
    let item_a_v2 = CorpusItemSnapshot::new("csl-a", json!({"id": "csl-a", "title": "Alpha v2"}))?;
    let item_b = CorpusItemSnapshot::new("csl-b", json!({"id": "csl-b", "title": "Beta"}))?;

    let base = build_full_corpus_snapshot("corpus-precond", 0, std::slice::from_ref(&item_a))?;
    let target_a_v2 =
        build_full_corpus_snapshot("corpus-precond", 1, std::slice::from_ref(&item_a_v2))?;
    let target_other_corpus =
        build_full_corpus_snapshot("corpus-other", 1, std::slice::from_ref(&item_a_v2))?;
    let target_epoch_two =
        build_full_corpus_snapshot("corpus-precond", 2, std::slice::from_ref(&item_a_v2))?;
    let target_empty = build_full_corpus_snapshot("corpus-precond", 1, &[])?;

    // emit_corpus_delta structural mismatches.
    assert!(emit_corpus_delta(&base, &target_other_corpus, vec![]).is_err());
    assert!(emit_corpus_delta(&base, &target_epoch_two, vec![]).is_err());

    // Snapshot item map-key mismatch and invalid metadata.
    let mut bad_key_snapshot = base.clone();
    bad_key_snapshot
        .items
        .insert("wrong-key".to_owned(), item_a.clone());
    assert!(verify_corpus_delta_replay_parity(&bad_key_snapshot, &[], &base).is_err());

    let mut blank_retraction = item_a.clone();
    blank_retraction.retraction_reason = Some("   ".to_owned());
    assert!(build_full_corpus_snapshot("corpus-precond", 0, &[blank_retraction]).is_err());

    let mut blank_correction = item_a.clone();
    blank_correction.correction_note = Some("   ".to_owned());
    assert!(build_full_corpus_snapshot("corpus-precond", 0, &[blank_correction]).is_err());

    // Notice precondition matrix (all rejected via emit_corpus_delta).
    let bad_notices = vec![
        // Upsert missing payload / missing after_digest / wrong after_digest / wrong prior_digest
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-b".to_owned(),
            prior_digest: None,
            after_digest: Some(item_b.content_digest.clone()),
            payload: None,
            reason: "missing payload".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-b".to_owned(),
            prior_digest: None,
            after_digest: None,
            payload: Some(item_b.payload.clone()),
            reason: "missing after_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-b".to_owned(),
            prior_digest: None,
            after_digest: Some(tamper_hex_char(&item_b.content_digest)?),
            payload: Some(item_b.payload.clone()),
            reason: "wrong after_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-b".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: Some(item_b.content_digest.clone()),
            payload: Some(item_b.payload.clone()),
            reason: "new item with prior_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Upsert,
            csl_id: "csl-a".to_owned(),
            prior_digest: None,
            after_digest: Some(item_a_v2.content_digest.clone()),
            payload: Some(item_a_v2.payload.clone()),
            reason: "existing item missing prior_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        // Correct missing payload / missing after_digest / wrong after_digest / missing target / wrong prior_digest
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Correct,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: Some(item_a_v2.content_digest.clone()),
            payload: None,
            reason: "missing payload".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Correct,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: None,
            payload: Some(item_a_v2.payload.clone()),
            reason: "missing after_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Correct,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: Some(tamper_hex_char(&item_a_v2.content_digest)?),
            payload: Some(item_a_v2.payload.clone()),
            reason: "wrong after_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Correct,
            csl_id: "csl-missing".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: Some(item_a_v2.content_digest.clone()),
            payload: Some(item_a_v2.payload.clone()),
            reason: "missing target".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Correct,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(tamper_hex_char(&item_a.content_digest)?),
            after_digest: Some(item_a_v2.content_digest.clone()),
            payload: Some(item_a_v2.payload.clone()),
            reason: "wrong prior_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        // Retract payload=Some / missing target / wrong prior_digest / wrong after_digest
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Retract,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: None,
            payload: Some(item_a.payload.clone()),
            reason: "unexpected payload".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Retract,
            csl_id: "csl-missing".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: None,
            payload: None,
            reason: "missing target".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Retract,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(tamper_hex_char(&item_a.content_digest)?),
            after_digest: None,
            payload: None,
            reason: "wrong prior_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Retract,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: Some(tamper_hex_char(&item_a.content_digest)?),
            payload: None,
            reason: "wrong after_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        // Delete payload=Some / after_digest=Some / missing target / wrong prior_digest
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Delete,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: None,
            payload: Some(item_a.payload.clone()),
            reason: "unexpected payload".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Delete,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: Some(item_a.content_digest.clone()),
            payload: None,
            reason: "unexpected after_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Delete,
            csl_id: "csl-missing".to_owned(),
            prior_digest: Some(item_a.content_digest.clone()),
            after_digest: None,
            payload: None,
            reason: "missing target".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
        CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Delete,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(tamper_hex_char(&item_a.content_digest)?),
            after_digest: None,
            payload: None,
            reason: "wrong prior_digest".to_owned(),
            source_observation_id: "obs-1".to_owned(),
        },
    ];
    for bad in bad_notices {
        assert!(matches!(
            emit_corpus_delta(&base, &target_a_v2, vec![bad]),
            Err(LivingError::Contract(ContractError::Invariant(_)))
        ));
    }

    // apply_corpus_delta mismatches against another valid snapshot.
    let valid_delete = emit_corpus_delta(
        &base,
        &target_empty,
        vec![CorpusChangeNotice {
            sequence: 1,
            op: CorpusChangeOp::Delete,
            csl_id: "csl-a".to_owned(),
            prior_digest: Some(item_a.content_digest),
            after_digest: None,
            payload: None,
            reason: "remove alpha".to_owned(),
            source_observation_id: "obs-del".to_owned(),
        }],
    )?;
    let wrong_corpus_base =
        build_full_corpus_snapshot("corpus-different", 0, std::slice::from_ref(&item_b))?;
    let wrong_epoch_base =
        build_full_corpus_snapshot("corpus-precond", 5, std::slice::from_ref(&item_b))?;
    assert!(apply_corpus_delta(&wrong_corpus_base, &valid_delete).is_err());
    assert!(apply_corpus_delta(&wrong_epoch_base, &valid_delete).is_err());

    // verify_corpus_delta_replay_parity mismatches on corpus_id, epoch, and digest.
    assert!(verify_corpus_delta_replay_parity(&base, &[], &target_other_corpus).is_err());
    assert!(verify_corpus_delta_replay_parity(&base, &[], &target_epoch_two).is_err());
    assert!(verify_corpus_delta_replay_parity(&base, &[], &target_a_v2).is_err());

    Ok(())
}
