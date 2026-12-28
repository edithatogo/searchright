//! Bounded declared-assumptions dialect model and realizable witness synthesis.
//!
//! # Token and phrase matching convention
//!
//! Both [`analyze_declared_query_model`] and [`evaluate_expr_on_witness`]
//! evaluate text fields (`Title`, `Abstract`, `Keyword`) against exact token
//! entries in [`RealizableDocumentWitness`] using the following convention:
//!
//! - Unquoted terms (`phrase: false`) match an exact element `term.text` in the
//!   resolved field's token vector (`title_tokens`, `abstract_tokens`, or
//!   `keyword_tokens`).
//! - Quoted phrases (`phrase: true`) match an exact element wrapped in ASCII
//!   double quotes (`format!("\"{}\"", term.text)`) in the resolved field's
//!   token vector. Wrapping all phrase terms uniformly keeps single-word phrases
//!   (`"alpha"`) and multi-word phrases (`"alpha beta"`) distinct from bare
//!   unquoted tokens (`alpha` and `alpha beta`).
//! - Controlled-vocabulary terms (`term.vocabulary.is_some()` or
//!   `SearchField::SubjectHeading`) use canonical heading strings
//!   `"{vocab}:{text}"` when `vocabulary` is `Some(vocab)`, or `"{text}"` when
//!   `vocabulary` is `None`, matched against `subject_headings` regardless of
//!   `term.phrase`.
//! - Exact proximity predicates (`QueryExpr::Proximity`) require
//!   `assumptions.allow_exact_proximity_predicates == true` and two simple
//!   literal `Term` leaves (`vocabulary.is_none()`, `!explode`, `!truncation`,
//!   `!phrase`) sharing the same single primitive field (`Title`, `Abstract`, or
//!   `Keyword`). For token positions `(i, j)` in that field's token stream,
//!   ordered proximity holds when `i < j && (j - i - 1) <= usize::from(distance)`
//!   and unordered proximity holds when
//!   `i != j && (i.abs_diff(j) - 1) <= usize::from(distance)`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use evidence_search_contracts::{
    ContractError, DeclaredModelComparisonReport, DeclaredSemanticsAssumptions,
    QueryEquivalenceModel, QueryEquivalenceUsage, QueryExpr, RealizableDocumentWitness,
    SearchField, SearchTerm, SemanticClassification, SemanticRelation, UnknownClassificationReason,
    Validate,
};

use crate::bdd::{BddArena, BinaryOperation};
use crate::equivalence::{QueryEquivalenceBudget, QueryEquivalenceError, WorkBudget};

/// Explicit claim boundary attached to every declared-model report and witness.
pub(crate) const CLAIM_BOUNDARY: &str =
    "Declared model proof only; not proof of live database retrieval equivalence.";

