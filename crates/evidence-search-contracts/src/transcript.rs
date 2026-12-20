//! Candidate transcript commitments for retained-byte integrity.
//!
//! A digest supplied by the executing host does not prove that a server sent
//! the bytes. This module does not verify certificate chains or notary
//! signatures, capture credentials, or change any persisted receipt schema.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{ContractError, Validate, require_schema_version, require_text};

/// Candidate local commitment protocol, separate from a notary proof format.
pub const TLS_TRANSCRIPT_COMMITMENT_VERSION: &str = "org.searchright.tls-transcript-commitment.v1";

/// Candidate commitment metadata and redacted transcript byte bindings.
///
/// This is not a validated `TLSNotary` proof. The certificate digests,
/// timestamp and optional signature are untrusted metadata until a separate
/// verifier establishes a trusted identity, transcript and proof binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TlsTranscriptCommitment {
    /// Exact commitment protocol version.
    pub protocol_version: String,
    /// Claimed DNS server name, not a verified TLS identity.
    pub server_name: String,
    /// Claimed TLS cipher suite.
    pub cipher_suite: String,
    /// Claimed SHA-256 certificate chain digests in chain order.
    pub cert_chain_sha256: Vec<String>,
    /// SHA-256 of the exact retained, policy-redacted request bytes.
    pub request_commitment_sha256: String,
    /// Domain-separated SHA-256 Merkle root of the retained response body.
    pub response_merkle_root_sha256: String,
    /// Claimed observation timestamp; independent time evidence is separate.
    pub timestamp_utc: String,
    /// Optional compact signature bytes in hex; syntax is not verification.
    pub notary_signature_hex: Option<String>,
    /// Sorted, non-overlapping half-open byte ranges masked with asterisks.
    pub redacted_byte_ranges: Vec<(usize, usize)>,
}

fn lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn hash_parts(parts: &[&[u8]]) -> [u8; 32] {
    let mut digest = Sha256::new();
    for part in parts {
        digest.update(part);
    }
    digest.finalize().into()
}

fn hex_digest(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Compute a deterministic, length-bound Merkle commitment for 4 `KiB` chunks.
///
/// Leaves hash tag 0 followed by chunk bytes. Parents hash tag 1 followed by
/// left and right child digests; an unpaired node is promoted. Empty input
/// has one empty leaf. The final root hashes tag 2, the big-endian u64 byte
/// length, and the tree root. This distinguishes leaves, nodes, and lengths.
#[must_use]
pub fn compute_response_merkle_root(body: &[u8]) -> String {
    let mut nodes: Vec<_> = body
        .chunks(4096)
        .map(|chunk| hash_parts(&[&[0], chunk]))
        .collect();
    if nodes.is_empty() {
        nodes.push(hash_parts(&[&[0]]));
    }
    while nodes.len() > 1 {
        nodes = nodes
            .chunks(2)
            .map(|pair| match pair {
                [left, right] => hash_parts(&[&[1], left, right]),
                [left] => *left,
                _ => unreachable!("nonempty chunks of two"),
            })
            .collect();
    }
    let Some(root) = nodes.first() else {
        unreachable!("tree has at least one leaf");
    };
    let length = u64::try_from(body.len()).unwrap_or(u64::MAX).to_be_bytes();
    hex_digest(&hash_parts(&[&[2], &length, root]))
}

impl Validate for TlsTranscriptCommitment {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(
            &self.protocol_version,
            TLS_TRANSCRIPT_COMMITMENT_VERSION,
            "transcript.protocol_version",
        )?;
        require_text(&self.server_name, "transcript.server_name")?;
        require_text(&self.cipher_suite, "transcript.cipher_suite")?;
        require_text(&self.timestamp_utc, "transcript.timestamp_utc")?;
        if self.server_name.len() > 253
            || self.server_name.split('.').any(|label| {
                label.is_empty()
                    || label.len() > 63
                    || label.starts_with('-')
                    || label.ends_with('-')
                    || !label
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            })
        {
            return Err(ContractError::Invariant(
                "invalid transcript server name".to_owned(),
            ));
        }
        if self.cert_chain_sha256.is_empty()
            || self
                .cert_chain_sha256
                .iter()
                .any(|digest| !lower_hex(digest, 64))
            || !lower_hex(&self.request_commitment_sha256, 64)
            || !lower_hex(&self.response_merkle_root_sha256, 64)
        {
            return Err(ContractError::Invariant(
                "transcript SHA-256 digests must be lowercase hex".to_owned(),
            ));
        }
        if self
            .notary_signature_hex
            .as_ref()
            .is_some_and(|sig| !lower_hex(sig, 128))
        {
            return Err(ContractError::Invariant(
                "invalid compact signature encoding; authenticity remains unverified".to_owned(),
            ));
        }
        let mut previous_end = 0;
        for &(start, end) in &self.redacted_byte_ranges {
            if start >= end || start < previous_end {
                return Err(ContractError::Invariant(
                    "transcript redaction ranges must be sorted and non-overlapping".to_owned(),
                ));
            }
            previous_end = end;
        }
        Ok(())
    }
}

