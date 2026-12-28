//! Integration tests for Track 41.1 living-review identity separation and registry invariants.

use searchright_contracts::ContractError;
use searchright_living::{
    LivingError,
    identities::{
        ConfigurationProfileId, ContentRevisionId, ExecutionAttemptId, ExecutionRunId,
        LivingIdentityRegistry, LivingIdentityTuple, LogicalCorpusId, SourceObservationId,
    },
};

const BLAKE3_REV_A: &str =
    "blake3:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const BLAKE3_REV_B: &str =
    "blake3:fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
const SHA256_REV_C: &str =
    "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn sample_tuple(
    corpus: &str,
    revision: &str,
    observation: &str,
    run: &str,
    attempt: &str,
    profile: &str,
    is_live: bool,
) -> LivingIdentityTuple {
    LivingIdentityTuple {
        corpus_id: LogicalCorpusId(corpus.to_owned()),
        content_revision: ContentRevisionId(revision.to_owned()),
        observation_id: SourceObservationId(observation.to_owned()),
        run_id: ExecutionRunId(run.to_owned()),
        attempt_id: ExecutionAttemptId(attempt.to_owned()),
        profile_id: ConfigurationProfileId(profile.to_owned()),
        is_live_observation: is_live,
    }
}

fn assert_contract_invariant<T>(result: Result<T, LivingError>, context: &str) {
    assert!(
        matches!(
            result,
            Err(LivingError::Contract(ContractError::Invariant(_)))
        ),
        "expected ContractError::Invariant for {context}"
    );
}

#[test]
fn multi_run_attempt_profile_registration_idempotency_and_digest()
-> Result<(), Box<dyn std::error::Error>> {
    let mut registry = LivingIdentityRegistry::new();
    assert!(registry.is_empty());
    assert_eq!(registry.len(), 0);

    let t1 = sample_tuple(
        "corpus-cardio",
        BLAKE3_REV_A,
        "obs-001",
        "run-001",
        "attempt-001",
        "profile-strict",
        true,
    );
    let t2 = sample_tuple(
        "corpus-cardio",
        BLAKE3_REV_A,
        "obs-002",
        "run-001",
        "attempt-001",
        "profile-fast",
        false,
    );
    let t3 = sample_tuple(
        "corpus-cardio",
        BLAKE3_REV_B,
        "obs-003",
        "run-001",
        "attempt-002",
        "profile-strict",
        true,
    );
    let t4 = sample_tuple(
        "corpus-cardio",
        SHA256_REV_C,
        "obs-004",
        "run-002",
        "attempt-001",
        "profile-strict",
        true,
    );

    assert_eq!(t1.corpus_id.as_str(), "corpus-cardio");
    assert_eq!(t1.content_revision.as_str(), BLAKE3_REV_A);
    assert_eq!(t1.observation_id.as_str(), "obs-001");
    assert_eq!(t1.run_id.as_str(), "run-001");
    assert_eq!(t1.attempt_id.as_str(), "attempt-001");
    assert_eq!(t1.profile_id.as_str(), "profile-strict");

    registry.register(t1.clone())?;
    registry.register(t2.clone())?;
    registry.register(t3.clone())?;
    registry.register(t4.clone())?;

    assert!(!registry.is_empty());
    assert_eq!(registry.len(), 4);
    assert_eq!(registry.get_observation(&t1.observation_id), Some(&t1));
    assert_eq!(registry.get_observation(&t2.observation_id), Some(&t2));
    assert_eq!(registry.get_observation(&t3.observation_id), Some(&t3));
    assert_eq!(registry.get_observation(&t4.observation_id), Some(&t4));
    assert_eq!(
        registry.get_observation(&SourceObservationId("obs-missing".to_owned())),
        None
    );

    // Exact idempotent re-registration must succeed without inflating registry length.
    registry.register(t1.clone())?;
    registry.register(t4.clone())?;
    assert_eq!(registry.len(), 4);

    // Canonical digest is deterministic, prefixed with `blake3:`, and sensitive to every field.
    let d1_first = t1.canonical_digest()?;
    let d1_second = t1.canonical_digest()?;
    assert_eq!(d1_first, d1_second);
    let digest_hex = d1_first
        .strip_prefix("blake3:")
        .ok_or("canonical_digest must start with blake3:")?;
    assert_eq!(digest_hex.len(), 64);
    assert!(
        digest_hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    );

    let mut flipped_live = t1;
    flipped_live.is_live_observation = false;
    assert_ne!(d1_first, flipped_live.canonical_digest()?);
    assert_ne!(d1_first, t2.canonical_digest()?);
    assert_ne!(d1_first, t3.canonical_digest()?);
    assert_ne!(d1_first, t4.canonical_digest()?);

    Ok(())
}

