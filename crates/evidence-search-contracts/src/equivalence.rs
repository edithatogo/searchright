//! Candidate evidence for a bounded, explicitly declared Boolean query model.
//!
//! These types do not establish provider semantics, document realizability, or
//! expert-reviewed translation equivalence. They do not change a compiled
//! strategy's fidelity, loss report, or review requirements.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{ContractError, SearchField, Validate, require_text};

/// Direction of target-model matches relative to source-model matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SemanticRelation {
    /// Both expressions match the same assignments in the declared model.
    Equivalent,
    /// Every source match is retained and the target admits additional matches.
    BroadenedSuperset,
    /// Every target match is retained by the source, which admits more matches.
    NarrowedSubset,
    /// Each expression admits assignments rejected by the other.
    Incomparable,
}

/// Model supported by the bounded equivalence analysers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum QueryEquivalenceModel {
    /// Exact predicate-text identity and independent title/abstract membership.
    ///
    /// `TitleAbstract` is the union of these fields. No tokenisation, stemming,
    /// vocabulary, proximity, provider field mapping, or document theory is
    /// inferred. This is a candidate model, not a provider-conformance claim.
    LiteralFieldMembershipV1,
    /// Declared conditional dialect model with explicit field, vocabulary,
    /// truncation, phrase, and optional exact-proximity assumptions.
    ///
    /// Results hold only under the attached assumptions and never prove live
    /// provider retrieval equivalence.
    DeclaredDialectPredicateV1,
}

/// Primitive membership fields; declaration order is the stable field order.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LiteralMembershipField {
    /// Literal predicate membership in title.
    Title,
    /// Literal predicate membership in abstract.
    Abstract,
}

/// One independent variable in the literal-field model.
///
/// Ordering is exact UTF-8 text order followed by Title before Abstract. Text
/// is never case-folded, trimmed, tokenised, or otherwise normalised.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct LiteralFieldPredicate {
    /// Exact source predicate text.
    pub text: String,
    /// Primitive membership field.
    pub field: LiteralMembershipField,
}

/// A complete Boolean counterassignment in the declared variable order.
///
/// This is not a document, a record retrieved from a provider, or evidence that
/// such a document is realizable under any provider's matching rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct QueryModelCounterassignment {
    /// One value per predicate in the containing proof's variable order.
    pub values: Vec<bool>,
    /// Result of independently interpreting the source model on these values.
    pub matched_source: bool,
    /// Result of independently interpreting the target model on these values.
    pub matched_target: bool,
}

/// Resource use of one completed bounded analysis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct QueryEquivalenceUsage {
    /// Total visited expression nodes across both inputs.
    pub input_nodes: usize,
    /// Bytes of predicate text across both inputs, counting repeated terms.
    pub input_text_bytes: usize,
    /// Number of distinct primitive membership predicates.
    pub variables: usize,
    /// Allocated ROBDD nodes, including false and true terminals.
    pub bdd_nodes: usize,
    /// Charged traversal, apply, digest, witness, and 64-byte text work units.
    pub work_units: usize,
}

/// Candidate proof of a relation within the explicit literal-field model.
///
/// Root digests commit to the model, exact predicate identities and reduced
/// graph structure, independently of arena IDs. Provider semantics remain
/// unproven. Validation checks payload structure, not the mathematical claim;
/// use the core analyser with the source expressions to reproduce the proof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LiteralFieldModelProof {
    /// Mathematical model within which the relation holds.
    pub model: QueryEquivalenceModel,
    /// Target matches relative to source matches in that model only.
    pub relation: SemanticRelation,
    /// Sorted, unique primitive predicates used by the two inputs.
    pub variable_order: Vec<LiteralFieldPredicate>,
    /// Domain-separated blake3: digest of the source's reduced graph.
    pub source_root_hash: String,
    /// Domain-separated blake3: digest of the target's reduced graph.
    pub target_root_hash: String,
    /// False-before-true lexicographically first source-only assignment.
    pub lost_assignment: Option<QueryModelCounterassignment>,
    /// False-before-true lexicographically first target-only assignment.
    pub added_assignment: Option<QueryModelCounterassignment>,
    /// Measured use; no partial proof is returned when a budget is exhausted.
    pub usage: QueryEquivalenceUsage,
}

