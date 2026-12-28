//! Bounded analysis of the existing neutral query IR under an explicit model.

use std::collections::BTreeSet;

use evidence_search_contracts::{
    ContractError, LiteralFieldModelProof, LiteralFieldPredicate, LiteralMembershipField,
    QueryEquivalenceModel, QueryEquivalenceUsage, QueryExpr, QueryModelCounterassignment,
    SearchField, SearchTerm, SemanticRelation, Validate,
};

use crate::bdd::{BddArena, BinaryOperation};

/// Limits for a single comparison, shared by both input expressions.
///
/// Every limit must be positive; BDD nodes include the two terminals. Hard
/// ceilings prevent a caller from disabling boundedness with oversized limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryEquivalenceBudget {
    /// Maximum total expression nodes (ceiling 4096).
    pub max_input_nodes: usize,
    /// Maximum expression nesting, with a root at depth one (ceiling 128).
    pub max_depth: usize,
    /// Maximum total predicate text bytes (ceiling 262144).
    pub max_input_text_bytes: usize,
    /// Maximum distinct primitive membership predicates (ceiling 128).
    pub max_variables: usize,
    /// Maximum allocated BDD nodes including terminals (ceiling 32768).
    pub max_bdd_nodes: usize,
    /// Maximum charged analysis work units (ceiling 1000000).
    pub max_work_units: usize,
}

impl Default for QueryEquivalenceBudget {
    fn default() -> Self {
        Self {
            max_input_nodes: 2048,
            max_depth: 64,
            max_input_text_bytes: 65536,
            max_variables: 64,
            max_bdd_nodes: 8192,
            max_work_units: 250_000,
        }
    }
}

impl QueryEquivalenceBudget {
    pub(crate) fn validate(self) -> Result<(), QueryEquivalenceError> {
        for (resource, value, minimum, ceiling) in [
            ("input_nodes", self.max_input_nodes, 1, 4096),
            ("depth", self.max_depth, 1, 128),
            ("input_text_bytes", self.max_input_text_bytes, 1, 262_144),
            ("variables", self.max_variables, 1, 128),
            ("bdd_nodes", self.max_bdd_nodes, 2, 32_768),
            ("work_units", self.max_work_units, 1, 1_000_000),
        ] {
            if !(minimum..=ceiling).contains(&value) {
                return Err(QueryEquivalenceError::InvalidBudget {
                    resource,
                    minimum,
                    ceiling,
                });
            }
        }
        Ok(())
    }
}

