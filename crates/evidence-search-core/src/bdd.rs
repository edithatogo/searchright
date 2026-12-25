//! Bounded reduced ordered binary decision diagrams for the declared model.

use std::collections::BTreeMap;

use evidence_search_contracts::{LiteralFieldPredicate, LiteralMembershipField};

use crate::equivalence::{QueryEquivalenceError, WorkBudget};

const HASH_DOMAIN: &[u8] = b"evidence-search/literal-field-membership/v1/robdd/blake3";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum BinaryOperation {
    And,
    Or,
    Difference,
}

#[derive(Debug, Clone, Copy)]
enum Node {
    Terminal(bool),
    Branch {
        variable: usize,
        low: usize,
        high: usize,
    },
}

pub(crate) struct BddArena {
    nodes: Vec<Node>,
    unique: BTreeMap<(usize, usize, usize), usize>,
    apply_cache: BTreeMap<(BinaryOperation, usize, usize), usize>,
    max_nodes: usize,
}

impl BddArena {
    pub(crate) const FALSE: usize = 0;
    pub(crate) const TRUE: usize = 1;

    pub(crate) fn new(max_nodes: usize) -> Self {
        Self {
            nodes: vec![Node::Terminal(false), Node::Terminal(true)],
            unique: BTreeMap::new(),
            apply_cache: BTreeMap::new(),
            max_nodes,
        }
    }

    pub(crate) const fn node_count(&self) -> usize {
        self.nodes.len()
    }

    fn node(&self, id: usize) -> Result<Node, QueryEquivalenceError> {
        self.nodes
            .get(id)
            .copied()
            .ok_or(QueryEquivalenceError::Invariant("missing BDD node"))
    }

    fn make_node(
        &mut self,
        variable: usize,
        low: usize,
        high: usize,
        work: &mut WorkBudget,
    ) -> Result<usize, QueryEquivalenceError> {
        work.charge()?;
        if low == high {
            return Ok(low);
        }
        if let Some(id) = self.unique.get(&(variable, low, high)) {
            return Ok(*id);
        }
        for child in [low, high] {
            if let Node::Branch {
                variable: child_variable,
                ..
            } = self.node(child)?
                && child_variable <= variable
            {
                return Err(QueryEquivalenceError::Invariant("unordered BDD edge"));
            }
        }
        if self.nodes.len() >= self.max_nodes {
            return Err(QueryEquivalenceError::BudgetExceeded {
                resource: "bdd_nodes",
                limit: self.max_nodes,
            });
        }
        let id = self.nodes.len();
        self.nodes.push(Node::Branch {
            variable,
            low,
            high,
        });
        self.unique.insert((variable, low, high), id);
        Ok(id)
    }

    pub(crate) fn variable(
        &mut self,
        variable: usize,
        work: &mut WorkBudget,
    ) -> Result<usize, QueryEquivalenceError> {
        self.make_node(variable, Self::FALSE, Self::TRUE, work)
    }

    pub(crate) fn apply(
        &mut self,
        operation: BinaryOperation,
        mut left: usize,
        mut right: usize,
        work: &mut WorkBudget,
    ) -> Result<usize, QueryEquivalenceError> {
        work.charge()?;
        // AND/OR are commutative; difference deliberately retains direction.
        if operation != BinaryOperation::Difference && left > right {
            std::mem::swap(&mut left, &mut right);
        }
        if let Some(result) = self.apply_cache.get(&(operation, left, right)) {
            return Ok(*result);
        }
        if let Some(result) = simplify(operation, left, right) {
            return Ok(result);
        }
        let left_node = self.node(left)?;
        let right_node = self.node(right)?;
        let variable = match (left_node, right_node) {
            (
                Node::Branch {
                    variable: first, ..
                },
                Node::Branch {
                    variable: second, ..
                },
            ) => first.min(second),
            (Node::Branch { variable, .. }, Node::Terminal(_))
            | (Node::Terminal(_), Node::Branch { variable, .. }) => variable,
            (Node::Terminal(_), Node::Terminal(_)) => {
                return Err(QueryEquivalenceError::Invariant(
                    "unreduced terminal operation",
                ));
            }
        };
        let (left_low, left_high) = cofactors(left_node, left, variable);
        let (right_low, right_high) = cofactors(right_node, right, variable);
        let low = self.apply(operation, left_low, right_low, work)?;
        let high = self.apply(operation, left_high, right_high, work)?;
        let result = self.make_node(variable, low, high, work)?;
        self.apply_cache.insert((operation, left, right), result);
        Ok(result)
    }