#[test]
fn rejects_blank_and_control_char_identifiers() -> Result<(), Box<dyn std::error::Error>> {
    for bad in ["", "   ", "\t", "id\nnext", "id\rnext", "id\x00null"] {
        assert_contract_invariant(
            LogicalCorpusId(bad.to_owned()).validate(),
            "LogicalCorpusId invalid text",
        );
        assert_contract_invariant(
            ContentRevisionId(bad.to_owned()).validate(),
            "ContentRevisionId invalid text",
        );
        assert_contract_invariant(
            SourceObservationId(bad.to_owned()).validate(),
            "SourceObservationId invalid text",
        );
        assert_contract_invariant(
            ExecutionRunId(bad.to_owned()).validate(),
            "ExecutionRunId invalid text",
        );
        assert_contract_invariant(
            ExecutionAttemptId(bad.to_owned()).validate(),
            "ExecutionAttemptId invalid text",
        );
        assert_contract_invariant(
            ConfigurationProfileId(bad.to_owned()).validate(),
            "ConfigurationProfileId invalid text",
        );
    }

    let invalid_tuple = sample_tuple(
        "   ",
        BLAKE3_REV_A,
        "obs-001",
        "run-001",
        "attempt-001",
        "profile-strict",
        true,
    );
    assert_contract_invariant(invalid_tuple.validate(), "blank corpus in tuple");
    assert_contract_invariant(
        invalid_tuple.canonical_digest(),
        "canonical_digest must validate first",
    );

    Ok(())
}

#[test]
fn rejects_malformed_content_revision_ids() -> Result<(), Box<dyn std::error::Error>> {
    let valid_blake3 = ContentRevisionId(BLAKE3_REV_A.to_owned());
    let valid_sha256 = ContentRevisionId(SHA256_REV_C.to_owned());
    valid_blake3.validate()?;
    valid_sha256.validate()?;

    let malformed = [
        // Missing or wrong algorithm prefix
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "md5:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "blake2b:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "BLAKE3:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        // Uppercase hex characters
        "blake3:0123456789ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef",
        "sha256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        // Wrong length (empty, 63 chars, 65 chars)
        "blake3:",
        "blake3:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde",
        "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        // Non-hex character
        "blake3:g123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
    ];

    for candidate in malformed {
        assert_contract_invariant(
            ContentRevisionId(candidate.to_owned()).validate(),
            candidate,
        );
    }

    Ok(())
}

#[test]
fn rejects_conflated_identity_dimensions() -> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        // observation_id == run_id
        sample_tuple(
            "corpus-1",
            BLAKE3_REV_A,
            "shared-id",
            "shared-id",
            "attempt-1",
            "profile-1",
            true,
        ),
        // observation_id == corpus_id
        sample_tuple(
            "shared-id",
            BLAKE3_REV_A,
            "shared-id",
            "run-1",
            "attempt-1",
            "profile-1",
            true,
        ),
        // observation_id == attempt_id
        sample_tuple(
            "corpus-1",
            BLAKE3_REV_A,
            "shared-id",
            "run-1",
            "shared-id",
            "profile-1",
            true,
        ),
        // observation_id == profile_id
        sample_tuple(
            "corpus-1",
            BLAKE3_REV_A,
            "shared-id",
            "run-1",
            "attempt-1",
            "shared-id",
            true,
        ),
        // observation_id == content_revision
        sample_tuple(
            "corpus-1",
            BLAKE3_REV_A,
            BLAKE3_REV_A,
            "run-1",
            "attempt-1",
            "profile-1",
            true,
        ),
        // run_id == corpus_id
        sample_tuple(
            "shared-id",
            BLAKE3_REV_A,
            "obs-1",
            "shared-id",
            "attempt-1",
            "profile-1",
            true,
        ),
        // run_id == attempt_id
        sample_tuple(
            "corpus-1",
            BLAKE3_REV_A,
            "obs-1",
            "shared-id",
            "shared-id",
            "profile-1",
            true,
        ),
        // attempt_id == profile_id
        sample_tuple(
            "corpus-1",
            BLAKE3_REV_A,
            "obs-1",
            "run-1",
            "shared-id",
            "shared-id",
            true,
        ),
    ];

    let mut registry = LivingIdentityRegistry::new();
    for conflated in cases {
        assert_contract_invariant(conflated.validate(), "conflated identity dimensions");
        assert_contract_invariant(
            conflated.canonical_digest(),
            "conflated digest must fail closed",
        );
        assert_contract_invariant(
            registry.register(conflated),
            "register must reject conflated identity dimensions",
        );
    }
    assert!(registry.is_empty());

    Ok(())
}