const MAX_WITNESS_ITEMS_PER_FIELD: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum TextField {
    Title,
    Abstract,
    Keyword,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ResolvedField {
    Text(TextField),
    SubjectHeading,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum DeclaredPredicate {
    Text {
        field: TextField,
        text: String,
        is_phrase: bool,
    },
    SubjectHeading {
        heading: String,
    },
    Proximity {
        field: TextField,
        left: String,
        right: String,
        distance: u16,
        ordered: bool,
    },
}

#[derive(Debug, Clone)]
enum ModelFailure {
    InvalidInput(String),
    BudgetExceeded(String),
    UnmappedFieldScope(String),
    UnmappedVocabularyExpansion(String),
    UnmappedTruncationExpansion(String),
    UnsupportedConstruct(String),
}

impl ModelFailure {
    fn from_equivalence_error(error: &QueryEquivalenceError) -> Self {
        match error {
            QueryEquivalenceError::BudgetExceeded { .. } => Self::BudgetExceeded(error.to_string()),
            QueryEquivalenceError::InvalidBudget { .. } | QueryEquivalenceError::Contract(_) => {
                Self::InvalidInput(error.to_string())
            }
            QueryEquivalenceError::Unsupported { .. } | QueryEquivalenceError::Invariant(_) => {
                Self::UnsupportedConstruct(error.to_string())
            }
        }
    }

    fn into_reason_and_detail(self) -> (UnknownClassificationReason, String) {
        match self {
            Self::InvalidInput(detail) => (UnknownClassificationReason::InvalidInput, detail),
            Self::BudgetExceeded(detail) => (UnknownClassificationReason::BudgetExceeded, detail),
            Self::UnmappedFieldScope(detail) => {
                (UnknownClassificationReason::UnmappedFieldScope, detail)
            }
            Self::UnmappedVocabularyExpansion(detail) => (
                UnknownClassificationReason::UnmappedVocabularyExpansion,
                detail,
            ),
            Self::UnmappedTruncationExpansion(detail) => (
                UnknownClassificationReason::UnmappedTruncationExpansion,
                detail,
            ),
            Self::UnsupportedConstruct(detail) => {
                (UnknownClassificationReason::UnsupportedConstruct, detail)
            }
        }
    }
}

pub(crate) fn unknown_report(
    assumptions: &DeclaredSemanticsAssumptions,
    reason: UnknownClassificationReason,
    detail: String,
) -> DeclaredModelComparisonReport {
    DeclaredModelComparisonReport {
        model: QueryEquivalenceModel::DeclaredDialectPredicateV1,
        assumptions: assumptions.clone(),
        classification: SemanticClassification::Unknown { reason, detail },
        proof: None,
        lost_witness: None,
        added_witness: None,
        usage: None,
        claim_boundary: CLAIM_BOUNDARY.to_owned(),
    }
}

fn fail_report(
    assumptions: &DeclaredSemanticsAssumptions,
    failure: ModelFailure,
) -> DeclaredModelComparisonReport {
    let (reason, detail) = failure.into_reason_and_detail();
    unknown_report(assumptions, reason, detail)
}

/// Compare two portable query expressions under explicit declared assumptions.
///
/// Always fails closed to `SemanticClassification::Unknown` on invalid inputs,
/// exhausted budgets, unmapped field scopes, missing vocabulary/truncation
/// expansions, unsupported constructs, or unverifiable witnesses. Even an
/// `Equivalent` classification never proves live database retrieval equivalence.
///
/// Witness token matching follows the module-level convention: unquoted terms
/// (`phrase: false`) match exact tokens `"<text>"`, quoted phrases
/// (`phrase: true`) match exact double-quoted tokens `"\"<text>\""`, and
/// controlled-vocabulary terms match canonical `"{vocab}:{text}"` (or
/// `"{text}"` when `vocabulary` is `None`) in `subject_headings`.
#[must_use]
pub fn analyze_declared_query_model(
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    budget: QueryEquivalenceBudget,
) -> DeclaredModelComparisonReport {
    if let Err(error) = budget.validate() {
        return fail_report(assumptions, ModelFailure::from_equivalence_error(&error));
    }
    if let Err(error) = assumptions.validate() {
        return fail_report(assumptions, ModelFailure::InvalidInput(error.to_string()));
    }

    let mut work = WorkBudget::new(budget.max_work_units);
    let (input_nodes, input_text_bytes) =
        match validate_and_bound_inputs(source, target, budget, &mut work) {
            Ok(counts) => counts,
            Err(failure) => return fail_report(assumptions, failure),
        };

    let variables = match collect_variables(source, target, assumptions, budget, &mut work) {
        Ok(vars) => vars,
        Err(failure) => return fail_report(assumptions, failure),
    };

    let mut arena = BddArena::new(budget.max_bdd_nodes);
    let source_bdd = match lower_expr(source, &variables, assumptions, &mut arena, &mut work) {
        Ok(root) => root,
        Err(failure) => return fail_report(assumptions, failure),
    };
    let target_bdd = match lower_expr(target, &variables, assumptions, &mut arena, &mut work) {
        Ok(root) => root,
        Err(failure) => return fail_report(assumptions, failure),
    };

    let domain_bdd = match build_domain_bdd(&variables, &mut arena, &mut work) {
        Ok(root) => root,
        Err(failure) => return fail_report(assumptions, failure),
    };

    let source_eff = match arena.apply(BinaryOperation::And, source_bdd, domain_bdd, &mut work) {
        Ok(root) => root,
        Err(error) => {
            return fail_report(assumptions, ModelFailure::from_equivalence_error(&error));
        }
    };
    let target_eff = match arena.apply(BinaryOperation::And, target_bdd, domain_bdd, &mut work) {
        Ok(root) => root,
        Err(error) => {
            return fail_report(assumptions, ModelFailure::from_equivalence_error(&error));
        }
    };

    let lost_bdd = match arena.apply(
        BinaryOperation::Difference,
        source_eff,
        target_eff,
        &mut work,
    ) {
        Ok(root) => root,
        Err(error) => {
            return fail_report(assumptions, ModelFailure::from_equivalence_error(&error));
        }
    };
    let added_bdd = match arena.apply(
        BinaryOperation::Difference,
        target_eff,
        source_eff,
        &mut work,
    ) {
        Ok(root) => root,
        Err(error) => {
            return fail_report(assumptions, ModelFailure::from_equivalence_error(&error));
        }
    };

    let lost_assignment = match arena.first_assignment(lost_bdd, variables.len(), &mut work) {
        Ok(assignment) => assignment,
        Err(error) => {
            return fail_report(assumptions, ModelFailure::from_equivalence_error(&error));
        }
    };
    let added_assignment = match arena.first_assignment(added_bdd, variables.len(), &mut work) {
        Ok(assignment) => assignment,
        Err(error) => {
            return fail_report(assumptions, ModelFailure::from_equivalence_error(&error));
        }
    };

    let lost_witness = match lost_assignment {
        Some(values) => match synthesize_and_verify_witness(
            source,
            target,
            assumptions,
            &variables,
            &values,
            true,
            false,
            &mut work,
        ) {
            Ok(witness) => Some(witness),
            Err(failure) => return fail_report(assumptions, failure),
        },
        None => None,
    };

    let added_witness = match added_assignment {
        Some(values) => match synthesize_and_verify_witness(
            source,
            target,
            assumptions,
            &variables,
            &values,
            false,
            true,
            &mut work,
        ) {
            Ok(witness) => Some(witness),
            Err(failure) => return fail_report(assumptions, failure),
        },
        None => None,
    };

    let classification = match (lost_witness.is_some(), added_witness.is_some()) {
        (false, false) => SemanticClassification::Equivalent,
        (false, true) => SemanticClassification::BroadenedSuperset,
        (true, false) => SemanticClassification::NarrowedSubset,
        (true, true) => SemanticClassification::Incomparable,
    };

    let proof = if stays_in_literal_field_membership_v1(source, target, assumptions) {
        match crate::analyze_query_equivalence(source, target, budget) {
            Ok(proof) => {
                if !classification_matches_relation(&classification, proof.relation) {
                    return fail_report(
                        assumptions,
                        ModelFailure::UnsupportedConstruct(
                            "literal-field proof disagreed with declared model classification"
                                .to_owned(),
                        ),
                    );
                }
                Some(proof)
            }
            Err(_) => None,
        }
    } else {
        None
    };

    let report = DeclaredModelComparisonReport {
        model: QueryEquivalenceModel::DeclaredDialectPredicateV1,
        assumptions: assumptions.clone(),
        classification,
        proof,
        lost_witness,
        added_witness,
        usage: Some(QueryEquivalenceUsage {
            input_nodes,
            input_text_bytes,
            variables: variables.len(),
            bdd_nodes: arena.node_count(),
            work_units: work.used(),
        }),
        claim_boundary: CLAIM_BOUNDARY.to_owned(),
    };

    if let Err(error) = report.validate() {
        return fail_report(
            assumptions,
            ModelFailure::UnsupportedConstruct(format!(
                "comparison report invariant failed: {error}"
            )),
        );
    }

    report
}

/// Evaluate a query expression directly against a [`RealizableDocumentWitness`].
///
/// Evaluates the expression AST directly over `witness`'s token vectors and
/// `subject_headings` without constructing BDDs.
///
/// Token matching follows the module-level convention:
/// - `phrase: false` matches exact element `term.text` in the field token vector.
/// - `phrase: true` matches exact element `format!("\"{}\"", term.text)` in the
///   field token vector.
/// - `SubjectHeading` matches canonical `"{vocab}:{text}"` (or `"{text}"` when
///   `vocabulary` is `None`) in `witness.subject_headings`.
/// - `Proximity` requires `assumptions.allow_exact_proximity_predicates` and
///   simple literal `Term` leaves sharing one single primitive text field,
///   checking `i < j && (j - i - 1) <= distance` (ordered) or
///   `i != j && (i.abs_diff(j) - 1) <= distance` (unordered).
///
/// Fails closed with `Err(QueryEquivalenceError::Unsupported { .. })` on
/// unmapped field scopes, missing vocabulary/truncation expansions, or
/// disabled/unsupported proximity constructs.
pub fn evaluate_expr_on_witness(
    expr: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    witness: &RealizableDocumentWitness,
) -> Result<bool, QueryEquivalenceError> {
    assumptions.validate()?;
    validate_expr_iterative(expr)?;
    validate_witness_tokens(witness)?;
    eval_expr_on_witness_inner(expr, assumptions, witness)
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
                for child in children {
                    stack.push(child);
                }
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

fn validate_and_bound_inputs(
    source: &QueryExpr,
    target: &QueryExpr,
    budget: QueryEquivalenceBudget,
    work: &mut WorkBudget,
) -> Result<(usize, usize), ModelFailure> {
    let mut pending = vec![(target, 1_usize), (source, 1_usize)];
    let mut nodes = 0_usize;
    let mut text_bytes = 0_usize;

    while let Some((expr, depth)) = pending.pop() {
        work.charge()
            .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
        nodes += 1;
        if nodes + pending.len() > budget.max_input_nodes {
            return Err(ModelFailure::BudgetExceeded(format!(
                "input_nodes budget of {} exhausted",
                budget.max_input_nodes
            )));
        }
        if depth > budget.max_depth {
            return Err(ModelFailure::BudgetExceeded(format!(
                "depth budget of {} exhausted",
                budget.max_depth
            )));
        }

        match expr {
            QueryExpr::Term { term } => {
                if term.text.len() > budget.max_input_text_bytes - text_bytes {
                    return Err(ModelFailure::BudgetExceeded(format!(
                        "input_text_bytes budget of {} exhausted",
                        budget.max_input_text_bytes
                    )));
                }
                text_bytes += term.text.len();
                work.charge_text(term.text.len())
                    .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
                term.validate()
                    .map_err(|err| ModelFailure::InvalidInput(err.to_string()))?;
            }
            QueryExpr::And { children } | QueryExpr::Or { children } => {
                if children.len() < 2 {
                    return Err(ModelFailure::InvalidInput(
                        "Boolean groups require at least two children".to_owned(),
                    ));
                }
                if children.len() > budget.max_input_nodes - nodes - pending.len() {
                    return Err(ModelFailure::BudgetExceeded(format!(
                        "input_nodes budget of {} exhausted",
                        budget.max_input_nodes
                    )));
                }
                pending.extend(children.iter().rev().map(|child| (child, depth + 1)));
            }
            QueryExpr::Not { include, exclude } => {
                if 2 > budget.max_input_nodes - nodes - pending.len() {
                    return Err(ModelFailure::BudgetExceeded(format!(
                        "input_nodes budget of {} exhausted",
                        budget.max_input_nodes
                    )));
                }
                pending.push((exclude, depth + 1));
                pending.push((include, depth + 1));
            }
            QueryExpr::Proximity {
                left,
                right,
                distance,
                ..
            } => {
                if *distance == 0 {
                    return Err(ModelFailure::InvalidInput(
                        "proximity distance must be greater than zero".to_owned(),
                    ));
                }
                if 2 > budget.max_input_nodes - nodes - pending.len() {
                    return Err(ModelFailure::BudgetExceeded(format!(
                        "input_nodes budget of {} exhausted",
                        budget.max_input_nodes
                    )));
                }
                pending.push((right, depth + 1));
                pending.push((left, depth + 1));
            }
        }
    }

    Ok((nodes, text_bytes))
}

fn collect_variables(
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    budget: QueryEquivalenceBudget,
    work: &mut WorkBudget,
) -> Result<Vec<DeclaredPredicate>, ModelFailure> {
    let mut variables = BTreeSet::new();
    let mut pending = vec![target, source];

    while let Some(expr) = pending.pop() {
        work.charge()
            .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
        match expr {
            QueryExpr::Term { term } => {
                for predicate in term_predicates(term, assumptions, Some(work))? {
                    variables.insert(predicate);
                    if variables.len() > budget.max_variables {
                        return Err(ModelFailure::BudgetExceeded(format!(
                            "variables budget of {} exhausted",
                            budget.max_variables
                        )));
                    }
                }
            }
            QueryExpr::And { children } | QueryExpr::Or { children } => {
                pending.extend(children.iter().rev());
            }
            QueryExpr::Not { include, exclude } => {
                pending.push(exclude);
                pending.push(include);
            }
            QueryExpr::Proximity {
                left,
                right,
                distance,
                ordered,
            } => {
                let (field, left_text, right_text) =
                    validate_and_resolve_proximity(left, right, assumptions)?;
                let (canon_left, canon_right) =
                    canonical_proximity_endpoints(left_text.clone(), right_text.clone(), *ordered);
                for predicate in [
                    DeclaredPredicate::Proximity {
                        field,
                        left: canon_left,
                        right: canon_right,
                        distance: *distance,
                        ordered: *ordered,
                    },
                    DeclaredPredicate::Text {
                        field,
                        text: left_text,
                        is_phrase: false,
                    },
                    DeclaredPredicate::Text {
                        field,
                        text: right_text,
                        is_phrase: false,
                    },
                ] {
                    variables.insert(predicate);
                    if variables.len() > budget.max_variables {
                        return Err(ModelFailure::BudgetExceeded(format!(
                            "variables budget of {} exhausted",
                            budget.max_variables
                        )));
                    }
                }
            }
        }
    }

    Ok(order_variables_by_proximity_cluster(variables))
}

fn find_cluster_root(
    parent: &BTreeMap<(TextField, String), (TextField, String)>,
    key: &(TextField, String),
) -> (TextField, String) {
    let mut current = key.clone();
    for _ in 0..parent.len() {
        let Some(next) = parent.get(&current) else {
            break;
        };
        if next == &current {
            break;
        }
        current = next.clone();
    }
    current
}

fn order_variables_by_proximity_cluster(
    variables: BTreeSet<DeclaredPredicate>,
) -> Vec<DeclaredPredicate> {
    let mut parent: BTreeMap<(TextField, String), (TextField, String)> = BTreeMap::new();
    for predicate in &variables {
        match predicate {
            DeclaredPredicate::Text {
                field,
                text,
                is_phrase: false,
            } => {
                let key = (*field, text.clone());
                parent.entry(key.clone()).or_insert(key);
            }
            DeclaredPredicate::Proximity {
                field, left, right, ..
            } => {
                let left_key = (*field, left.clone());
                let right_key = (*field, right.clone());
                parent.entry(left_key.clone()).or_insert(left_key);
                parent.entry(right_key.clone()).or_insert(right_key);
            }
            DeclaredPredicate::Text {
                is_phrase: true, ..
            }
            | DeclaredPredicate::SubjectHeading { .. } => {}
        }
    }

    for predicate in &variables {
        if let DeclaredPredicate::Proximity {
            field, left, right, ..
        } = predicate
        {
            let root_left = find_cluster_root(&parent, &(*field, left.clone()));
            let root_right = find_cluster_root(&parent, &(*field, right.clone()));
            if root_left != root_right {
                let (keep, merge) = if root_left < root_right {
                    (root_left, root_right)
                } else {
                    (root_right, root_left)
                };
                parent.insert(merge, keep);
            }
        }
    }

    let mut ordered = variables.into_iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| {
        let key_for = |predicate: &DeclaredPredicate| match predicate {
            DeclaredPredicate::SubjectHeading { .. } => (0_u8, None, String::new()),
            DeclaredPredicate::Text {
                field,
                text,
                is_phrase: false,
            } => {
                let root = find_cluster_root(&parent, &(*field, text.clone()));
                (1_u8, Some(*field), root.1)
            }
            DeclaredPredicate::Text {
                field,
                text,
                is_phrase: true,
            } => (1_u8, Some(*field), text.clone()),
            DeclaredPredicate::Proximity { field, left, .. } => {
                let root = find_cluster_root(&parent, &(*field, left.clone()));
                (1_u8, Some(*field), root.1)
            }
        };
        key_for(left)
            .cmp(&key_for(right))
            .then_with(|| left.cmp(right))
    });
    ordered
}

fn canonical_heading(term: &SearchTerm) -> String {
    match &term.vocabulary {
        Some(vocabulary) => format!("{vocabulary}:{}", term.text),
        None => term.text.clone(),
    }
}

fn canonical_proximity_endpoints(left: String, right: String, ordered: bool) -> (String, String) {
    if ordered || left <= right {
        (left, right)
    } else {
        (right, left)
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

fn resolve_single_field(
    field: &SearchField,
    assumptions: &DeclaredSemanticsAssumptions,
) -> Result<BTreeSet<ResolvedField>, ModelFailure> {
    let mut visited: Vec<SearchField> = vec![field.clone()];
    let mut queue: VecDeque<SearchField> = VecDeque::from([field.clone()]);
    let mut resolved = BTreeSet::new();

    while let Some(current) = queue.pop_front() {
        if let Some(primitive) = as_primitive_field(&current) {
            resolved.insert(primitive);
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
        return Err(ModelFailure::UnmappedFieldScope(format!(
            "field scope {field:?} has no declared mapping to primitive fields"
        )));
    }
    Ok(resolved)
}

fn resolve_term_fields(
    term: &SearchTerm,
    assumptions: &DeclaredSemanticsAssumptions,
) -> Result<BTreeSet<ResolvedField>, ModelFailure> {
    if term.vocabulary.is_some() {
        return Ok(BTreeSet::from([ResolvedField::SubjectHeading]));
    }
    let fields = if term.fields.is_empty() {
        vec![SearchField::All]
    } else {
        term.fields.clone()
    };
    let mut resolved = BTreeSet::new();
    for field in &fields {
        resolved.extend(resolve_single_field(field, assumptions)?);
    }
    Ok(resolved)
}

fn expand_vocabulary(
    term: &SearchTerm,
    assumptions: &DeclaredSemanticsAssumptions,
    mut work: Option<&mut WorkBudget>,
) -> Result<Vec<String>, ModelFailure> {
    let root = canonical_heading(term);
    if !assumptions.vocabulary_expansions.contains_key(&root) {
        return Err(ModelFailure::UnmappedVocabularyExpansion(format!(
            "controlled-vocabulary term `{root}` has no declared expansion"
        )));
    }
    let mut visited = BTreeSet::from([root.clone()]);
    let mut queue = VecDeque::from([root]);
    while let Some(current) = queue.pop_front() {
        if let Some(budget) = work.as_deref_mut() {
            budget
                .charge()
                .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
        }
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
) -> Result<&'a [String], ModelFailure> {
    assumptions
        .truncation_expansions
        .get(&term.text)
        .map(Vec::as_slice)
        .ok_or_else(|| {
            ModelFailure::UnmappedTruncationExpansion(format!(
                "truncated term `{}` has no declared expansion",
                term.text
            ))
        })
}

fn term_predicates(
    term: &SearchTerm,
    assumptions: &DeclaredSemanticsAssumptions,
    mut work: Option<&mut WorkBudget>,
) -> Result<Vec<DeclaredPredicate>, ModelFailure> {
    if term.truncation && (term.vocabulary.is_some() || term.explode) {
        return Err(ModelFailure::UnsupportedConstruct(
            "truncation cannot be combined with controlled-vocabulary explosion".to_owned(),
        ));
    }

    let resolved_fields = resolve_term_fields(term, assumptions)?;
    let mut predicates = Vec::new();

    for field in resolved_fields {
        match field {
            ResolvedField::SubjectHeading => {
                if term.explode {
                    let expanded = expand_vocabulary(term, assumptions, work.as_deref_mut())?;
                    for heading in expanded {
                        predicates.push(DeclaredPredicate::SubjectHeading { heading });
                    }
                } else if term.truncation {
                    for literal in expand_truncation(term, assumptions)? {
                        predicates.push(DeclaredPredicate::SubjectHeading {
                            heading: literal.clone(),
                        });
                    }
                } else {
                    predicates.push(DeclaredPredicate::SubjectHeading {
                        heading: canonical_heading(term),
                    });
                }
            }
            ResolvedField::Text(text_field) => {
                if term.truncation {
                    for literal in expand_truncation(term, assumptions)? {
                        predicates.push(DeclaredPredicate::Text {
                            field: text_field,
                            text: literal.clone(),
                            is_phrase: term.phrase,
                        });
                    }
                } else {
                    predicates.push(DeclaredPredicate::Text {
                        field: text_field,
                        text: term.text.clone(),
                        is_phrase: term.phrase,
                    });
                }
            }
        }
    }

    Ok(predicates)
}

fn validate_and_resolve_proximity(
    left: &QueryExpr,
    right: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
) -> Result<(TextField, String, String), ModelFailure> {
    if !assumptions.allow_exact_proximity_predicates {
        return Err(ModelFailure::UnsupportedConstruct(
            "proximity predicates are disabled by declared assumptions".to_owned(),
        ));
    }

    let (QueryExpr::Term { term: left_term }, QueryExpr::Term { term: right_term }) = (left, right)
    else {
        return Err(ModelFailure::UnsupportedConstruct(
            "proximity predicates require simple literal term operands".to_owned(),
        ));
    };

    for term in [left_term, right_term] {
        if term.vocabulary.is_some() || term.explode || term.truncation || term.phrase {
            return Err(ModelFailure::UnsupportedConstruct(
                "proximity operands must be bare, non-truncated, non-vocabulary literal terms"
                    .to_owned(),
            ));
        }
    }

    let extract_single_text_field = |term: &SearchTerm| -> Option<TextField> {
        match term.fields.as_slice() {
            [SearchField::Title] => Some(TextField::Title),
            [SearchField::Abstract] => Some(TextField::Abstract),
            [SearchField::Keyword] => Some(TextField::Keyword),
            _ => None,
        }
    };

    let (Some(left_field), Some(right_field)) = (
        extract_single_text_field(left_term),
        extract_single_text_field(right_term),
    ) else {
        return Err(ModelFailure::UnsupportedConstruct(
            "proximity operands must target a single primitive field (title, abstract, or keyword)"
                .to_owned(),
        ));
    };

    if left_field != right_field {
        return Err(ModelFailure::UnsupportedConstruct(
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
        return Err(ModelFailure::UnsupportedConstruct(
            "proximity operand field must resolve uniquely to its declared primitive field"
                .to_owned(),
        ));
    }

    Ok((left_field, left_term.text.clone(), right_term.text.clone()))
}

fn predicate_index(
    predicate: &DeclaredPredicate,
    variables: &[DeclaredPredicate],
) -> Result<usize, ModelFailure> {
    variables
        .iter()
        .position(|item| item == predicate)
        .ok_or_else(|| {
            ModelFailure::UnsupportedConstruct(
                "missing preflight predicate in variable order".to_owned(),
            )
        })
}

fn lower_expr(
    expr: &QueryExpr,
    variables: &[DeclaredPredicate],
    assumptions: &DeclaredSemanticsAssumptions,
    arena: &mut BddArena,
    work: &mut WorkBudget,
) -> Result<usize, ModelFailure> {
    work.charge()
        .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
    match expr {
        QueryExpr::Term { term } => {
            let mut root = BddArena::FALSE;
            for predicate in term_predicates(term, assumptions, Some(work))? {
                let index = predicate_index(&predicate, variables)?;
                let atom = arena
                    .variable(index, work)
                    .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
                root = arena
                    .apply(BinaryOperation::Or, root, atom, work)
                    .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
            }
            Ok(root)
        }
        QueryExpr::And { children } | QueryExpr::Or { children } => {
            let (operation, mut root) = if matches!(expr, QueryExpr::And { .. }) {
                (BinaryOperation::And, BddArena::TRUE)
            } else {
                (BinaryOperation::Or, BddArena::FALSE)
            };
            for child in children {
                let child_root = lower_expr(child, variables, assumptions, arena, work)?;
                root = arena
                    .apply(operation, root, child_root, work)
                    .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
            }
            Ok(root)
        }
        QueryExpr::Not { include, exclude } => {
            let include_root = lower_expr(include, variables, assumptions, arena, work)?;
            let exclude_root = lower_expr(exclude, variables, assumptions, arena, work)?;
            arena
                .apply(
                    BinaryOperation::Difference,
                    include_root,
                    exclude_root,
                    work,
                )
                .map_err(|err| ModelFailure::from_equivalence_error(&err))
        }
        QueryExpr::Proximity {
            left,
            right,
            distance,
            ordered,
        } => {
            let (field, left_text, right_text) =
                validate_and_resolve_proximity(left, right, assumptions)?;
            let (canon_left, canon_right) =
                canonical_proximity_endpoints(left_text, right_text, *ordered);
            let predicate = DeclaredPredicate::Proximity {
                field,
                left: canon_left,
                right: canon_right,
                distance: *distance,
                ordered: *ordered,
            };
            let index = predicate_index(&predicate, variables)?;
            arena
                .variable(index, work)
                .map_err(|err| ModelFailure::from_equivalence_error(&err))
        }
    }
}

fn conjoin_implication(
    domain_bdd: &mut usize,
    antecedent: usize,
    consequent: usize,
    arena: &mut BddArena,
    work: &mut WorkBudget,
) -> Result<(), ModelFailure> {
    let counterexample = arena
        .apply(BinaryOperation::Difference, antecedent, consequent, work)
        .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
    let axiom = arena
        .apply(
            BinaryOperation::Difference,
            BddArena::TRUE,
            counterexample,
            work,
        )
        .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
    *domain_bdd = arena
        .apply(BinaryOperation::And, *domain_bdd, axiom, work)
        .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
    Ok(())
}

#[derive(Debug, Clone)]
struct ProximityAtom {
    index: usize,
    field: TextField,
    left: String,
    right: String,
    distance: u16,
    ordered: bool,
    bdd: usize,
}

fn build_domain_bdd(
    variables: &[DeclaredPredicate],
    arena: &mut BddArena,
    work: &mut WorkBudget,
) -> Result<usize, ModelFailure> {
    let mut domain_bdd = BddArena::TRUE;
    let mut prox_atoms = Vec::new();

    for (index, predicate) in variables.iter().enumerate() {
        if let DeclaredPredicate::Proximity {
            field,
            left,
            right,
            distance,
            ordered,
        } = predicate
        {
            let bdd = arena
                .variable(index, work)
                .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
            let left_idx = predicate_index(
                &DeclaredPredicate::Text {
                    field: *field,
                    text: left.clone(),
                    is_phrase: false,
                },
                variables,
            )?;
            let right_idx = predicate_index(
                &DeclaredPredicate::Text {
                    field: *field,
                    text: right.clone(),
                    is_phrase: false,
                },
                variables,
            )?;
            let left_bdd = arena
                .variable(left_idx, work)
                .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
            let right_bdd = arena
                .variable(right_idx, work)
                .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
            let both_endpoints = arena
                .apply(BinaryOperation::And, left_bdd, right_bdd, work)
                .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
            conjoin_implication(&mut domain_bdd, bdd, both_endpoints, arena, work)?;

            prox_atoms.push(ProximityAtom {
                index,
                field: *field,
                left: left.clone(),
                right: right.clone(),
                distance: *distance,
                ordered: *ordered,
                bdd,
            });
        }
    }

    for left_atom in &prox_atoms {
        for right_atom in &prox_atoms {
            if left_atom.index == right_atom.index || left_atom.field != right_atom.field {
                continue;
            }
            // Monotonicity in distance for the same `(field, left, right, ordered)`.
            if left_atom.left == right_atom.left
                && left_atom.right == right_atom.right
                && left_atom.ordered == right_atom.ordered
                && left_atom.distance < right_atom.distance
            {
                conjoin_implication(&mut domain_bdd, left_atom.bdd, right_atom.bdd, arena, work)?;
            }
            // Ordered proximity implies unordered proximity at any >= distance.
            if left_atom.ordered
                && !right_atom.ordered
                && left_atom.distance <= right_atom.distance
                && canonical_proximity_endpoints(
                    left_atom.left.clone(),
                    left_atom.right.clone(),
                    false,
                ) == (right_atom.left.clone(), right_atom.right.clone())
            {
                conjoin_implication(&mut domain_bdd, left_atom.bdd, right_atom.bdd, arena, work)?;
            }
            // Self-proximity (`A == B`) unordered implies ordered at any >= distance.
            if !left_atom.ordered
                && right_atom.ordered
                && left_atom.left == left_atom.right
                && right_atom.left == right_atom.right
                && left_atom.left == right_atom.left
                && left_atom.distance <= right_atom.distance
            {
                conjoin_implication(&mut domain_bdd, left_atom.bdd, right_atom.bdd, arena, work)?;
            }
        }
    }

    // If an unordered atom `(A, B, d, false)` coexists with ordered atoms for both
    // directions `A -> B` (`d1 >= d`) and `B -> A` (`d2 >= d`), then
    // `prox(A, B, d, false) => prox(A, B, d1, true) OR prox(B, A, d2, true)`.
    for unord in &prox_atoms {
        if unord.ordered || unord.left == unord.right {
            continue;
        }
        let best_ab = prox_atoms
            .iter()
            .filter(|atom| {
                atom.ordered
                    && atom.field == unord.field
                    && atom.left == unord.left
                    && atom.right == unord.right
                    && atom.distance >= unord.distance
            })
            .min_by_key(|atom| atom.distance);
        let best_ba = prox_atoms
            .iter()
            .filter(|atom| {
                atom.ordered
                    && atom.field == unord.field
                    && atom.left == unord.right
                    && atom.right == unord.left
                    && atom.distance >= unord.distance
            })
            .min_by_key(|atom| atom.distance);
        if let (Some(ab), Some(ba)) = (best_ab, best_ba) {
            let either = arena
                .apply(BinaryOperation::Or, ab.bdd, ba.bdd, work)
                .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
            conjoin_implication(&mut domain_bdd, unord.bdd, either, arena, work)?;
        }
    }

    Ok(domain_bdd)
}

#[derive(Debug, Clone)]
struct PairProxSpec {
    left: String,
    right: String,
    distance: u16,
    ordered: bool,
    value: bool,
}

fn synthesize_and_verify_witness(
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    variables: &[DeclaredPredicate],
    values: &[bool],
    expected_source: bool,
    expected_target: bool,
    work: &mut WorkBudget,
) -> Result<RealizableDocumentWitness, ModelFailure> {
    work.charge()
        .map_err(|err| ModelFailure::from_equivalence_error(&err))?;

    let mut forbidden_separators = BTreeSet::new();
    let mut subject_headings = BTreeSet::new();
    let mut true_text: BTreeMap<TextField, BTreeSet<String>> = BTreeMap::new();
    let mut prox_by_field: BTreeMap<TextField, Vec<PairProxSpec>> = BTreeMap::new();

    for (predicate, value) in variables.iter().zip(values.iter().copied()) {
        match predicate {
            DeclaredPredicate::Text {
                field,
                text,
                is_phrase,
            } => {
                let token = if *is_phrase {
                    format!("\"{text}\"")
                } else {
                    text.clone()
                };
                forbidden_separators.insert(token.clone());
                if value {
                    true_text.entry(*field).or_default().insert(token);
                }
            }
            DeclaredPredicate::SubjectHeading { heading } => {
                if value {
                    subject_headings.insert(heading.clone());
                }
            }
            DeclaredPredicate::Proximity {
                field,
                left,
                right,
                distance,
                ordered,
            } => {
                prox_by_field.entry(*field).or_default().push(PairProxSpec {
                    left: left.clone(),
                    right: right.clone(),
                    distance: *distance,
                    ordered: *ordered,
                    value,
                });
            }
        }
    }

    let mut sep_counter = 0_usize;
    let mut next_separator = || -> String {
        loop {
            let candidate = format!("__sr_sep_{sep_counter}__");
            sep_counter += 1;
            if !forbidden_separators.contains(&candidate) {
                return candidate;
            }
        }
    };

    let title_tokens = build_field_tokens(
        true_text.get(&TextField::Title),
        prox_by_field.get(&TextField::Title),
        &mut next_separator,
    )?;
    let abstract_tokens = build_field_tokens(
        true_text.get(&TextField::Abstract),
        prox_by_field.get(&TextField::Abstract),
        &mut next_separator,
    )?;
    let keyword_tokens = build_field_tokens(
        true_text.get(&TextField::Keyword),
        prox_by_field.get(&TextField::Keyword),
        &mut next_separator,
    )?;
    let subject_headings: Vec<String> = subject_headings.into_iter().collect();

    let mut witness = RealizableDocumentWitness {
        title_tokens,
        abstract_tokens,
        keyword_tokens,
        subject_headings,
        matched_source: expected_source,
        matched_target: expected_target,
        realizability_verified: true,
        claim_boundary: CLAIM_BOUNDARY.to_owned(),
    };

    let actual_source = eval_expr_on_witness_inner(source, assumptions, &witness)
        .map_err(|err| ModelFailure::from_equivalence_error(&err))?;
    let actual_target = eval_expr_on_witness_inner(target, assumptions, &witness)
        .map_err(|err| ModelFailure::from_equivalence_error(&err))?;

    if (actual_source, actual_target) != (expected_source, expected_target) {
        return Err(ModelFailure::UnsupportedConstruct(
            "realizable document witness could not be verified".to_owned(),
        ));
    }

    witness.matched_source = actual_source;
    witness.matched_target = actual_target;

    witness.validate().map_err(|_| {
        ModelFailure::UnsupportedConstruct(
            "realizable document witness could not be verified".to_owned(),
        )
    })?;

    Ok(witness)
}

fn build_field_tokens<F>(
    true_tokens: Option<&BTreeSet<String>>,
    prox_specs: Option<&Vec<PairProxSpec>>,
    next_separator: &mut F,
) -> Result<Vec<String>, ModelFailure>
where
    F: FnMut() -> String,
{
    let Some(true_tokens) = true_tokens else {
        return Ok(Vec::new());
    };
    if true_tokens.len() > MAX_WITNESS_ITEMS_PER_FIELD {
        return Err(ModelFailure::UnsupportedConstruct(
            "realizable document witness could not be verified".to_owned(),
        ));
    }

    let active_prox: Vec<&PairProxSpec> = prox_specs
        .map(|specs| {
            specs
                .iter()
                .filter(|spec| {
                    true_tokens.contains(&spec.left) && true_tokens.contains(&spec.right)
                })
                .collect()
        })
        .unwrap_or_default();

    if active_prox.is_empty() {
        return Ok(true_tokens.iter().cloned().collect());
    }

    let max_distance = active_prox
        .iter()
        .map(|spec| usize::from(spec.distance))
        .max()
        .unwrap_or(0);
    let block_sep_count = max_distance + 2;

    let mut pairs: BTreeMap<(String, String), Vec<&PairProxSpec>> = BTreeMap::new();
    for spec in active_prox {
        let key = canonical_proximity_endpoints(spec.left.clone(), spec.right.clone(), false);
        pairs.entry(key).or_default().push(spec);
    }

    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut emitted_tokens: BTreeSet<String> = BTreeSet::new();

    for ((p, q), specs) in pairs {
        if p == q {
            let min_gap = specs
                .iter()
                .filter(|spec| !spec.value)
                .map(|spec| usize::from(spec.distance) + 1)
                .max()
                .unwrap_or(0);
            let max_gap = specs
                .iter()
                .filter(|spec| spec.value)
                .map(|spec| usize::from(spec.distance))
                .min();
            if let Some(max_gap) = max_gap {
                if min_gap > max_gap {
                    return Err(ModelFailure::UnsupportedConstruct(
                        "realizable document witness could not be verified".to_owned(),
                    ));
                }
                let mut block = Vec::with_capacity(2 + min_gap);
                block.push(p.clone());
                for _ in 0..min_gap {
                    block.push(next_separator());
                }
                block.push(p.clone());
                blocks.push(block);
                emitted_tokens.insert(p);
            }
            continue;
        }

        let min_gap_pq = specs
            .iter()
            .filter(|spec| !spec.value && (!spec.ordered || (spec.left == p && spec.right == q)))
            .map(|spec| usize::from(spec.distance) + 1)
            .max()
            .unwrap_or(0);
        let min_gap_qp = specs
            .iter()
            .filter(|spec| !spec.value && (!spec.ordered || (spec.left == q && spec.right == p)))
            .map(|spec| usize::from(spec.distance) + 1)
            .max()
            .unwrap_or(0);

        let max_true_pq = specs
            .iter()
            .filter(|spec| spec.value && spec.ordered && spec.left == p && spec.right == q)
            .map(|spec| usize::from(spec.distance))
            .min();
        let max_true_qp = specs
            .iter()
            .filter(|spec| spec.value && spec.ordered && spec.left == q && spec.right == p)
            .map(|spec| usize::from(spec.distance))
            .min();
        let max_true_unord = specs
            .iter()
            .filter(|spec| spec.value && !spec.ordered)
            .map(|spec| usize::from(spec.distance))
            .min();

        let mut satisfied_unord = false;

        if let Some(max_gap) = max_true_pq {
            if min_gap_pq > max_gap {
                return Err(ModelFailure::UnsupportedConstruct(
                    "realizable document witness could not be verified".to_owned(),
                ));
            }
            let mut block = Vec::with_capacity(2 + min_gap_pq);
            block.push(p.clone());
            for _ in 0..min_gap_pq {
                block.push(next_separator());
            }
            block.push(q.clone());
            blocks.push(block);
            emitted_tokens.insert(p.clone());
            emitted_tokens.insert(q.clone());
            if max_true_unord.is_some_and(|max_u| min_gap_pq <= max_u) {
                satisfied_unord = true;
            }
        }

        if let Some(max_gap) = max_true_qp {
            if min_gap_qp > max_gap {
                return Err(ModelFailure::UnsupportedConstruct(
                    "realizable document witness could not be verified".to_owned(),
                ));
            }
            let mut block = Vec::with_capacity(2 + min_gap_qp);
            block.push(q.clone());
            for _ in 0..min_gap_qp {
                block.push(next_separator());
            }
            block.push(p.clone());
            blocks.push(block);
            emitted_tokens.insert(p.clone());
            emitted_tokens.insert(q.clone());
            if max_true_unord.is_some_and(|max_u| min_gap_qp <= max_u) {
                satisfied_unord = true;
            }
        }

        if let Some(max_u) = max_true_unord
            && !satisfied_unord
        {
            if min_gap_pq <= max_u {
                let mut block = Vec::with_capacity(2 + min_gap_pq);
                block.push(p.clone());
                for _ in 0..min_gap_pq {
                    block.push(next_separator());
                }
                block.push(q.clone());
                blocks.push(block);
                emitted_tokens.insert(p);
                emitted_tokens.insert(q);
            } else if min_gap_qp <= max_u {
                let mut block = Vec::with_capacity(2 + min_gap_qp);
                block.push(q.clone());
                for _ in 0..min_gap_qp {
                    block.push(next_separator());
                }
                block.push(p.clone());
                blocks.push(block);
                emitted_tokens.insert(p);
                emitted_tokens.insert(q);
            } else {
                return Err(ModelFailure::UnsupportedConstruct(
                    "realizable document witness could not be verified".to_owned(),
                ));
            }
        }
    }

    for token in true_tokens {
        if !emitted_tokens.contains(token) {
            blocks.push(vec![token.clone()]);
        }
    }

    let mut result = Vec::new();
    for (index, block) in blocks.into_iter().enumerate() {
        if index > 0 {
            for _ in 0..block_sep_count {
                if result.len() >= MAX_WITNESS_ITEMS_PER_FIELD {
                    return Err(ModelFailure::UnsupportedConstruct(
                        "realizable document witness could not be verified".to_owned(),
                    ));
                }
                result.push(next_separator());
            }
        }
        if result.len() + block.len() > MAX_WITNESS_ITEMS_PER_FIELD {
            return Err(ModelFailure::UnsupportedConstruct(
                "realizable document witness could not be verified".to_owned(),
            ));
        }
        result.extend(block);
    }

    Ok(result)
}

fn eval_expr_on_witness_inner(
    expr: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    witness: &RealizableDocumentWitness,
) -> Result<bool, QueryEquivalenceError> {
    match expr {
        QueryExpr::Term { term } => eval_term_on_witness(term, assumptions, witness),
        QueryExpr::And { children } => {
            let mut all = true;
            for child in children {
                all &= eval_expr_on_witness_inner(child, assumptions, witness)?;
            }
            Ok(all)
        }
        QueryExpr::Or { children } => {
            let mut any = false;
            for child in children {
                any |= eval_expr_on_witness_inner(child, assumptions, witness)?;
            }
            Ok(any)
        }
        QueryExpr::Not { include, exclude } => {
            let inc = eval_expr_on_witness_inner(include, assumptions, witness)?;
            let exc = eval_expr_on_witness_inner(exclude, assumptions, witness)?;
            Ok(inc && !exc)
        }
        QueryExpr::Proximity {
            left,
            right,
            distance,
            ordered,
        } => {
            let (field, left_text, right_text) =
                validate_and_resolve_proximity(left, right, assumptions).map_err(|_| {
                    QueryEquivalenceError::Unsupported {
                        construct: "proximity semantics",
                    }
                })?;
            let tokens = witness_field_tokens(witness, field);
            let max_gap = usize::from(*distance);
            let left_positions: Vec<usize> = tokens
                .iter()
                .enumerate()
                .filter_map(|(idx, tok)| (tok == &left_text).then_some(idx))
                .collect();
            let right_positions: Vec<usize> = tokens
                .iter()
                .enumerate()
                .filter_map(|(idx, tok)| (tok == &right_text).then_some(idx))
                .collect();

            for &i in &left_positions {
                for &j in &right_positions {
                    if *ordered {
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
    }
}

fn eval_term_on_witness(
    term: &SearchTerm,
    assumptions: &DeclaredSemanticsAssumptions,
    witness: &RealizableDocumentWitness,
) -> Result<bool, QueryEquivalenceError> {
    let predicates = term_predicates(term, assumptions, None).map_err(|failure| match failure {
        ModelFailure::UnmappedFieldScope(_) => QueryEquivalenceError::Unsupported {
            construct: "unmapped field scope",
        },
        ModelFailure::UnmappedVocabularyExpansion(_) => QueryEquivalenceError::Unsupported {
            construct: "unmapped vocabulary expansion",
        },
        ModelFailure::UnmappedTruncationExpansion(_) => QueryEquivalenceError::Unsupported {
            construct: "unmapped truncation expansion",
        },
        ModelFailure::InvalidInput(msg) => {
            QueryEquivalenceError::Contract(ContractError::Invariant(msg))
        }
        ModelFailure::BudgetExceeded(_) | ModelFailure::UnsupportedConstruct(_) => {
            QueryEquivalenceError::Unsupported {
                construct: "unsupported term construct",
            }
        }
    })?;

    for predicate in predicates {
        match predicate {
            DeclaredPredicate::Text {
                field,
                text,
                is_phrase,
            } => {
                let expected = if is_phrase {
                    format!("\"{text}\"")
                } else {
                    text
                };
                if witness_field_tokens(witness, field)
                    .iter()
                    .any(|token| token == &expected)
                {
                    return Ok(true);
                }
            }
            DeclaredPredicate::SubjectHeading { heading } => {
                if witness.subject_headings.iter().any(|item| item == &heading) {
                    return Ok(true);
                }
            }
            DeclaredPredicate::Proximity { .. } => {
                return Err(QueryEquivalenceError::Unsupported {
                    construct: "proximity semantics",
                });
            }
        }
    }

    Ok(false)
}

fn witness_field_tokens(witness: &RealizableDocumentWitness, field: TextField) -> &[String] {
    match field {
        TextField::Title => &witness.title_tokens,
        TextField::Abstract => &witness.abstract_tokens,
        TextField::Keyword => &witness.keyword_tokens,
    }
}

fn stays_in_literal_field_membership_v1(
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
) -> bool {
    let Ok(title_set) = resolve_single_field(&SearchField::Title, assumptions) else {
        return false;
    };
    let Ok(abstract_set) = resolve_single_field(&SearchField::Abstract, assumptions) else {
        return false;
    };
    let Ok(title_abstract_set) = resolve_single_field(&SearchField::TitleAbstract, assumptions)
    else {
        return false;
    };

    if title_set != BTreeSet::from([ResolvedField::Text(TextField::Title)])
        || abstract_set != BTreeSet::from([ResolvedField::Text(TextField::Abstract)])
        || title_abstract_set
            != BTreeSet::from([
                ResolvedField::Text(TextField::Title),
                ResolvedField::Text(TextField::Abstract),
            ])
    {
        return false;
    }

    let mut stack = vec![source, target];
    while let Some(node) = stack.pop() {
        match node {
            QueryExpr::Term { term } => {
                if term.vocabulary.is_some()
                    || term.explode
                    || term.phrase
                    || term.truncation
                    || term.fields.is_empty()
                    || term.fields.len() > 3
                    || term.fields.iter().any(|field| {
                        !matches!(
                            field,
                            SearchField::Title | SearchField::Abstract | SearchField::TitleAbstract
                        )
                    })
                {
                    return false;
                }
            }
            QueryExpr::And { children } | QueryExpr::Or { children } => {
                stack.extend(children.iter());
            }
            QueryExpr::Not { include, exclude } => {
                stack.push(exclude);
                stack.push(include);
            }
            QueryExpr::Proximity { .. } => return false,
        }
    }

    true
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