impl Validate for LiteralFieldModelProof {
    fn validate(&self) -> Result<(), ContractError> {
        if self.variable_order.is_empty()
            || self
                .variable_order
                .iter()
                .zip(self.variable_order.iter().skip(1))
                .any(|(left, right)| left >= right)
        {
            return Err(ContractError::Invariant(
                "model variable order must be nonempty, sorted and unique".to_owned(),
            ));
        }
        for predicate in &self.variable_order {
            require_text(&predicate.text, "model.predicate.text")?;
            if predicate.text.chars().any(char::is_control) {
                return Err(ContractError::Invariant(
                    "model predicate text must not contain control characters".to_owned(),
                ));
            }
        }
        validate_root_hash(&self.source_root_hash)?;
        validate_root_hash(&self.target_root_hash)?;
        let expected = match self.relation {
            SemanticRelation::Equivalent => (false, false),
            SemanticRelation::BroadenedSuperset => (false, true),
            SemanticRelation::NarrowedSubset => (true, false),
            SemanticRelation::Incomparable => (true, true),
        };
        if (
            self.lost_assignment.is_some(),
            self.added_assignment.is_some(),
        ) != expected
        {
            return Err(ContractError::Invariant(
                "model relation must agree with both counterassignment directions".to_owned(),
            ));
        }
        for (assignment, source, target) in [
            (&self.lost_assignment, true, false),
            (&self.added_assignment, false, true),
        ] {
            if let Some(assignment) = assignment
                && (assignment.values.len() != self.variable_order.len()
                    || assignment.matched_source != source
                    || assignment.matched_target != target)
            {
                return Err(ContractError::Invariant(
                    "counterassignment must be complete and have the declared direction".to_owned(),
                ));
            }
        }
        if self.usage.variables != self.variable_order.len()
            || self.usage.input_nodes < 2
            || self.usage.bdd_nodes < 2
            || self.usage.work_units == 0
        {
            return Err(ContractError::Invariant(
                "model resource usage is inconsistent".to_owned(),
            ));
        }
        if (self.source_root_hash == self.target_root_hash)
            != (self.relation == SemanticRelation::Equivalent)
        {
            return Err(ContractError::Invariant(
                "canonical model root equality must agree with equivalence".to_owned(),
            ));
        }
        Ok(())
    }
}

fn validate_root_hash(hash: &str) -> Result<(), ContractError> {
    let Some(hex) = hash.strip_prefix("blake3:") else {
        return Err(ContractError::Invariant(
            "model root hash must identify the blake3 algorithm".to_owned(),
        ));
    };
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ContractError::Invariant(
            "model root hash must contain 64 lowercase hexadecimal digits".to_owned(),
        ));
    }
    Ok(())
}

const MAX_DECLARED_ASSUMPTION_ENTRIES: usize = 64;
const MAX_EXPANSIONS_PER_KEY: usize = 32;
const MAX_WITNESS_ITEMS_PER_FIELD: usize = 128;

/// Declared field-subsumption edge (`narrower => broader`) within an explicit model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FieldSubsumption {
    /// Narrower field whose membership implies membership in `broader`.
    pub narrower: SearchField,
    /// Broader field containing matches from `narrower`.
    pub broader: SearchField,
}

/// Explicit assumptions governing conditional dialect semantic comparison.
///
/// No vocabulary hierarchy, truncation expansion, custom field mapping, or
/// proximity axiom is inferred unless declared here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeclaredSemanticsAssumptions {
    /// Declared `narrower => broader` field-subsumption edges.
    pub field_subsumptions: Vec<FieldSubsumption>,
    /// Bounded controlled-vocabulary explosion expansions keyed by `"{vocab}:{term}"` or `"{term}"`.
    pub vocabulary_expansions: BTreeMap<String, Vec<String>>,
    /// Bounded truncation expansions keyed by the truncated query term text.
    pub truncation_expansions: BTreeMap<String, Vec<String>>,
    /// Whether exact token-stream proximity predicates may be modelled under domain axioms.
    pub allow_exact_proximity_predicates: bool,
}

impl Default for DeclaredSemanticsAssumptions {
    fn default() -> Self {
        Self {
            field_subsumptions: vec![
                FieldSubsumption {
                    narrower: SearchField::Title,
                    broader: SearchField::TitleAbstract,
                },
                FieldSubsumption {
                    narrower: SearchField::Abstract,
                    broader: SearchField::TitleAbstract,
                },
            ],
            vocabulary_expansions: BTreeMap::new(),
            truncation_expansions: BTreeMap::new(),
            allow_exact_proximity_predicates: false,
        }
    }
}