fn redaction_error() -> ContractError {
    ContractError::Invariant(
        "retained request has unsupported framing or unapproved redaction".to_owned(),
    )
}

// Deliberately narrow canonical GET request profile for the two-source
// search. No capture, credential transformation or HTTP transport occurs here.
fn credential_mask_ranges(request: &[u8]) -> Result<Vec<(usize, usize)>, ContractError> {
    let request = std::str::from_utf8(request).map_err(|_| redaction_error())?;
    if !request.is_ascii() || request.len() > 1024 * 1024 {
        return Err(redaction_error());
    }
    let framed = request
        .strip_suffix("\r\n\r\n")
        .ok_or_else(redaction_error)?;
    let mut lines = framed.split("\r\n");
    let first = lines.next().ok_or_else(redaction_error)?;
    let target = first
        .strip_prefix("GET ")
        .and_then(|line| line.strip_suffix(" HTTP/1.1"))
        .ok_or_else(redaction_error)?;
    if !target.starts_with('/')
        || target.starts_with("//")
        || target
            .bytes()
            .any(|byte| byte.is_ascii_control() || byte == b' ' || byte == b'#')
    {
        return Err(redaction_error());
    }
    let mut ranges = Vec::new();
    if let Some((path, query)) = target.split_once('?') {
        let mut offset = 4 + path.len() + 1;
        for field in query.split('&') {
            let (name, value) = field.split_once('=').ok_or_else(redaction_error)?;
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            {
                return Err(redaction_error());
            }
            // The NCBI API key and contact identity must be fully masked
            // when present; search terms, paths and cursor values never are.
            if name.eq_ignore_ascii_case("api_key") || name.eq_ignore_ascii_case("email") {
                push_mask(&mut ranges, offset + name.len() + 1, value)?;
            }
            offset += field.len() + 1;
        }
    }
    let mut offset = first.len() + 2;
    for line in lines {
        let (name, value) = line.split_once(':').ok_or_else(redaction_error)?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            || value.bytes().any(|byte| byte.is_ascii_control())
        {
            return Err(redaction_error());
        }
        let trimmed = value.trim_start_matches(' ');
        let value_start = offset + name.len() + 1 + value.len() - trimmed.len();
        // Entire sensitive header values must be masked; for Authorization
        // the explicit Bearer/Basic scheme may remain visible.
        if name.eq_ignore_ascii_case("authorization")
            || name.eq_ignore_ascii_case("proxy-authorization")
        {
            let credential = trimmed
                .strip_prefix("Bearer ")
                .or_else(|| trimmed.strip_prefix("Basic "))
                .unwrap_or(trimmed);
            push_mask(
                &mut ranges,
                value_start + trimmed.len() - credential.len(),
                credential,
            )?;
        } else if name.eq_ignore_ascii_case("x-api-key") || name.eq_ignore_ascii_case("cookie") {
            push_mask(&mut ranges, value_start, trimmed)?;
        }
        offset += line.len() + 2;
    }
    Ok(ranges)
}

fn push_mask(
    ranges: &mut Vec<(usize, usize)>,
    start: usize,
    value: &str,
) -> Result<(), ContractError> {
    if value.is_empty() || !value.bytes().all(|byte| byte == b'*') {
        return Err(redaction_error());
    }
    ranges.push((start, start + value.len()));
    Ok(())
}

impl TlsTranscriptCommitment {
    /// Validate candidate metadata; this does not verify a notary proof.
    pub fn validate_commitment(&self) -> Result<(), ContractError> {
        self.validate()
    }