    pub(crate) fn first_assignment(
        &self,
        mut root: usize,
        variables: usize,
        work: &mut WorkBudget,
    ) -> Result<Option<Vec<bool>>, QueryEquivalenceError> {
        work.charge()?;
        if root == Self::FALSE {
            return Ok(None);
        }
        let mut values = vec![false; variables];
        loop {
            work.charge()?;
            match self.node(root)? {
                Node::Terminal(true) => return Ok(Some(values)),
                Node::Terminal(false) => {
                    return Err(QueryEquivalenceError::Invariant(
                        "unsatisfiable witness path",
                    ));
                }
                Node::Branch {
                    variable,
                    low,
                    high,
                } => {
                    if low == Self::FALSE {
                        *values
                            .get_mut(variable)
                            .ok_or(QueryEquivalenceError::Invariant(
                                "witness variable outside declared order",
                            ))? = true;
                        root = high;
                    } else {
                        root = low;
                    }
                }
            }
        }
    }

    pub(crate) fn root_hashes(
        &self,
        source: usize,
        target: usize,
        variables: &[LiteralFieldPredicate],
        work: &mut WorkBudget,
    ) -> Result<(String, String), QueryEquivalenceError> {
        let mut digests: Vec<blake3::Hash> = Vec::with_capacity(self.nodes.len());
        // Children predate parents. Hash actual predicates and child digests,
        // never variable indices, allocation IDs, or arena construction order.
        for node in &self.nodes {
            work.charge()?;
            let mut hasher = blake3::Hasher::new();
            hasher.update(HASH_DOMAIN);
            match node {
                Node::Terminal(value) => {
                    hasher.update(&[u8::from(*value)]);
                }
                Node::Branch {
                    variable,
                    low,
                    high,
                } => {
                    let predicate =
                        variables
                            .get(*variable)
                            .ok_or(QueryEquivalenceError::Invariant(
                                "hash variable outside declared order",
                            ))?;
                    hasher.update(&[2]);
                    hasher.update(&[match predicate.field {
                        LiteralMembershipField::Title => 0,
                        LiteralMembershipField::Abstract => 1,
                    }]);
                    let text_length = u64::try_from(predicate.text.len()).map_err(|_| {
                        QueryEquivalenceError::Invariant("predicate length encoding overflow")
                    })?;
                    work.charge_text(predicate.text.len())?;
                    hasher.update(&text_length.to_le_bytes());
                    hasher.update(predicate.text.as_bytes());
                    for child in [low, high] {
                        hasher.update(
                            digests
                                .get(*child)
                                .ok_or(QueryEquivalenceError::Invariant("hash child order"))?
                                .as_bytes(),
                        );
                    }
                }
            }
            digests.push(hasher.finalize());
        }
        let hash = |id: usize| {
            digests
                .get(id)
                .map(|digest| format!("blake3:{}", digest.to_hex()))
                .ok_or(QueryEquivalenceError::Invariant("hash root missing"))
        };
        Ok((hash(source)?, hash(target)?))
    }
}

const fn cofactors(node: Node, id: usize, top: usize) -> (usize, usize) {
    match node {
        Node::Branch {
            variable,
            low,
            high,
        } if variable == top => (low, high),
        Node::Terminal(_) | Node::Branch { .. } => (id, id),
    }
}

const fn simplify(operation: BinaryOperation, left: usize, right: usize) -> Option<usize> {
    match operation {
        BinaryOperation::And => {
            if left == BddArena::FALSE || right == BddArena::FALSE {
                Some(BddArena::FALSE)
            } else if left == BddArena::TRUE || left == right {
                Some(right)
            } else if right == BddArena::TRUE {
                Some(left)
            } else {
                None
            }
        }
        BinaryOperation::Or => {
            if left == BddArena::TRUE || right == BddArena::TRUE {
                Some(BddArena::TRUE)
            } else if left == BddArena::FALSE || left == right {
                Some(right)
            } else if right == BddArena::FALSE {
                Some(left)
            } else {
                None
            }
        }
        BinaryOperation::Difference => {
            if left == BddArena::FALSE || right == BddArena::TRUE || left == right {
                Some(BddArena::FALSE)
            } else if right == BddArena::FALSE {
                Some(left)
            } else {
                None
            }
        }
    }
}