fn validate_safe_text(value: &str, field: &'static str) -> Result<(), ContractError> {
    require_text(value, field)?;
    if value.chars().any(char::is_control) {
        return Err(ContractError::Invariant(format!(
            "{field} must not contain control characters"
        )));
    }
    Ok(())
}

fn validate_field_name(field: &SearchField) -> Result<(), ContractError> {
    if let SearchField::Custom(name) = field {
        require_text(name, "declared_assumptions.field_subsumptions.custom")?;
        if !name.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.' | '/')
        }) {
            return Err(ContractError::Invariant(
                "custom field names may contain only ASCII letters, digits, `_`, `-`, `.`, or `/`"
                    .to_owned(),
            ));
        }
    }
    Ok(())
}

fn validate_expansion_map(
    map: &BTreeMap<String, Vec<String>>,
    field: &'static str,
) -> Result<(), ContractError> {
    if map.len() > MAX_DECLARED_ASSUMPTION_ENTRIES {
        return Err(ContractError::Invariant(format!(
            "{field} exceeds maximum of {MAX_DECLARED_ASSUMPTION_ENTRIES} entries"
        )));
    }
    for (key, values) in map {
        validate_safe_text(key, field)?;
        if values.len() > MAX_EXPANSIONS_PER_KEY {
            return Err(ContractError::Invariant(format!(
                "{field} entry exceeds maximum of {MAX_EXPANSIONS_PER_KEY} expansions"
            )));
        }
        for value in values {
            validate_safe_text(value, field)?;
        }
    }
    Ok(())
}

impl Validate for DeclaredSemanticsAssumptions {
    fn validate(&self) -> Result<(), ContractError> {
        if self.field_subsumptions.len() > MAX_DECLARED_ASSUMPTION_ENTRIES {
            return Err(ContractError::Invariant(format!(
                "field_subsumptions exceeds maximum of {MAX_DECLARED_ASSUMPTION_ENTRIES} entries"
            )));
        }
        let mut seen = BTreeSet::new();
        for edge in &self.field_subsumptions {
            validate_field_name(&edge.narrower)?;
            validate_field_name(&edge.broader)?;
            let key = serde_json::to_string(&(&edge.narrower, &edge.broader)).map_err(|error| {
                ContractError::Invariant(format!(
                    "could not canonicalise field subsumption edge: {error}"
                ))
            })?;
            if !seen.insert(key) {
                return Err(ContractError::Invariant(
                    "field_subsumptions must not contain duplicate edges".to_owned(),
                ));
            }
        }
        validate_expansion_map(
            &self.vocabulary_expansions,
            "declared_assumptions.vocabulary_expansions",
        )?;
        validate_expansion_map(
            &self.truncation_expansions,
            "declared_assumptions.truncation_expansions",
        )?;
        Ok(())
    }
}

/// Reason a semantic comparison could not produce a proven relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnknownClassificationReason {
    /// Expression uses a construct outside the declared model.
    UnsupportedConstruct,
    /// Exploded controlled-vocabulary term lacks a declared expansion.
    UnmappedVocabularyExpansion,
    /// Truncated term lacks a declared finite expansion.
    UnmappedTruncationExpansion,
    /// Strategy carries limits/restrictions not modelled by the analyser.
    UnmodelledRestriction,
    /// Resource budget was exhausted before proof completion.
    BudgetExceeded,
    /// Input expressions, assumptions, or budget failed validation.
    InvalidInput,
    /// Term references a field scope not covered by declared assumptions.
    UnmappedFieldScope,
}

/// Five-way semantic comparison outcome under declared assumptions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SemanticClassification {
    /// Source and target match identical documents in the declared model.
    Equivalent,
    /// Target admits every source match plus additional matches.
    BroadenedSuperset,
    /// Source admits every target match plus additional matches.
    NarrowedSubset,
    /// Each query admits matches rejected by the other.
    Incomparable,
    /// Comparison could not be decided within the declared model and budgets.
    Unknown {
        /// Structured reason preventing proof.
        reason: UnknownClassificationReason,
        /// Safe diagnostic detail without sensitive data.
        detail: String,
    },
}

