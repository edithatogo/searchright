use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    CSL_CORPUS_SIDECARS_SCHEMA_VERSION, ContractError, INTERCHANGE_RECEIPT_SCHEMA_VERSION,
    Validate, require_schema_version, require_text,
};

/// Supported import or export format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InterchangeFormat {
    /// Searchright canonical JSON array.
    SearchrightJson,
    /// JSON Lines.
    JsonLines,
    /// Citation Style Language JSON.
    CslJson,
    /// RIS.
    Ris,
    /// PubMed/NLM tagged text.
    Nbib,
    /// PubMed XML.
    PubmedXml,
    /// `BibTeX`.
    Bibtex,
    /// `EndNote` XML.
    EndnoteXml,
    /// UTF-8 CSV.
    Csv,
    /// Parquet analytical export.
    Parquet,
    /// A named custom format.
    Custom(String),
}

/// Result of one deterministic import/export operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct InterchangeReceipt {
    /// Contract identifier.
    pub schema_version: String,
    /// Stable operation identifier.
    pub operation_id: String,
    /// Review identifier.
    pub review_id: String,
    /// Input format.
    pub input_format: InterchangeFormat,
    /// Output format.
    pub output_format: InterchangeFormat,
    /// SHA-256 or BLAKE3 digest of the input bytes.
    pub input_digest: String,
    /// Digest of the output bytes.
    pub output_digest: String,
    /// Number of records read.
    pub records_read: u64,
    /// Number of records written.
    pub records_written: u64,
    /// Non-fatal conversion warnings.
    #[serde(default)]
    pub warnings: Vec<String>,
    /// Whether conversion was lossless for the canonical fields represented.
    pub lossless: bool,
}

impl Validate for InterchangeReceipt {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(
            &self.schema_version,
            INTERCHANGE_RECEIPT_SCHEMA_VERSION,
            "interchange.schema_version",
        )?;
        require_text(&self.operation_id, "interchange.operation_id")?;
        require_text(&self.review_id, "interchange.review_id")?;
        require_text(&self.input_digest, "interchange.input_digest")?;
        require_text(&self.output_digest, "interchange.output_digest")?;
        if self.records_written > self.records_read
            && !self.warnings.iter().any(|item| item.contains("expanded"))
        {
            return Err(ContractError::Invariant(
                "interchange output count exceeds input count without an expansion warning"
                    .to_owned(),
            ));
        }
        Ok(())
    }
}

/// Redistribution classification for a CSL corpus entry observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RightsRedistributionStatus {
    /// Redistribution is permitted under the declared licence or policy.
    Permitted,
    /// Redistribution is restricted by source terms or institutional policy.
    Restricted,
    /// Observation is retained for reference only and must not be redistributed.
    ReferenceOnly,
    /// Human rights and policy review is required before redistribution.
    ReviewRequired,
    /// Redistribution status has not been established.
    Unknown,
}

/// Resolution state of a citation edge observed between CSL records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CitationEdgeStatus {
    /// Citation relationship was directly observed in source evidence.
    Observed,
    /// Cited target could not yet be resolved to a canonical CSL entry.
    Unresolved,
    /// Previously observed citation edge was withdrawn or retracted.
    Withdrawn,
}

/// Reconciliation state of an external identifier mapping for a CSL entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IdentityReconciliationStatus {
    /// External identifier matched the CSL entry unambiguously.
    Exact,
    /// Multiple candidate matches exist and require disambiguation.
    Ambiguous,
    /// Source observations disagree on identity reconciliation.
    Conflicting,
    /// Mapping has not yet been verified.
    Unverified,
}

/// Rights and access-partition metadata for one CSL entry observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RightsSidecarEntry {
    /// Identifier of the CSL record in the corpus.
    pub csl_id: String,
    /// Identifier of the supporting source observation.
    pub source_observation_id: String,
    /// Redistribution classification for this observation.
    pub redistribution_status: RightsRedistributionStatus,
    /// Optional SPDX or policy licence expression.
    pub licence_expression: Option<String>,
    /// Access partition governing handling of the observed payload.
    pub access_partition: String,
    /// Whether full text was retained alongside bibliographic metadata.
    pub full_text_retained: bool,
    /// Optional policy or legal review note.
    pub policy_note: Option<String>,
}