    /// Check that the exact retained bytes match both commitments and that
    /// declared redaction ranges are in bounds and contain only mask bytes.
    ///
    /// The narrow canonical GET profile permits only complete, explicitly
    /// declared credential/contact masks. This does not prove that the
    /// undisclosed original values were secrets or authenticate the server.
    pub fn verify_retained_bytes(
        &self,
        redacted_request: &[u8],
        response_body: &[u8],
    ) -> Result<(), ContractError> {
        self.validate()?;
        if credential_mask_ranges(redacted_request)? != self.redacted_byte_ranges {
            return Err(redaction_error());
        }
        if self.request_commitment_sha256 != hex_digest(&hash_parts(&[redacted_request]))
            || self.response_merkle_root_sha256 != compute_response_merkle_root(response_body)
        {
            return Err(ContractError::Invariant(
                "retained transcript bytes do not match commitments".to_owned(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redactions_are_confined_to_complete_credential_values() -> Result<(), ContractError> {
        let request =
            b"GET /search?term=example&api_key=*** HTTP/1.1\r\nAuthorization: Bearer ****\r\n\r\n";
        let first = request
            .windows(3)
            .position(|part| part == b"***")
            .ok_or_else(redaction_error)?;
        let second = request
            .windows(4)
            .position(|part| part == b"****")
            .ok_or_else(redaction_error)?;
        assert_eq!(
            credential_mask_ranges(request)?,
            vec![(first, first + 3), (second, second + 4)]
        );
        let query_mask = b"GET /search?term=*** HTTP/1.1\r\n\r\n";
        assert!(credential_mask_ranges(query_mask)?.is_empty());
        let query_start = query_mask
            .windows(3)
            .position(|part| part == b"***")
            .ok_or_else(redaction_error)?;
        let commitment = TlsTranscriptCommitment {
            protocol_version: TLS_TRANSCRIPT_COMMITMENT_VERSION.to_owned(),
            server_name: "example.test".to_owned(),
            cipher_suite: "TLS_AES_128_GCM_SHA256".to_owned(),
            cert_chain_sha256: vec!["a".repeat(64)],
            request_commitment_sha256: hex_digest(&hash_parts(&[query_mask])),
            response_merkle_root_sha256: compute_response_merkle_root(b"abc"),
            timestamp_utc: "2026-12-16T00:00:00Z".to_owned(),
            notary_signature_hex: None,
            redacted_byte_ranges: vec![(query_start, query_start + 3)],
        };
        assert!(
            commitment
                .verify_retained_bytes(query_mask, b"abc")
                .is_err()
        );
        for bad in [
            &b"GET /search?api_key=unmasked HTTP/1.1\r\n\r\n"[..],
            &b"GET /search HTTP/1.1\r\nAuthorization: Bearer unmasked\r\n\r\n"[..],
            &b"GET /search?a%70i_key=*** HTTP/1.1\r\n\r\n"[..],
            &b"GET /search HTTP/1.1\r\nAuthorization: ***\r\n folded\r\n\r\n"[..],
        ] {
            assert!(credential_mask_ranges(bad).is_err());
        }
        Ok(())
    }

    #[test]
    fn merkle_known_answers_and_tamper_detection() {
        // Independently computed with Python hashlib using the documented tags.
        assert_eq!(
            compute_response_merkle_root(b""),
            "c0e50f0d90d6e2fea1e6f53d4f758ed5fc9035a399a8eb215c29c6ff3ea05425"
        );
        assert_eq!(
            compute_response_merkle_root(b"abc"),
            "5c170547d40533fb44a0c4874b2977285d519c9e8129f7733c364d97cf2cabd6"
        );
        assert_eq!(
            compute_response_merkle_root(&[b'x'; 4096]),
            "9ef1c543c02475dbc2b7b0a03bd07229fef32b000bc6cce23725a1dd8f19e9b4"
        );
        assert_eq!(
            compute_response_merkle_root(&vec![b'x'; 4097]),
            "daa9c2789ff47a9e6f2010121e0ce08a83b944b04a2f3fad8919fd067312c91e"
        );
        let three_chunks = vec![b'x'; 12288];
        assert_eq!(
            compute_response_merkle_root(&three_chunks),
            "1721240de70390f81ccf733e76f9621e94eb303da87b1d92db2e397b1325d9f3"
        );
        let mut changed = three_chunks.clone();
        if let Some(last) = changed.last_mut() {
            *last = b'y';
        }
        assert_ne!(
            compute_response_merkle_root(&three_chunks),
            compute_response_merkle_root(&changed)
        );
    }

    #[test]
    fn retained_commitment_rejects_changed_bytes_and_invalid_ranges() -> Result<(), ContractError> {
        let request = b"GET /search?term=example HTTP/1.1\r\nAuthorization: Bearer ***\r\n\r\n";
        let mask = request
            .windows(3)
            .position(|part| part == b"***")
            .ok_or_else(|| ContractError::Invariant("synthetic mask missing".to_owned()))?;
        let mut commitment = TlsTranscriptCommitment {
            protocol_version: TLS_TRANSCRIPT_COMMITMENT_VERSION.to_owned(),
            server_name: "example.test".to_owned(),
            cipher_suite: "TLS_AES_128_GCM_SHA256".to_owned(),
            cert_chain_sha256: vec!["a".repeat(64)],
            request_commitment_sha256:
                "c92bc0416b3cca7cbc2b0ec82b27c70c757282d42841b2b490d739b4eaefb048".to_owned(),
            response_merkle_root_sha256: compute_response_merkle_root(b"abc"),
            timestamp_utc: "2026-12-16T00:00:00Z".to_owned(),
            notary_signature_hex: None,
            redacted_byte_ranges: vec![(mask, mask + 3)],
        };
        commitment.verify_retained_bytes(request, b"abc")?;
        assert!(commitment.verify_retained_bytes(request, b"abd").is_err());
        assert!(
            commitment
                .verify_retained_bytes(b"different", b"abc")
                .is_err()
        );
        commitment.redacted_byte_ranges.push((mask, mask + 1));
        assert!(commitment.validate_commitment().is_err());
        commitment.redacted_byte_ranges = vec![(request.len(), request.len() + 1)];
        assert!(commitment.verify_retained_bytes(request, b"abc").is_err());
        commitment.redacted_byte_ranges.clear();
        commitment.cert_chain_sha256.clear();
        assert!(commitment.validate_commitment().is_err());
        Ok(())
    }
}