/// An explicitly unproven analysis; no relation or partial proof is returned.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum QueryEquivalenceError {
    /// Input is outside the implemented mathematical model.
    #[error("query equivalence unproven: unsupported {construct}")]
    Unsupported {
        /// Unsupported construct, without claiming a provider interpretation.
        construct: &'static str,
    },
    /// A configured resource budget was exhausted.
    #[error("query equivalence unproven: {resource} budget of {limit} exhausted")]
    BudgetExceeded {
        /// Resource whose shared budget was exhausted.
        resource: &'static str,
        /// Configured bound.
        limit: usize,
    },
    /// A budget would disable safe bounds or cannot admit its own terminals.
    #[error("invalid {resource} budget; expected {minimum}..={ceiling}")]
    InvalidBudget {
        /// Invalid resource limit.
        resource: &'static str,
        /// Smallest permitted limit.
        minimum: usize,
        /// Hard upper bound.
        ceiling: usize,
    },
    /// The neutral query contract is invalid.
    #[error(transparent)]
    Contract(#[from] ContractError),
    /// An internal consistency check failed, so analysis cannot be admitted.
    #[error("query equivalence unproven: model invariant failed ({0})")]
    Invariant(&'static str),
}

pub(crate) struct WorkBudget {
    used: usize,
    limit: usize,
}

impl WorkBudget {
    pub(crate) const fn new(limit: usize) -> Self {
        Self { used: 0, limit }
    }

    pub(crate) const fn used(&self) -> usize {
        self.used
    }

    pub(crate) const fn charge(&mut self) -> Result<(), QueryEquivalenceError> {
        self.charge_units(1)
    }

    pub(crate) const fn charge_text(&mut self, bytes: usize) -> Result<(), QueryEquivalenceError> {
        self.charge_units(bytes.div_ceil(64))
    }

    const fn charge_units(&mut self, units: usize) -> Result<(), QueryEquivalenceError> {
        if units > self.limit - self.used {
            return Err(QueryEquivalenceError::BudgetExceeded {
                resource: "work_units",
                limit: self.limit,
            });
        }
        self.used += units;
        Ok(())
    }
}

/// Prove a directional relation in the literal-field membership model.
///
/// Reuses `QueryExpr`, including binary `Not` as include AND NOT exclude.
/// Explicit Title and Abstract predicates are independent; `TitleAbstract` and
/// multiple supported fields are their union. Exact term text identifies a
/// predicate. No text normalisation is performed.
///
/// Unsupported constructs and exhausted budgets return errors, never a guessed
/// relation. This result cannot authorize provider translation, waive existing
/// losses/review, establish a real-document witness, or prove actual recall.
pub fn analyze_query_equivalence(
    source: &QueryExpr,
    target: &QueryExpr,
    budget: QueryEquivalenceBudget,
) -> Result<LiteralFieldModelProof, QueryEquivalenceError> {
    budget.validate()?;
    let mut work = WorkBudget {
        used: 0,
        limit: budget.max_work_units,
    };
    // Bound shape and text before recursive lowering, validation, or hashing.
    let (variables, input_nodes, input_text_bytes) = preflight(source, target, budget, &mut work)?;
    let mut arena = BddArena::new(budget.max_bdd_nodes);
    let source_root = lower(source, &variables, &mut arena, &mut work)?;
    let target_root = lower(target, &variables, &mut arena, &mut work)?;
    let lost = arena.apply(
        BinaryOperation::Difference,
        source_root,
        target_root,
        &mut work,
    )?;
    let added = arena.apply(
        BinaryOperation::Difference,
        target_root,
        source_root,
        &mut work,
    )?;
    let lost_assignment = counterassignment(
        &arena, lost, source, target, &variables, true, false, &mut work,
    )?;
    let added_assignment = counterassignment(
        &arena, added, source, target, &variables, false, true, &mut work,
    )?;
    let relation = match (lost_assignment.is_some(), added_assignment.is_some()) {
        (false, false) => SemanticRelation::Equivalent,
        (false, true) => SemanticRelation::BroadenedSuperset,
        (true, false) => SemanticRelation::NarrowedSubset,
        (true, true) => SemanticRelation::Incomparable,
    };
    let (source_root_hash, target_root_hash) =
        arena.root_hashes(source_root, target_root, &variables, &mut work)?;
    let proof = LiteralFieldModelProof {
        model: QueryEquivalenceModel::LiteralFieldMembershipV1,
        relation,
        usage: QueryEquivalenceUsage {
            input_nodes,
            input_text_bytes,
            variables: variables.len(),
            bdd_nodes: arena.node_count(),
            work_units: work.used,
        },
        variable_order: variables,
        source_root_hash,
        target_root_hash,
        lost_assignment,
        added_assignment,
    };
    proof.validate()?;
    Ok(proof)
}

const fn exceeded(resource: &'static str, limit: usize) -> QueryEquivalenceError {
    QueryEquivalenceError::BudgetExceeded { resource, limit }
}

fn preflight(
    source: &QueryExpr,
    target: &QueryExpr,
    budget: QueryEquivalenceBudget,
    work: &mut WorkBudget,
) -> Result<(Vec<LiteralFieldPredicate>, usize, usize), QueryEquivalenceError> {
    let mut pending = vec![(target, 1_usize), (source, 1_usize)];
    let mut nodes = 0_usize;
    let mut text_bytes = 0_usize;
    let mut variables = BTreeSet::new();
    while let Some((expression, depth)) = pending.pop() {
        work.charge()?;
        nodes += 1;
        if nodes + pending.len() > budget.max_input_nodes {
            return Err(exceeded("input_nodes", budget.max_input_nodes));
        }
        if depth > budget.max_depth {
            return Err(exceeded("depth", budget.max_depth));
        }
        match expression {
            QueryExpr::Term { term } => {
                if term.text.len() > budget.max_input_text_bytes - text_bytes {
                    return Err(exceeded("input_text_bytes", budget.max_input_text_bytes));
                }
                text_bytes += term.text.len();
                work.charge_text(term.text.len())?;
                validate_supported_term(term)?;
                for field in primitive_fields(term) {
                    variables.insert(LiteralFieldPredicate {
                        text: term.text.clone(),
                        field,
                    });
                    if variables.len() > budget.max_variables {
                        return Err(exceeded("variables", budget.max_variables));
                    }
                }
            }
            QueryExpr::And { children } | QueryExpr::Or { children } => {
                if children.len() < 2 {
                    return Err(ContractError::Invariant(
                        "Boolean groups require at least two children".to_owned(),
                    )
                    .into());
                }
                // Reject wide groups before allocating child traversal storage.
                if children.len() > budget.max_input_nodes - nodes - pending.len() {
                    return Err(exceeded("input_nodes", budget.max_input_nodes));
                }
                pending.extend(children.iter().rev().map(|child| (child, depth + 1)));
            }
            QueryExpr::Not { include, exclude } => {
                if 2 > budget.max_input_nodes - nodes - pending.len() {
                    return Err(exceeded("input_nodes", budget.max_input_nodes));
                }
                pending.push((exclude, depth + 1));
                pending.push((include, depth + 1));
            }
            QueryExpr::Proximity { .. } => {
                return Err(QueryEquivalenceError::Unsupported {
                    construct: "proximity semantics",
                });
            }
        }
    }
    Ok((variables.into_iter().collect(), nodes, text_bytes))
}

fn validate_supported_term(term: &SearchTerm) -> Result<(), QueryEquivalenceError> {
    if term.vocabulary.is_some() || term.explode {
        return Err(QueryEquivalenceError::Unsupported {
            construct: "controlled vocabulary or explosion semantics",
        });
    }
    if term.phrase || term.truncation {
        return Err(QueryEquivalenceError::Unsupported {
            construct: "phrase or truncation semantics",
        });
    }
    if term.fields.is_empty() || term.fields.len() > 3 {
        return Err(QueryEquivalenceError::Unsupported {
            construct: "implicit, unsupported, or excessive field scopes",
        });
    }
    if term.fields.iter().any(|field| {
        !matches!(
            field,
            SearchField::Title | SearchField::Abstract | SearchField::TitleAbstract
        )
    }) {
        return Err(QueryEquivalenceError::Unsupported {
            construct: "field scope outside explicit title/abstract membership",
        });
    }
    term.validate()?;
    Ok(())
}

fn primitive_fields(term: &SearchTerm) -> impl Iterator<Item = LiteralMembershipField> {
    let title = term.fields.contains(&SearchField::Title)
        || term.fields.contains(&SearchField::TitleAbstract);
    let abstract_field = term.fields.contains(&SearchField::Abstract)
        || term.fields.contains(&SearchField::TitleAbstract);
    [
        title.then_some(LiteralMembershipField::Title),
        abstract_field.then_some(LiteralMembershipField::Abstract),
    ]
    .into_iter()
    .flatten()
}

fn variable_index(
    term: &SearchTerm,
    field: LiteralMembershipField,
    variables: &[LiteralFieldPredicate],
) -> Result<usize, QueryEquivalenceError> {
    variables
        .binary_search_by(|predicate| {
            predicate
                .text
                .as_str()
                .cmp(term.text.as_str())
                .then(predicate.field.cmp(&field))
        })
        .map_err(|_| QueryEquivalenceError::Invariant("missing preflight predicate"))
}

fn lower(
    expression: &QueryExpr,
    variables: &[LiteralFieldPredicate],
    arena: &mut BddArena,
    work: &mut WorkBudget,
) -> Result<usize, QueryEquivalenceError> {
    work.charge()?;
    match expression {
        QueryExpr::Term { term } => {
            let mut root = BddArena::FALSE;
            for field in primitive_fields(term) {
                let atom = arena.variable(variable_index(term, field, variables)?, work)?;
                root = arena.apply(BinaryOperation::Or, root, atom, work)?;
            }
            Ok(root)
        }
        QueryExpr::And { children } | QueryExpr::Or { children } => {
            let (operation, mut root) = if matches!(expression, QueryExpr::And { .. }) {
                (BinaryOperation::And, BddArena::TRUE)
            } else {
                (BinaryOperation::Or, BddArena::FALSE)
            };
            for child in children {
                let child_root = lower(child, variables, arena, work)?;
                root = arena.apply(operation, root, child_root, work)?;
            }
            Ok(root)
        }
        QueryExpr::Not { include, exclude } => {
            let include = lower(include, variables, arena, work)?;
            let exclude = lower(exclude, variables, arena, work)?;
            arena.apply(BinaryOperation::Difference, include, exclude, work)
        }
        QueryExpr::Proximity { .. } => Err(QueryEquivalenceError::Unsupported {
            construct: "proximity semantics",
        }),
    }
}

fn counterassignment(
    arena: &BddArena,
    root: usize,
    source: &QueryExpr,
    target: &QueryExpr,
    variables: &[LiteralFieldPredicate],
    expected_source: bool,
    expected_target: bool,
    work: &mut WorkBudget,
) -> Result<Option<QueryModelCounterassignment>, QueryEquivalenceError> {
    let Some(values) = arena.first_assignment(root, variables.len(), work)? else {
        return Ok(None);
    };
    // Interpret the original IR, independently of BDD branch evaluation.
    let matched_source = interpret(source, variables, &values, work)?;
    let matched_target = interpret(target, variables, &values, work)?;
    if (matched_source, matched_target) != (expected_source, expected_target) {
        return Err(QueryEquivalenceError::Invariant(
            "counterassignment direction",
        ));
    }
    Ok(Some(QueryModelCounterassignment {
        values,
        matched_source,
        matched_target,
    }))
}

fn interpret(
    expression: &QueryExpr,
    variables: &[LiteralFieldPredicate],
    values: &[bool],
    work: &mut WorkBudget,
) -> Result<bool, QueryEquivalenceError> {
    work.charge()?;
    match expression {
        QueryExpr::Term { term } => {
            let mut matched = false;
            for field in primitive_fields(term) {
                let index = variable_index(term, field, variables)?;
                matched |= *values
                    .get(index)
                    .ok_or(QueryEquivalenceError::Invariant("missing assignment value"))?;
            }
            Ok(matched)
        }
        QueryExpr::And { children } => {
            for child in children {
                if !interpret(child, variables, values, work)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        QueryExpr::Or { children } => {
            for child in children {
                if interpret(child, variables, values, work)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        QueryExpr::Not { include, exclude } => Ok(interpret(include, variables, values, work)?
            && !interpret(exclude, variables, values, work)?),
        QueryExpr::Proximity { .. } => Err(QueryEquivalenceError::Unsupported {
            construct: "proximity semantics",
        }),
    }
}
