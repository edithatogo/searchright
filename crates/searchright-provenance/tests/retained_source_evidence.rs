//! Local evidence consistency is not TLS or notary authentication.

use evidence_search_core::{canonical_record_digest, source_request_digest};
use searchright_contracts::{
    BibliographicRecord, SearchRequest, SourceReceipt, TLS_TRANSCRIPT_COMMITMENT_VERSION,
    TlsTranscriptCommitment, compute_response_merkle_root,
};
use searchright_provenance::verify_retained_source_evidence;

#[test]
fn retained_source_evidence_checks_receipt_inputs_and_provider()
-> Result<(), Box<dyn std::error::Error>> {
    let mut receipt: SourceReceipt = noyalib::from_str(include_str!(
        "../../../contracts/examples/source-receipt.yaml"
    ))?;
    receipt.provider_id = "pubmed".to_owned();
    let original = SearchRequest {
        review_id: receipt.review_id.clone(),
        run_id: receipt.run_id.clone(),
        strategy: noyalib::from_str(include_str!(
            "../../../contracts/examples/compiled-strategy.yaml"
        ))?,
        cursor: None,
        page_size: 10,
        policy: receipt.policy.clone(),
    };
    let record: BibliographicRecord = noyalib::from_str(include_str!(
        "../../../contracts/examples/bibliographic-record.yaml"
    ))?;
    let records = vec![record];
    let version = receipt.provider_version.clone();
    receipt.query_hash = source_request_digest("pubmed", &version, &original)?;
    receipt.result_digest = canonical_record_digest(&records)?;
    let request = b"GET /search?term=example HTTP/1.1\r\nAuthorization: Bearer ***\r\n\r\n";
    let mask = request
        .windows(3)
        .position(|part| part == b"***")
        .ok_or("missing synthetic mask")?;
    let commitment = TlsTranscriptCommitment {
        protocol_version: TLS_TRANSCRIPT_COMMITMENT_VERSION.to_owned(),
        server_name: "eutils.ncbi.nlm.nih.gov".to_owned(),
        cipher_suite: "TLS_AES_128_GCM_SHA256".to_owned(),
        cert_chain_sha256: vec!["a".repeat(64)],
        request_commitment_sha256:
            "c92bc0416b3cca7cbc2b0ec82b27c70c757282d42841b2b490d739b4eaefb048".to_owned(),
        response_merkle_root_sha256: compute_response_merkle_root(b"abc"),
        timestamp_utc: "2026-12-16T00:00:00Z".to_owned(),
        notary_signature_hex: None,
        redacted_byte_ranges: vec![(mask, mask + 3)],
    };
    let retained = [(request.as_slice(), b"abc".as_slice())];
    verify_retained_source_evidence(
        &receipt,
        &original,
        "pubmed",
        &version,
        &records,
        std::slice::from_ref(&commitment),
        &retained,
    )?;
    let mut wrong = commitment;
    wrong.server_name = "www.ebi.ac.uk".to_owned();
    assert!(
        verify_retained_source_evidence(
            &receipt,
            &original,
            "pubmed",
            &version,
            &records,
            &[wrong],
            &retained,
        )
        .is_err()
    );
    Ok(())
}