#[test]
fn rejects_immutable_rebind_of_observation_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut registry = LivingIdentityRegistry::new();
    let original = sample_tuple(
        "corpus-1",
        BLAKE3_REV_A,
        "obs-immutable",
        "run-1",
        "attempt-1",
        "profile-1",
        true,
    );
    registry.register(original.clone())?;

    let mut changed_revision = original.clone();
    changed_revision.content_revision = ContentRevisionId(BLAKE3_REV_B.to_owned());

    let mut changed_run = original.clone();
    changed_run.run_id = ExecutionRunId("run-2".to_owned());

    let mut changed_attempt = original.clone();
    changed_attempt.attempt_id = ExecutionAttemptId("attempt-2".to_owned());

    let mut changed_profile = original.clone();
    changed_profile.profile_id = ConfigurationProfileId("profile-2".to_owned());

    let mut changed_corpus = original.clone();
    changed_corpus.corpus_id = LogicalCorpusId("corpus-2".to_owned());

    let mut flipped_live = original.clone();
    flipped_live.is_live_observation = false;

    for conflicting in [
        changed_revision,
        changed_run,
        changed_attempt,
        changed_profile,
        changed_corpus,
        flipped_live,
    ] {
        assert_contract_invariant(
            registry.register(conflicting),
            "immutable observation rebind",
        );
    }

    assert_eq!(registry.len(), 1);
    assert_eq!(
        registry.get_observation(&original.observation_id),
        Some(&original)
    );

    Ok(())
}

#[test]
fn rejects_distinct_content_revisions_for_same_attempt_slot()
-> Result<(), Box<dyn std::error::Error>> {
    let mut registry = LivingIdentityRegistry::new();
    let first = sample_tuple(
        "corpus-1",
        BLAKE3_REV_A,
        "obs-slot-1",
        "run-1",
        "attempt-1",
        "profile-1",
        true,
    );
    registry.register(first)?;

    let conflicting_revision = sample_tuple(
        "corpus-1",
        BLAKE3_REV_B,
        "obs-slot-2",
        "run-1",
        "attempt-1",
        "profile-1",
        true,
    );
    assert_contract_invariant(
        registry.register(conflicting_revision),
        "distinct content_revision for same (corpus_id, run_id, attempt_id)",
    );
    assert_eq!(registry.len(), 1);
    assert_eq!(
        registry.get_observation(&SourceObservationId("obs-slot-2".to_owned())),
        None
    );

    // Distinct attempt_id in the same run may carry a different content_revision.
    let next_attempt = sample_tuple(
        "corpus-1",
        BLAKE3_REV_B,
        "obs-slot-3",
        "run-1",
        "attempt-2",
        "profile-1",
        true,
    );
    registry.register(next_attempt)?;
    assert_eq!(registry.len(), 2);

    Ok(())
}

#[test]
fn serde_json_round_trip_preserves_tuple_and_registry() -> Result<(), Box<dyn std::error::Error>> {
    let tuple = sample_tuple(
        "corpus-serde",
        SHA256_REV_C,
        "obs-serde-1",
        "run-serde-1",
        "attempt-serde-1",
        "profile-serde-1",
        false,
    );
    let tuple_json = serde_json::to_string(&tuple)?;
    let decoded_tuple: LivingIdentityTuple = serde_json::from_str(&tuple_json)?;
    assert_eq!(decoded_tuple, tuple);
    assert_eq!(decoded_tuple.canonical_digest()?, tuple.canonical_digest()?);

    let mut registry = LivingIdentityRegistry::new();
    registry.register(tuple.clone())?;
    let second = sample_tuple(
        "corpus-serde",
        BLAKE3_REV_B,
        "obs-serde-2",
        "run-serde-2",
        "attempt-serde-1",
        "profile-serde-2",
        true,
    );
    registry.register(second.clone())?;

    let registry_json = serde_json::to_string(&registry)?;
    let mut decoded_registry: LivingIdentityRegistry = serde_json::from_str(&registry_json)?;
    assert_eq!(decoded_registry, registry);
    assert_eq!(decoded_registry.len(), 2);
    assert_eq!(
        decoded_registry.get_observation(&tuple.observation_id),
        Some(&tuple)
    );
    assert_eq!(
        decoded_registry.get_observation(&second.observation_id),
        Some(&second)
    );

    // Slot conflict invariant remains active after deserialization.
    let conflicting = sample_tuple(
        "corpus-serde",
        BLAKE3_REV_A,
        "obs-serde-3",
        "run-serde-1",
        "attempt-serde-1",
        "profile-serde-1",
        false,
    );
    assert_contract_invariant(
        decoded_registry.register(conflicting),
        "post-deserialization attempt-slot conflict",
    );
    assert_eq!(decoded_registry.len(), 2);

    Ok(())
}
