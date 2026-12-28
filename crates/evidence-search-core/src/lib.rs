//! Shared evidence-search kernel used by Searchright and intended for Sourceright.

#![forbid(unsafe_code)]

mod audit;
mod bdd;
mod compiler;
mod dialect_model;
mod equivalence;
mod native;
mod provider;

pub use audit::{
    AuditError, AuditLedger, AuditVerification, canonical_blake3_hex, canonical_json_blake3_hex,
    verify_event_integrity,
};
pub use compiler::{COMPILER_VERSION, CompileError, QueryCompiler};
pub use dialect_model::{analyze_declared_query_model, evaluate_expr_on_witness};
pub use equivalence::{QueryEquivalenceBudget, QueryEquivalenceError, analyze_query_equivalence};
pub use native::{NATIVE_PARSER_VERSION, parse_native_semantic_strategy, parse_native_strategy};
pub use provider::{
    CachedProviderPage, ExecutionResult, MemoryPageCache, PageCache, PageExecutionContext,
    ProviderError, ProviderExecutionBudgetPolicy, ProviderMode, ProviderRegistry,
    RecoveryReservation, SearchProvider, canonical_record_digest, source_request_digest,
    validate_resolved_endpoint_addresses, verify_source_receipt_inputs,
};
