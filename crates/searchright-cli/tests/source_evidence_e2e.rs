//! CLI and archive integration for local retained source evidence.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use searchright::{
    RETAINED_SOURCE_EVIDENCE_VERSION, RetainedSourceEvidence, RetainedSourceExchange,
    connectors::{
        EuropePmcRequest, FixtureProvider, PROVIDER_PARSER_VERSION, parse_europe_pmc_page,
    },
    contracts::{
        CompiledStrategy, SearchDialect, SearchRequest, SourceReceipt,
        TLS_TRANSCRIPT_COMMITMENT_VERSION, TlsTranscriptCommitment, compute_response_merkle_root,
    },
    core::{ProviderRegistry, canonical_record_digest},
};
use serde_json::json;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _result = fs::remove_dir_all(&self.0);
    }
}

fn directory() -> TestResult<Directory> {
    let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path = std::env::temp_dir().join(format!(
        "searchright-source-e2e-{}-{unique}",
        std::process::id()
    ));
    fs::create_dir(&path)?;
    Ok(Directory(path))
}

fn fixture() -> TestResult<RetainedSourceEvidence> {
    let receipt: SourceReceipt = searchright::parse_yaml(include_str!(
        "../../../contracts/examples/source-receipt.yaml"
    ))?;
    let mut strategy: CompiledStrategy = searchright::parse_yaml(include_str!(
        "../../../contracts/examples/compiled-strategy.yaml"
    ))?;
    strategy.dialect = SearchDialect::EuropePmc;
    "synthetic".clone_into(&mut strategy.query);
    let mut original = SearchRequest {
        review_id: receipt.review_id,
        run_id: receipt.run_id,
        strategy,
        cursor: None,
        page_size: 1,
        policy: receipt.policy,
    };
    original.policy.min_interval_ms = 0;
    let payload = json!({
        "hitCount": 1,
        "resultList": {"result": [{
            "source": "MED", "id": "101", "title": "Synthetic source record"
        }]}
    });
    let response = serde_json::to_string(&payload)?;
    let request = EuropePmcRequest {
        query: original.strategy.query.clone(),
        page_size: 1,
        cursor_mark: None,
    }
    .canonical_retained_request()?;
    let commitment = TlsTranscriptCommitment {
        protocol_version: TLS_TRANSCRIPT_COMMITMENT_VERSION.to_owned(),
        server_name: "www.ebi.ac.uk".to_owned(),
        cipher_suite: "TLS_AES_128_GCM_SHA256".to_owned(),
        cert_chain_sha256: vec!["a".repeat(64)],
        // Independent known answer for this canonical synthetic request.
        request_commitment_sha256:
            "544f89c916316a3cf2a69c3cdf88e46fa01fe2ad7256138a1c150cabfd8372d8".to_owned(),
        response_merkle_root_sha256: compute_response_merkle_root(response.as_bytes()),
        timestamp_utc: "2026-12-16T00:00:00Z".to_owned(),
        notary_signature_hex: None,
        redacted_byte_ranges: Vec::new(),
    };
    let mut registry = ProviderRegistry::new();
    registry.register(Arc::new(
        FixtureProvider::new(
            "europe-pmc",
            "Synthetic Europe PMC",
            BTreeMap::from([(None, parse_europe_pmc_page(&payload)?)]),
        )
        .with_version(PROVIDER_PARSER_VERSION),
    ))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    let result = runtime.block_on(registry.execute(
        "europe-pmc",
        original.clone(),
        "Synthetic Europe PMC",
    ))?;
    Ok(RetainedSourceEvidence {
        schema_version: RETAINED_SOURCE_EVIDENCE_VERSION.to_owned(),
        original,
        receipt: result.receipt,
        records: result.records,
        exchanges: vec![RetainedSourceExchange {
            request,
            response,
            commitment,
        }],
    })
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cli_accepts_bound_evidence_and_rejects_a_rehashed_record_change() -> TestResult {
    let directory = directory()?;
    let path = directory.0.join("evidence.json");
    let mut evidence = fixture()?;
    fs::write(&path, serde_json::to_vec(&evidence)?)?;
    let accepted = Command::new(env!("CARGO_BIN_EXE_searchright"))
        .args(["report", "verify-source-evidence"])
        .arg(&path)
        .output()?;
    assert_success(&accepted);
    let result: serde_json::Value = serde_json::from_slice(&accepted.stdout)?;
    assert_eq!(result.get("transport_authenticated"), Some(&json!(false)));
    assert_eq!(result.get("records_verified"), Some(&json!(1)));
    evidence.records.first_mut().ok_or("missing record")?.title =
        "A different normalized record".to_owned();
    evidence.receipt.result_digest = canonical_record_digest(&evidence.records)?;
    fs::write(&path, serde_json::to_vec(&evidence)?)?;
    let rejected = Command::new(env!("CARGO_BIN_EXE_searchright"))
        .args(["report", "verify-source-evidence"])
        .arg(path)
        .output()?;
    assert_eq!(rejected.status.code(), Some(3));
    assert!(rejected.stdout.is_empty());
    Ok(())
}

fn python(script: &Path, arguments: &[&Path]) -> TestResult<Output> {
    Ok(Command::new("python")
        .arg(script)
        .args(arguments)
        .output()?)
}

#[test]
fn srpack_round_trip_runs_archive_and_native_derivation_checks() -> TestResult {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or("workspace root missing")?;
    let directory = directory()?;
    let evidence = fixture()?;
    let retained = directory.0.join("evidence.json");
    fs::write(&retained, serde_json::to_vec(&evidence)?)?;
    let plan = directory.0.join("plan.json");
    let bundle = directory.0.join("review.srpack");
    let mut plan_value = json!({
        "schema_version": "org.searchright.review-bundle-plan.v1",
        "bundle_id": "retained-source-test",
        "review_id": evidence.receipt.review_id,
        "source_epoch": 1_797_379_200,
        "entries": [{
            "source": "evidence.json",
            "path": "source/europe-pmc.json",
            "role": "source-evidence",
            "media_type": "application/json"
        }]
    });
    let packer = repository.join("scripts/review_bundle.py");
    let verifier = repository.join("scripts/verify_source_bundle.py");
    for expected_success in [true, false] {
        if !expected_success {
            *plan_value
                .get_mut("review_id")
                .ok_or("review identity missing")? = json!("different-review");
        }
        fs::write(&plan, serde_json::to_vec(&plan_value)?)?;
        let output = python(
            &packer,
            &[
                Path::new("pack"),
                Path::new("--plan"),
                &plan,
                Path::new("--output"),
                &bundle,
            ],
        )?;
        assert_success(&output);
        let checked = python(
            &verifier,
            &[
                &bundle,
                Path::new("--evidence-path"),
                Path::new("source/europe-pmc.json"),
                Path::new("--verifier"),
                Path::new(env!("CARGO_BIN_EXE_searchright")),
            ],
        )?;
        assert_eq!(
            checked.status.success(),
            expected_success,
            "unexpected verification result: {}",
            String::from_utf8_lossy(&checked.stdout)
        );
        let result: serde_json::Value = serde_json::from_slice(&checked.stdout)?;
        assert_eq!(
            result.get("status"),
            Some(&json!(if expected_success { "passed" } else { "failed" }))
        );
    }
    Ok(())
}