/// Field-level provenance lineage for one CSL record field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LineageSidecarEntry {
    /// Identifier of the CSL record in the corpus.
    pub csl_id: String,
    /// JSON pointer or dotted path to the CSL field produced.
    pub field_path: String,
    /// Identifier of the supporting source observation.
    pub source_observation_id: String,
    /// Run identifier that produced this field observation.
    pub run_id: String,
    /// Attempt identifier within the run.
    pub attempt_id: String,
    /// Provider identifier from which the observation originated.
    pub provider_id: String,
    /// RFC 3339 timestamp when the field observation was captured.
    pub captured_at: String,
    /// Optional note describing deterministic normalisation or transformation.
    pub transform_note: Option<String>,
}

/// Raw source record receipt linkage for one CSL entry observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceRecordSidecarEntry {
    /// Identifier of the CSL record in the corpus.
    pub csl_id: String,
    /// Identifier of the supporting source observation.
    pub source_observation_id: String,
    /// Identifier of the source receipt covering this payload.
    pub source_receipt_id: String,
    /// Provider identifier that supplied the source record.
    pub provider_id: String,
    /// Provider-native record identifier.
    pub native_id: String,
    /// Digest of the raw payload formatted as `blake3:<hex64>` or `sha256:<hex64>`.
    pub raw_payload_digest: String,
    /// Media type of the captured raw payload.
    pub media_type: String,
    /// Whether the record came from a live observation rather than a fixture.
    pub is_live_observation: bool,
}

/// Directed citation edge recorded in the CSL corpus sidecar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CitationEdgeSidecarEntry {
    /// Identifier of the citing CSL record.
    pub citing_csl_id: String,
    /// Optional identifier of the cited CSL record within the corpus.
    pub cited_csl_id: Option<String>,
    /// Optional external identifier (such as DOI or PMID) for the cited work.
    pub cited_external_id: Option<String>,
    /// Identifier of the supporting source observation.
    pub source_observation_id: String,
    /// Resolution status of the citation edge.
    pub status: CitationEdgeStatus,
}

/// Author affiliation observation linked to a CSL entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AffiliationSidecarEntry {
    /// Identifier of the CSL record in the corpus.
    pub csl_id: String,
    /// Zero-based index of the author in the CSL author list.
    pub author_index: u32,
    /// Exact author surface string from the source observation.
    pub author_surface: String,
    /// Observed institution name.
    pub institution_name: String,
    /// Optional Research Organization Registry (ROR) identifier.
    pub ror_id: Option<String>,
    /// Optional ORCID identifier for the author.
    pub orcid: Option<String>,
    /// Optional ISO country code for the institution.
    pub country_code: Option<String>,
    /// Identifier of the supporting source observation.
    pub source_observation_id: String,
}

/// External identity reconciliation entry for a CSL record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdentitySidecarEntry {
    /// Identifier of the CSL record in the corpus.
    pub csl_id: String,
    /// External source system or registry name.
    pub source_system: String,
    /// Identifier in the external source system.
    pub external_id: String,
    /// Owner responsible for the reconciliation decision.
    pub reconciliation_owner: String,
    /// Current reconciliation status.
    pub status: IdentityReconciliationStatus,
}

/// Non-canonical sidecar bundle accompanying a versioned CSL bibliography export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CslCorpusSidecars {
    /// Contract identifier; must equal `CSL_CORPUS_SIDECARS_SCHEMA_VERSION`.
    pub schema_version: String,
    /// Stable identifier for the exported CSL corpus.
    pub corpus_id: String,
    /// BLAKE3 revision digest of the companion bibliography formatted as `blake3:<hex64>`.
    pub bibliography_revision: String,
    /// Must remain `false`; sidecars never authorise canonical corpus writes.
    pub canonical_write_permitted: bool,
    /// Rights and access-partition sidecar entries.
    pub rights: Vec<RightsSidecarEntry>,
    /// Field-level provenance lineage entries.
    pub lineage: Vec<LineageSidecarEntry>,
    /// Raw source-record linkage entries.
    pub source_records: Vec<SourceRecordSidecarEntry>,
    /// Directed citation-edge entries.
    pub citation_edges: Vec<CitationEdgeSidecarEntry>,
    /// Author-affiliation entries.
    pub affiliations: Vec<AffiliationSidecarEntry>,
    /// External identity-reconciliation entries.
    pub identities: Vec<IdentitySidecarEntry>,
}

