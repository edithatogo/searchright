//! Independent non-BDD witness verification for declared dialect comparison reports.
//!
//! This module provides an independent AST interpreter over
//! [`RealizableDocumentWitness`] token streams and controlled-vocabulary
//! headings, plus end-to-end verification of [`DeclaredModelComparisonReport`]
//! classifications and witnesses.
//!
//! Verification proves internal consistency within the declared assumptions
//! model only; it never claims live database retrieval equivalence.

use std::collections::{BTreeSet, VecDeque};

use evidence_search_contracts::{
    ContractError, DeclaredModelComparisonReport, DeclaredSemanticsAssumptions, QueryExpr,
    RealizableDocumentWitness, SearchField, SearchTerm, SemanticClassification, SemanticRelation,
    Validate,
};
use evidence_search_core::evaluate_expr_on_witness;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ValidationError;

const MAX_WITNESS_ITEMS_PER_FIELD: usize = 128;

/// Summary of independent witness verification for a declared-model comparison report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WitnessVerificationSummary {
    /// Whether the report and all attached witnesses passed verification.
    pub valid: bool,
    /// Whether an attached `lost_witness` (source-only) was verified.
    pub lost_witness_checked: bool,
    /// Whether an attached `added_witness` (target-only) was verified.
    pub added_witness_checked: bool,
    /// Whether the report's classification matches its attached witnesses and proof.
    pub classification_consistent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextField {
    Title,
    Abstract,
    Keyword,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResolvedField {
    Text(TextField),
    SubjectHeading,
}

/// Independently evaluate a [`QueryExpr`] against a [`RealizableDocumentWitness`].
///
/// This is a direct, non-BDD AST interpreter over the witness's token vectors
/// and controlled-vocabulary headings under `assumptions`, matching the declared
/// dialect model's token, phrase, field-subsumption, vocabulary-explosion,
/// truncation, and exact-proximity semantics.
pub fn evaluate_witness_independently(
    expr: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    witness: &RealizableDocumentWitness,
) -> Result<bool, ValidationError> {
    assumptions.validate()?;
    validate_expr_iterative(expr)?;
    validate_witness_tokens(witness)?;
    eval_expr(expr, assumptions, witness)
}

/// Verify a [`DeclaredModelComparisonReport`] and any attached witnesses.
///
/// Validates the contract payload, confirms classification consistency,
/// independently evaluates any `lost_witness` or `added_witness` on both
/// `source` and `target`, and cross-checks agreement with
/// [`evaluate_expr_on_witness`]. Fails with [`ValidationError::Invariant`] on
/// any semantic mismatch or tampering.
pub fn verify_comparison_report(
    source: &QueryExpr,
    target: &QueryExpr,
    report: &DeclaredModelComparisonReport,
) -> Result<WitnessVerificationSummary, ValidationError> {
    report.validate()?;

    let expected_witnesses = match &report.classification {
        SemanticClassification::Equivalent => (false, false),
        SemanticClassification::BroadenedSuperset => (false, true),
        SemanticClassification::NarrowedSubset => (true, false),
        SemanticClassification::Incomparable => (true, true),
        SemanticClassification::Unknown { .. } => {
            if report.lost_witness.is_some() || report.added_witness.is_some() {
                return Err(ValidationError::Invariant(
                    "unknown classification must not attach lost or added witnesses".to_owned(),
                ));
            }
            return Ok(WitnessVerificationSummary {
                valid: true,
                lost_witness_checked: false,
                added_witness_checked: false,
                classification_consistent: true,
            });
        }
    };

    if (
        report.lost_witness.is_some(),
        report.added_witness.is_some(),
    ) != expected_witnesses
    {
        return Err(ValidationError::Invariant(
            "comparison classification disagrees with attached witnesses".to_owned(),
        ));
    }

    if let Some(proof) = &report.proof
        && !classification_matches_relation(&report.classification, proof.relation)
    {
        return Err(ValidationError::Invariant(
            "comparison classification disagrees with attached literal-field proof relation"
                .to_owned(),
        ));
    }

    let mut lost_witness_checked = false;
    if let Some(witness) = &report.lost_witness {
        verify_single_witness(source, target, &report.assumptions, witness, true, false)?;
        lost_witness_checked = true;
    }

    let mut added_witness_checked = false;
    if let Some(witness) = &report.added_witness {
        verify_single_witness(source, target, &report.assumptions, witness, false, true)?;
        added_witness_checked = true;
    }

    Ok(WitnessVerificationSummary {
        valid: true,
        lost_witness_checked,
        added_witness_checked,
        classification_consistent: true,
    })
}

fn verify_single_witness(
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    witness: &RealizableDocumentWitness,
    expected_source: bool,
    expected_target: bool,
) -> Result<(), ValidationError> {
    if !witness.realizability_verified {
        return Err(ValidationError::Invariant(
            "attached witness is not marked realizability_verified".to_owned(),
        ));
    }

    let indep_source = evaluate_witness_independently(source, assumptions, witness)?;
    let indep_target = evaluate_witness_independently(target, assumptions, witness)?;
    let core_source = evaluate_expr_on_witness(source, assumptions, witness)?;
    let core_target = evaluate_expr_on_witness(target, assumptions, witness)?;

    if (indep_source, indep_target) != (core_source, core_target) {
        return Err(ValidationError::Invariant(format!(
            "independent witness evaluation ({indep_source}, {indep_target}) disagreed with core evaluator ({core_source}, {core_target})"
        )));
    }

    if indep_source != expected_source || indep_target != expected_target {
        return Err(ValidationError::Invariant(format!(
            "witness evaluation ({indep_source}, {indep_target}) violated expected direction ({expected_source}, {expected_target})"
        )));
    }

    if witness.matched_source != indep_source || witness.matched_target != indep_target {
        return Err(ValidationError::Invariant(format!(
            "witness declared outcomes ({}, {}) disagreed with evaluated outcomes ({indep_source}, {indep_target})",
            witness.matched_source, witness.matched_target
        )));
    }

    Ok(())
}

const fn classification_matches_relation(
    classification: &SemanticClassification,
    relation: SemanticRelation,
) -> bool {
    matches!(
        (classification, relation),
        (
            SemanticClassification::Equivalent,
            SemanticRelation::Equivalent
        ) | (
            SemanticClassification::BroadenedSuperset,
            SemanticRelation::BroadenedSuperset
        ) | (
            SemanticClassification::NarrowedSubset,
            SemanticRelation::NarrowedSubset
        ) | (
            SemanticClassification::Incomparable,
            SemanticRelation::Incomparable
        )
    )
}

fn validate_witness_tokens(witness: &RealizableDocumentWitness) -> Result<(), ContractError> {
    for (items, field) in [
        (&witness.title_tokens, "witness.title_tokens"),
        (&witness.abstract_tokens, "witness.abstract_tokens"),
        (&witness.keyword_tokens, "witness.keyword_tokens"),
        (&witness.subject_headings, "witness.subject_headings"),
    ] {
        if items.len() > MAX_WITNESS_ITEMS_PER_FIELD {
            return Err(ContractError::Invariant(format!(
                "{field} exceeds maximum of {MAX_WITNESS_ITEMS_PER_FIELD} entries"
            )));
        }
        for item in items {
            if item.trim().is_empty() {
                return Err(ContractError::EmptyField(field));
            }
            if item.chars().any(char::is_control) {
                return Err(ContractError::Invariant(format!(
                    "{field} must not contain control characters"
                )));
            }
        }
    }
    Ok(())
}

fn validate_expr_iterative(expr: &QueryExpr) -> Result<(), ContractError> {
    let mut stack = vec![expr];
    while let Some(node) = stack.pop() {
        match node {
            QueryExpr::Term { term } => term.validate()?,
            QueryExpr::And { children } | QueryExpr::Or { children } => {
                if children.len() < 2 {
                    return Err(ContractError::Invariant(
                        "and/or expressions require at least two children".to_owned(),
                    ));
                }
                stack.extend(children.iter());
            }
            QueryExpr::Not { include, exclude } => {
                stack.push(exclude);
                stack.push(include);
            }
            QueryExpr::Proximity {
                left,
                right,
                distance,
                ..
            } => {
                if *distance == 0 {
                    return Err(ContractError::Invariant(
                        "proximity distance must be greater than zero".to_owned(),
                    ));
                }
                stack.push(right);
                stack.push(left);
            }
        }
    }
    Ok(())
}

fn eval_expr(
    expr: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    witness: &RealizableDocumentWitness,
) -> Result<bool, ValidationError> {
    match expr {
        QueryExpr::Term { term } => eval_term(term, assumptions, witness),
        QueryExpr::And { children } => {
            let mut all = true;
            for child in children {
                all &= eval_expr(child, assumptions, witness)?;
            }
            Ok(all)
        }
        QueryExpr::Or { children } => {
            let mut any = false;
            for child in children {
                any |= eval_expr(child, assumptions, witness)?;
            }
            Ok(any)
        }
        QueryExpr::Not { include, exclude } => {
            let inc = eval_expr(include, assumptions, witness)?;
            let exc = eval_expr(exclude, assumptions, witness)?;
            Ok(inc && !exc)
        }
        QueryExpr::Proximity {
            left,
            right,
            distance,
            ordered,
        } => eval_proximity(left, right, *distance, *ordered, assumptions, witness),
    }
}

fn eval_term(
    term: &SearchTerm,
    assumptions: &DeclaredSemanticsAssumptions,
    witness: &RealizableDocumentWitness,
) -> Result<bool, ValidationError> {
    if term.truncation && (term.vocabulary.is_some() || term.explode) {
        return Err(ValidationError::Invariant(
            "truncation cannot be combined with controlled-vocabulary explosion".to_owned(),
        ));
    }

    let resolved_fields = resolve_term_fields(term, assumptions)?;
    let mut text_fields = Vec::new();
    let mut check_subject_heading = false;

    for field in resolved_fields {
        match field {
            ResolvedField::Text(tf) => text_fields.push(tf),
            ResolvedField::SubjectHeading => check_subject_heading = true,
        }
    }

    let expanded_headings = if check_subject_heading {
        if term.explode {
            Some(expand_vocabulary(term, assumptions)?)
        } else if term.truncation {
            Some(expand_truncation(term, assumptions)?.to_vec())
        } else {
            Some(vec![canonical_heading(term)])
        }
    } else {
        None
    };

    let expanded_text_literals = if !text_fields.is_empty() && term.truncation {
        Some(expand_truncation(term, assumptions)?)
    } else {
        None
    };

    if let Some(headings) = expanded_headings
        && headings
            .iter()
            .any(|heading| witness.subject_headings.iter().any(|item| item == heading))
    {
        return Ok(true);
    }

    for text_field in text_fields {
        let tokens = witness_field_tokens(witness, text_field);
        if let Some(literals) = expanded_text_literals {
            for literal in literals {
                if token_matches(tokens, literal, term.phrase) {
                    return Ok(true);
                }
            }
        } else if token_matches(tokens, &term.text, term.phrase) {
            return Ok(true);
        }
    }

    Ok(false)
}

fn eval_proximity(
    left: &QueryExpr,
    right: &QueryExpr,
    distance: u16,
    ordered: bool,
    assumptions: &DeclaredSemanticsAssumptions,
    witness: &RealizableDocumentWitness,
) -> Result<bool, ValidationError> {
    if !assumptions.allow_exact_proximity_predicates {
        return Err(ValidationError::Invariant(
            "proximity predicates are disabled by declared assumptions".to_owned(),
        ));
    }

    let (QueryExpr::Term { term: left_term }, QueryExpr::Term { term: right_term }) = (left, right)
    else {
        return Err(ValidationError::Invariant(
            "proximity predicates require simple literal term operands".to_owned(),
        ));
    };

    for term in [left_term, right_term] {
        if term.vocabulary.is_some() || term.explode || term.truncation || term.phrase {
            return Err(ValidationError::Invariant(
                "proximity operands must be bare, non-truncated, non-vocabulary literal terms"
                    .to_owned(),
            ));
        }
    }

    let (Some(left_field), Some(right_field)) = (
        single_primitive_text_field(left_term),
        single_primitive_text_field(right_term),
    ) else {
        return Err(ValidationError::Invariant(
            "proximity operands must target a single primitive field (title, abstract, or keyword)"
                .to_owned(),
        ));
    };

    if left_field != right_field {
        return Err(ValidationError::Invariant(
            "proximity operands must share the exact same primitive field".to_owned(),
        ));
    }

    let left_resolved = resolve_term_fields(left_term, assumptions)?;
    let right_resolved = resolve_term_fields(right_term, assumptions)?;
    if left_resolved.len() != 1
        || right_resolved.len() != 1
        || left_resolved != right_resolved
        || !left_resolved.contains(&ResolvedField::Text(left_field))
    {
        return Err(ValidationError::Invariant(
            "proximity operand field must resolve uniquely to its declared primitive field"
                .to_owned(),
        ));
    }

    let tokens = witness_field_tokens(witness, left_field);
    let max_gap = usize::from(distance);
    let left_positions: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter_map(|(idx, tok)| (tok == &left_term.text).then_some(idx))
        .collect();
    let right_positions: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter_map(|(idx, tok)| (tok == &right_term.text).then_some(idx))
        .collect();

    for &i in &left_positions {
        for &j in &right_positions {
            if ordered {
                if i < j && (j - i - 1) <= max_gap {
                    return Ok(true);
                }
            } else if i != j && (i.abs_diff(j) - 1) <= max_gap {
                return Ok(true);
            }
        }
    }

    Ok(false)
}

fn token_matches(tokens: &[String], text: &str, phrase: bool) -> bool {
    if phrase {
        let quoted = format!("\"{text}\"");
        tokens.iter().any(|token| token == &quoted)
    } else {
        tokens.iter().any(|token| token == text)
    }
}

fn canonical_heading(term: &SearchTerm) -> String {
    match &term.vocabulary {
        Some(vocabulary) => format!("{vocabulary}:{}", term.text),
        None => term.text.clone(),
    }
}

fn single_primitive_text_field(term: &SearchTerm) -> Option<TextField> {
    match term.fields.as_slice() {
        [SearchField::Title] => Some(TextField::Title),
        [SearchField::Abstract] => Some(TextField::Abstract),
        [SearchField::Keyword] => Some(TextField::Keyword),
        _ => None,
    }
}

const fn as_primitive_field(field: &SearchField) -> Option<ResolvedField> {
    match field {
        SearchField::Title => Some(ResolvedField::Text(TextField::Title)),
        SearchField::Abstract => Some(ResolvedField::Text(TextField::Abstract)),
        SearchField::Keyword => Some(ResolvedField::Text(TextField::Keyword)),
        SearchField::SubjectHeading => Some(ResolvedField::SubjectHeading),
        SearchField::All
        | SearchField::TitleAbstract
        | SearchField::Author
        | SearchField::Journal
        | SearchField::Identifier
        | SearchField::Custom(_) => None,
    }
}

const fn witness_field_tokens(witness: &RealizableDocumentWitness, field: TextField) -> &[String] {
    match field {
        TextField::Title => witness.title_tokens.as_slice(),
        TextField::Abstract => witness.abstract_tokens.as_slice(),
        TextField::Keyword => witness.keyword_tokens.as_slice(),
    }
}

fn resolve_term_fields(
    term: &SearchTerm,
    assumptions: &DeclaredSemanticsAssumptions,
) -> Result<Vec<ResolvedField>, ValidationError> {
    if term.vocabulary.is_some() {
        return Ok(vec![ResolvedField::SubjectHeading]);
    }
    let fields = if term.fields.is_empty() {
        vec![SearchField::All]
    } else {
        term.fields.clone()
    };
    let mut resolved = Vec::new();
    for field in &fields {
        for item in resolve_single_field(field, assumptions)? {
            if !resolved.contains(&item) {
                resolved.push(item);
            }
        }
    }
    Ok(resolved)
}

fn resolve_single_field(
    field: &SearchField,
    assumptions: &DeclaredSemanticsAssumptions,
) -> Result<Vec<ResolvedField>, ValidationError> {
    let mut visited = vec![field.clone()];
    let mut queue = VecDeque::from([field.clone()]);
    let mut resolved = Vec::new();

    while let Some(current) = queue.pop_front() {
        if let Some(primitive) = as_primitive_field(&current)
            && !resolved.contains(&primitive)
        {
            resolved.push(primitive);
        }
        if matches!(current, SearchField::TitleAbstract) {
            for implied in [SearchField::Title, SearchField::Abstract] {
                if !visited.contains(&implied) {
                    visited.push(implied.clone());
                    queue.push_back(implied);
                }
            }
        }
        for edge in &assumptions.field_subsumptions {
            if edge.broader == current && !visited.contains(&edge.narrower) {
                visited.push(edge.narrower.clone());
                queue.push_back(edge.narrower.clone());
            }
        }
    }

    if resolved.is_empty() {
        return Err(ValidationError::Invariant(format!(
            "field scope {field:?} has no declared mapping to primitive fields"
        )));
    }
    Ok(resolved)
}

fn expand_vocabulary(
    term: &SearchTerm,
    assumptions: &DeclaredSemanticsAssumptions,
) -> Result<Vec<String>, ValidationError> {
    let root = canonical_heading(term);
    if !assumptions.vocabulary_expansions.contains_key(&root) {
        return Err(ValidationError::Invariant(format!(
            "controlled-vocabulary term `{root}` has no declared expansion"
        )));
    }
    let mut visited = BTreeSet::from([root.clone()]);
    let mut queue = VecDeque::from([root]);
    while let Some(current) = queue.pop_front() {
        if let Some(children) = assumptions.vocabulary_expansions.get(&current) {
            for child in children {
                if visited.insert(child.clone()) {
                    queue.push_back(child.clone());
                }
            }
        }
    }
    Ok(visited.into_iter().collect())
}

fn expand_truncation<'a>(
    term: &SearchTerm,
    assumptions: &'a DeclaredSemanticsAssumptions,
) -> Result<&'a [String], ValidationError> {
    assumptions
        .truncation_expansions
        .get(&term.text)
        .map(Vec::as_slice)
        .ok_or_else(|| {
            ValidationError::Invariant(format!(
                "truncated term `{}` has no declared expansion",
                term.text
            ))
        })
}
