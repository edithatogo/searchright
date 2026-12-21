//! Regression coverage for optional document-extraction confidence values.

use searchright_contracts::{
    CitationCalloutEvidence, ContractError, DOCUMENT_EVIDENCE_SCHEMA_VERSION, DocumentEvidence,
    DocumentExtractionProvenance, DocumentSpan, ExtractedReferenceEvidence, Validate,
};

fn evidence(
    reference_confidence: Option<f32>,
    callout_confidence: Option<f32>,
) -> DocumentEvidence {
    DocumentEvidence {
        schema_version: DOCUMENT_EVIDENCE_SCHEMA_VERSION.to_owned(),
        document_id: "confidence-fixture".to_owned(),
        upstream_schema_version: "upstream.v1".to_owned(),
        references: vec![ExtractedReferenceEvidence {
            reference_id: "reference-1".to_owned(),
            raw_citation: "Example citation.".to_owned(),
            fields: Vec::new(),
            span: None,
            confidence: reference_confidence,
            review_required: true,
        }],
        citation_callouts: vec![CitationCalloutEvidence {
            callout_id: "callout-1".to_owned(),
            surface: "[1]".to_owned(),
            span: DocumentSpan {
                start_byte: Some(0),
                end_byte: Some(3),
                surface: "[1]".to_owned(),
                source_id: None,
                page: Some(1),
                bounding_box: Vec::new(),
            },
            reference_id: Some("reference-1".to_owned()),
            confidence: callout_confidence,
            review_required: true,
        }],
        diagnostics: Vec::new(),
        provenance: DocumentExtractionProvenance {
            backend: "confidence-fixture".to_owned(),
            backend_version: Some("1".to_owned()),
            configuration: "deterministic".to_owned(),
            input_sha256: None,
            endpoint_class: None,
            route_trace_digest: None,
        },
        canonical_write_permitted: false,
        retained_full_text: false,
    }
}

fn invalid_confidences() -> [f32; 5] {
    [
        -f32::EPSILON,
        1.0 + f32::EPSILON,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ]
}

#[test]
fn reference_confidence_accepts_absent_and_finite_unit_interval() {
    for confidence in [None, Some(0.0), Some(0.5), Some(1.0)] {
        let value = evidence(confidence, Some(0.5));
        assert_eq!(value.validate(), Ok(()), "reference: {confidence:?}");
    }
}

#[test]
fn callout_confidence_accepts_absent_and_finite_unit_interval() {
    for confidence in [None, Some(0.0), Some(0.5), Some(1.0)] {
        let value = evidence(Some(0.5), confidence);
        assert_eq!(value.validate(), Ok(()), "callout: {confidence:?}");
    }
}

#[test]
fn reference_confidence_rejects_out_of_range_and_nonfinite_values() {
    for confidence in invalid_confidences() {
        let value = evidence(Some(confidence), Some(0.5));
        assert_eq!(
            value.validate(),
            Err(ContractError::Invariant(
                "`document_evidence.reference.confidence` must be finite and between zero and one"
                    .to_owned()
            )),
            "reference: {confidence:?}"
        );
    }
}

#[test]
fn callout_confidence_rejects_out_of_range_and_nonfinite_values() {
    for confidence in invalid_confidences() {
        let value = evidence(Some(0.5), Some(confidence));
        assert_eq!(
            value.validate(),
            Err(ContractError::Invariant(
                "`document_evidence.callout.confidence` must be finite and between zero and one"
                    .to_owned()
            )),
            "callout: {confidence:?}"
        );
    }
}