fn require_optional_text(value: Option<&str>, field: &'static str) -> Result<(), ContractError> {
    if let Some(text) = value {
        require_text(text, field)?;
    }
    Ok(())
}

fn is_lower_hex_64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn require_blake3_digest(value: &str, field: &'static str) -> Result<(), ContractError> {
    require_text(value, field)?;
    match value.strip_prefix("blake3:") {
        Some(hex) if is_lower_hex_64(hex) => Ok(()),
        _ => Err(ContractError::Invariant(format!(
            "`{field}` must be `blake3:` followed by 64 lowercase hexadecimal characters"
        ))),
    }
}

fn require_payload_digest(value: &str, field: &'static str) -> Result<(), ContractError> {
    require_text(value, field)?;
    let hex = value
        .strip_prefix("blake3:")
        .or_else(|| value.strip_prefix("sha256:"));
    match hex {
        Some(digest) if is_lower_hex_64(digest) => Ok(()),
        _ => Err(ContractError::Invariant(format!(
            "`{field}` must be `blake3:` or `sha256:` followed by 64 lowercase hexadecimal characters"
        ))),
    }
}

impl Validate for RightsSidecarEntry {
    fn validate(&self) -> Result<(), ContractError> {
        require_text(&self.csl_id, "csl_corpus_sidecars.rights.csl_id")?;
        require_text(
            &self.source_observation_id,
            "csl_corpus_sidecars.rights.source_observation_id",
        )?;
        require_optional_text(
            self.licence_expression.as_deref(),
            "csl_corpus_sidecars.rights.licence_expression",
        )?;
        require_text(
            &self.access_partition,
            "csl_corpus_sidecars.rights.access_partition",
        )?;
        require_optional_text(
            self.policy_note.as_deref(),
            "csl_corpus_sidecars.rights.policy_note",
        )
    }
}

impl Validate for LineageSidecarEntry {
    fn validate(&self) -> Result<(), ContractError> {
        require_text(&self.csl_id, "csl_corpus_sidecars.lineage.csl_id")?;
        require_text(&self.field_path, "csl_corpus_sidecars.lineage.field_path")?;
        require_text(
            &self.source_observation_id,
            "csl_corpus_sidecars.lineage.source_observation_id",
        )?;
        require_text(&self.run_id, "csl_corpus_sidecars.lineage.run_id")?;
        require_text(&self.attempt_id, "csl_corpus_sidecars.lineage.attempt_id")?;
        require_text(&self.provider_id, "csl_corpus_sidecars.lineage.provider_id")?;
        require_text(&self.captured_at, "csl_corpus_sidecars.lineage.captured_at")?;
        OffsetDateTime::parse(&self.captured_at, &Rfc3339).map_err(|_| {
            ContractError::Invariant(
                "csl_corpus_sidecars.lineage.captured_at must be an RFC 3339 timestamp".to_owned(),
            )
        })?;
        require_optional_text(
            self.transform_note.as_deref(),
            "csl_corpus_sidecars.lineage.transform_note",
        )
    }
}

impl Validate for SourceRecordSidecarEntry {
    fn validate(&self) -> Result<(), ContractError> {
        require_text(&self.csl_id, "csl_corpus_sidecars.source_records.csl_id")?;
        require_text(
            &self.source_observation_id,
            "csl_corpus_sidecars.source_records.source_observation_id",
        )?;
        require_text(
            &self.source_receipt_id,
            "csl_corpus_sidecars.source_records.source_receipt_id",
        )?;
        require_text(
            &self.provider_id,
            "csl_corpus_sidecars.source_records.provider_id",
        )?;
        require_text(
            &self.native_id,
            "csl_corpus_sidecars.source_records.native_id",
        )?;
        require_payload_digest(
            &self.raw_payload_digest,
            "csl_corpus_sidecars.source_records.raw_payload_digest",
        )?;
        require_text(
            &self.media_type,
            "csl_corpus_sidecars.source_records.media_type",
        )
    }
}

