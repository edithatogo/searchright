//! Candidate evidence for a bounded, explicitly declared Boolean query model.
//!
//! These types do not establish provider semantics, document realizability, or
//! expert-reviewed translation equivalence. They do not change a compiled
//! strategy's fidelity, loss report, or review requirements.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{ContractError, Validate, require_text};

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

/// The sole model currently supported by the bounded equivalence analyser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum QueryEquivalenceModel {
    /// Exact predicate-text identity and independent title/abstract membership.
    ///
    /// `TitleAbstract` is the union of these fields. No tokenisation, stemming,
    /// vocabulary, proximity, provider field mapping, or document theory is
    /// inferred. This is a candidate model, not a provider-conformance claim.
    LiteralFieldMembershipV1,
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