/// Deterministic synthetic document witness verified against both query ASTs.
///
/// This witness is constructed purely to demonstrate divergence inside the
/// declared model. It is not a retrieved provider record or live recall proof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RealizableDocumentWitness {
    /// Ordered title token sequence.
    pub title_tokens: Vec<String>,
    /// Ordered abstract token sequence.
    pub abstract_tokens: Vec<String>,
    /// Keyword terms attached to the synthetic document.
    pub keyword_tokens: Vec<String>,
    /// Controlled-vocabulary subject headings attached to the synthetic document.
    pub subject_headings: Vec<String>,
    /// Independently evaluated source match outcome.
    pub matched_source: bool,
    /// Independently evaluated target match outcome.
    pub matched_target: bool,
    /// Whether the witness passed independent realizability verification.
    pub realizability_verified: bool,
    /// Explicit claim boundary carried with the witness.
    pub claim_boundary: String,
}

impl Validate for RealizableDocumentWitness {
    fn validate(&self) -> Result<(), ContractError> {
        if !self.realizability_verified {
            return Err(ContractError::Invariant(
                "realizable document witness must be marked realizability_verified".to_owned(),
            ));
        }
        if self.matched_source == self.matched_target {
            return Err(ContractError::Invariant(
                "realizable document witness must separate source and target match outcomes"
                    .to_owned(),
            ));
        }
        validate_safe_text(&self.claim_boundary, "witness.claim_boundary")?;
        for (items, field) in [
            (&self.title_tokens, "witness.title_tokens"),
            (&self.abstract_tokens, "witness.abstract_tokens"),
            (&self.keyword_tokens, "witness.keyword_tokens"),
            (&self.subject_headings, "witness.subject_headings"),
        ] {
            if items.len() > MAX_WITNESS_ITEMS_PER_FIELD {
                return Err(ContractError::Invariant(format!(
                    "{field} exceeds maximum of {MAX_WITNESS_ITEMS_PER_FIELD} entries"
                )));
            }
            for item in items {
                validate_safe_text(item, field)?;
            }
        }
        Ok(())
    }
}

/// Complete comparison report under declared conditional dialect assumptions.
///
/// Even `Equivalent` never proves live database retrieval equivalence or
/// waives compiler loss warnings or expert-review requirements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeclaredModelComparisonReport {
    /// Model identifier governing this report.
    pub model: QueryEquivalenceModel,
    /// Explicit assumptions under which classification was evaluated.
    pub assumptions: DeclaredSemanticsAssumptions,
    /// Five-way comparison classification (including explicit `Unknown`).
    pub classification: SemanticClassification,
    /// Optional literal-field ROBDD proof when the query pair stays inside `LiteralFieldMembershipV1`.
    pub proof: Option<LiteralFieldModelProof>,
    /// Verified synthetic witness matched by source only.
    pub lost_witness: Option<RealizableDocumentWitness>,
    /// Verified synthetic witness matched by target only.
    pub added_witness: Option<RealizableDocumentWitness>,
    /// Resource usage when the bounded analyser executed.
    pub usage: Option<QueryEquivalenceUsage>,
    /// Explicit claim boundary carried with the report.
    pub claim_boundary: String,
}

impl Validate for DeclaredModelComparisonReport {
    fn validate(&self) -> Result<(), ContractError> {
        self.assumptions.validate()?;
        validate_safe_text(&self.claim_boundary, "comparison_report.claim_boundary")?;
        if let Some(proof) = &self.proof {
            proof.validate()?;
        }
        if let Some(witness) = &self.lost_witness {
            witness.validate()?;
            if !witness.matched_source || witness.matched_target {
                return Err(ContractError::Invariant(
                    "lost_witness must match source and reject target".to_owned(),
                ));
            }
        }
        if let Some(witness) = &self.added_witness {
            witness.validate()?;
            if witness.matched_source || !witness.matched_target {
                return Err(ContractError::Invariant(
                    "added_witness must reject source and match target".to_owned(),
                ));
            }
        }
        let expected_witnesses = match &self.classification {
            SemanticClassification::Equivalent => (false, false),
            SemanticClassification::BroadenedSuperset => (false, true),
            SemanticClassification::NarrowedSubset => (true, false),
            SemanticClassification::Incomparable => (true, true),
            SemanticClassification::Unknown { detail, .. } => {
                validate_safe_text(detail, "comparison_report.classification.detail")?;
                if self.proof.is_some() {
                    return Err(ContractError::Invariant(
                        "unknown classification must not attach a literal model proof".to_owned(),
                    ));
                }
                (false, false)
            }
        };
        if (self.lost_witness.is_some(), self.added_witness.is_some()) != expected_witnesses {
            return Err(ContractError::Invariant(
                "comparison classification must agree with attached lost/added witnesses"
                    .to_owned(),
            ));
        }
        Ok(())
    }
}