impl Validate for CitationEdgeSidecarEntry {
    fn validate(&self) -> Result<(), ContractError> {
        require_text(
            &self.citing_csl_id,
            "csl_corpus_sidecars.citation_edges.citing_csl_id",
        )?;
        require_optional_text(
            self.cited_csl_id.as_deref(),
            "csl_corpus_sidecars.citation_edges.cited_csl_id",
        )?;
        require_optional_text(
            self.cited_external_id.as_deref(),
            "csl_corpus_sidecars.citation_edges.cited_external_id",
        )?;
        if self.cited_csl_id.is_none() && self.cited_external_id.is_none() {
            return Err(ContractError::Invariant(
                "citation edge sidecar entry must specify cited_csl_id or cited_external_id"
                    .to_owned(),
            ));
        }
        require_text(
            &self.source_observation_id,
            "csl_corpus_sidecars.citation_edges.source_observation_id",
        )
    }
}

impl Validate for AffiliationSidecarEntry {
    fn validate(&self) -> Result<(), ContractError> {
        require_text(&self.csl_id, "csl_corpus_sidecars.affiliations.csl_id")?;
        require_text(
            &self.author_surface,
            "csl_corpus_sidecars.affiliations.author_surface",
        )?;
        require_text(
            &self.institution_name,
            "csl_corpus_sidecars.affiliations.institution_name",
        )?;
        require_optional_text(
            self.ror_id.as_deref(),
            "csl_corpus_sidecars.affiliations.ror_id",
        )?;
        require_optional_text(
            self.orcid.as_deref(),
            "csl_corpus_sidecars.affiliations.orcid",
        )?;
        require_optional_text(
            self.country_code.as_deref(),
            "csl_corpus_sidecars.affiliations.country_code",
        )?;
        require_text(
            &self.source_observation_id,
            "csl_corpus_sidecars.affiliations.source_observation_id",
        )
    }
}

impl Validate for IdentitySidecarEntry {
    fn validate(&self) -> Result<(), ContractError> {
        require_text(&self.csl_id, "csl_corpus_sidecars.identities.csl_id")?;
        require_text(
            &self.source_system,
            "csl_corpus_sidecars.identities.source_system",
        )?;
        require_text(
            &self.external_id,
            "csl_corpus_sidecars.identities.external_id",
        )?;
        require_text(
            &self.reconciliation_owner,
            "csl_corpus_sidecars.identities.reconciliation_owner",
        )
    }
}

impl Validate for CslCorpusSidecars {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(
            &self.schema_version,
            CSL_CORPUS_SIDECARS_SCHEMA_VERSION,
            "csl_corpus_sidecars.schema_version",
        )?;
        require_text(&self.corpus_id, "csl_corpus_sidecars.corpus_id")?;
        require_blake3_digest(
            &self.bibliography_revision,
            "csl_corpus_sidecars.bibliography_revision",
        )?;
        if self.canonical_write_permitted {
            return Err(ContractError::Invariant(
                "CSL corpus sidecars cannot permit canonical writes".to_owned(),
            ));
        }

        let mut seen_rights = BTreeSet::new();
        for entry in &self.rights {
            entry.validate()?;
            if !seen_rights.insert((entry.csl_id.as_str(), entry.source_observation_id.as_str())) {
                return Err(ContractError::Invariant(
                    "duplicate (csl_id, source_observation_id) entry in csl_corpus_sidecars.rights"
                        .to_owned(),
                ));
            }
        }

        for entry in &self.lineage {
            entry.validate()?;
        }

        let mut seen_source_records = BTreeSet::new();
        for entry in &self.source_records {
            entry.validate()?;
            if !seen_source_records
                .insert((entry.csl_id.as_str(), entry.source_observation_id.as_str()))
            {
                return Err(ContractError::Invariant(
                    "duplicate (csl_id, source_observation_id) entry in csl_corpus_sidecars.source_records"
                        .to_owned(),
                ));
            }
        }

        for entry in &self.citation_edges {
            entry.validate()?;
        }
        for entry in &self.affiliations {
            entry.validate()?;
        }
        for entry in &self.identities {
            entry.validate()?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_HEX_64: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn valid_sidecars() -> CslCorpusSidecars {
        CslCorpusSidecars {
            schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
            corpus_id: "corpus-1".to_owned(),
            bibliography_revision: format!("blake3:{VALID_HEX_64}"),
            canonical_write_permitted: false,
            rights: vec![RightsSidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_observation_id: "obs-1".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "public".to_owned(),
                full_text_retained: false,
                policy_note: Some("verified open-access licence".to_owned()),
            }],
            lineage: vec![LineageSidecarEntry {
                csl_id: "csl-1".to_owned(),
                field_path: "title".to_owned(),
                source_observation_id: "obs-1".to_owned(),
                run_id: "run-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "openalex".to_owned(),
                captured_at: "2026-12-28T00:00:00Z".to_owned(),
                transform_note: Some("trimmed whitespace".to_owned()),
            }],
            source_records: vec![SourceRecordSidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_observation_id: "obs-1".to_owned(),
                source_receipt_id: "receipt-1".to_owned(),
                provider_id: "openalex".to_owned(),
                native_id: "W123456".to_owned(),
                raw_payload_digest: format!("sha256:{VALID_HEX_64}"),
                media_type: "application/json".to_owned(),
                is_live_observation: false,
            }],
            citation_edges: vec![CitationEdgeSidecarEntry {
                citing_csl_id: "csl-1".to_owned(),
                cited_csl_id: Some("csl-2".to_owned()),
                cited_external_id: Some("10.1000/example".to_owned()),
                source_observation_id: "obs-1".to_owned(),
                status: CitationEdgeStatus::Observed,
            }],
            affiliations: vec![AffiliationSidecarEntry {
                csl_id: "csl-1".to_owned(),
                author_index: 0,
                author_surface: "Ada Lovelace".to_owned(),
                institution_name: "Analytical Engine Lab".to_owned(),
                ror_id: Some("https://ror.org/000000000".to_owned()),
                orcid: Some("0000-0000-0000-0000".to_owned()),
                country_code: Some("GB".to_owned()),
                source_observation_id: "obs-1".to_owned(),
            }],
            identities: vec![IdentitySidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_system: "doi".to_owned(),
                external_id: "10.1000/example".to_owned(),
                reconciliation_owner: "review-curator".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            }],
        }
    }

    #[test]
    fn valid_sidecars_pass_validation_and_roundtrip() -> Result<(), serde_json::Error> {
        let sidecars = valid_sidecars();
        assert!(sidecars.validate().is_ok());

        let json = serde_json::to_string(&sidecars)?;
        let decoded: CslCorpusSidecars = serde_json::from_str(&json)?;
        assert_eq!(decoded, sidecars);
        assert!(decoded.validate().is_ok());
        Ok(())
    }

    #[test]
    fn rejects_canonical_write_permitted_true() {
        let mut sidecars = valid_sidecars();
        sidecars.canonical_write_permitted = true;
        assert!(matches!(
            sidecars.validate(),
            Err(ContractError::Invariant(_))
        ));
    }

    #[test]
    fn rejects_bad_bibliography_revision_and_raw_payload_digest() {
        let mut bad_revision = valid_sidecars();
        bad_revision.bibliography_revision = format!("sha256:{VALID_HEX_64}");
        assert!(matches!(
            bad_revision.validate(),
            Err(ContractError::Invariant(_))
        ));

        let mut upper_revision = valid_sidecars();
        upper_revision.bibliography_revision = format!("blake3:{}", VALID_HEX_64.to_uppercase());
        assert!(matches!(
            upper_revision.validate(),
            Err(ContractError::Invariant(_))
        ));

        let mut short_revision = valid_sidecars();
        short_revision.bibliography_revision = "blake3:0123".to_owned();
        assert!(matches!(
            short_revision.validate(),
            Err(ContractError::Invariant(_))
        ));

        let mut bad_payload_digest = valid_sidecars();
        if let Some(entry) = bad_payload_digest.source_records.first_mut() {
            entry.raw_payload_digest = format!("md5:{VALID_HEX_64}");
        }
        assert!(matches!(
            bad_payload_digest.validate(),
            Err(ContractError::Invariant(_))
        ));

        let mut blake3_payload = valid_sidecars();
        if let Some(entry) = blake3_payload.source_records.first_mut() {
            entry.raw_payload_digest = format!("blake3:{VALID_HEX_64}");
        }
        assert!(blake3_payload.validate().is_ok());
    }

    #[test]
    fn rejects_blank_optional_strings() {
        let mut sidecars = valid_sidecars();
        if let Some(entry) = sidecars.rights.first_mut() {
            entry.policy_note = Some("   ".to_owned());
        }
        assert!(matches!(
            sidecars.validate(),
            Err(ContractError::EmptyField(_))
        ));

        let mut lineage_blank = valid_sidecars();
        if let Some(entry) = lineage_blank.lineage.first_mut() {
            entry.transform_note = Some(String::new());
        }
        assert!(matches!(
            lineage_blank.validate(),
            Err(ContractError::EmptyField(_))
        ));

        let mut affiliation_blank = valid_sidecars();
        if let Some(entry) = affiliation_blank.affiliations.first_mut() {
            entry.orcid = Some("\t".to_owned());
        }
        assert!(matches!(
            affiliation_blank.validate(),
            Err(ContractError::EmptyField(_))
        ));
    }

    #[test]
    fn rejects_duplicate_rights_and_source_records_with_redacted_message() {
        let mut dup_rights = valid_sidecars();
        if let Some(entry) = dup_rights.rights.first().cloned() {
            dup_rights.rights.push(entry);
        }
        assert!(matches!(
            dup_rights.validate(),
            Err(ContractError::Invariant(message))
                if !message.contains("csl-1") && !message.contains("obs-1")
        ));

        let mut dup_sources = valid_sidecars();
        if let Some(entry) = dup_sources.source_records.first().cloned() {
            dup_sources.source_records.push(entry);
        }
        assert!(matches!(
            dup_sources.validate(),
            Err(ContractError::Invariant(message))
                if !message.contains("csl-1") && !message.contains("obs-1")
        ));
    }

    #[test]
    fn rejects_empty_citation_target() {
        let mut sidecars = valid_sidecars();
        if let Some(entry) = sidecars.citation_edges.first_mut() {
            entry.cited_csl_id = None;
            entry.cited_external_id = None;
        }
        assert!(matches!(
            sidecars.validate(),
            Err(ContractError::Invariant(_))
        ));
    }

    #[test]
    fn rejects_unknown_fields_on_deserialization() -> Result<(), serde_json::Error> {
        let mut value = serde_json::to_value(valid_sidecars())?;
        if let Some(object) = value.as_object_mut() {
            object.insert(
                "unexpected".to_owned(),
                serde_json::Value::String("bad".to_owned()),
            );
        }
        let result: Result<CslCorpusSidecars, _> = serde_json::from_value(value);
        assert!(result.is_err());

        let mut nested_value = serde_json::to_value(valid_sidecars())?;
        if let Some(rights) = nested_value
            .get_mut("rights")
            .and_then(serde_json::Value::as_array_mut)
            && let Some(first) = rights
                .first_mut()
                .and_then(serde_json::Value::as_object_mut)
        {
            first.insert("extra".to_owned(), serde_json::Value::Bool(true));
        }
        let nested_result: Result<CslCorpusSidecars, _> = serde_json::from_value(nested_value);
        assert!(nested_result.is_err());
        Ok(())
    }

    #[test]
    fn rejects_invalid_captured_at_timestamp() {
        let mut sidecars = valid_sidecars();
        if let Some(entry) = sidecars.lineage.first_mut() {
            entry.captured_at = "not-a-timestamp".to_owned();
        }
        assert!(matches!(
            sidecars.validate(),
            Err(ContractError::Invariant(message)) if message.contains("RFC 3339")
        ));
    }
}
