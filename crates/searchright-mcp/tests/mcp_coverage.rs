// rmcp `RunningService::waiting`/`cancel` consume the service, so an explicit
// early drop after last use is not possible in these integration tests.
#![allow(
    clippy::significant_drop_tightening,
    reason = "rmcp waiting and cancel consume the service"
)]

//! Track 16 coverage tests for `searchright-mcp` server handlers and remote HTTP policy gates.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use rmcp::{
    ClientHandler, ClientLifecycleMode, ClientServiceExt, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, CancelTaskParams, ClientCapabilities,
        ClientConfig, CompleteRequestParams, CompletionContext, ElicitRequestParams, ElicitResult,
        ElicitationAction, GetPromptRequestParams, GetTaskParams, Implementation, InputResponses,
        JsonObject, PaginatedRequestParams, ProtocolVersion, ReadResourceRequestParams, Reference,
        SubscriptionFilter, UpdateTaskParams,
    },
    service::{RequestContext, RoleClient, RunningService},
};
use searchright_mcp::{
    EffectAuthorityAttestation, EffectAuthorityError, EffectAuthorityRequest,
    EffectAuthorityVerifier, SearchrightServer, live_client_success_cases,
};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Result<Self, Box<dyn std::error::Error>> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "searchright-mcp-cov-{label}-{}-{unique}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone)]
struct ConfigurableElicitClient {
    action: ElicitationAction,
    content: serde_json::Value,
}

#[allow(
    unknown_lints,
    clippy::unused_async_trait_impl,
    reason = "rmcp ClientHandler trait specifies async functions"
)]
impl ClientHandler for ConfigurableElicitClient {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::new(
            ClientCapabilities::builder()
                .enable_elicitation()
                .enable_elicitation_schema_validation()
                .enable_tasks()
                .build(),
            Implementation::new("track16-elicit-client", "1.0.0"),
        )
    }

    async fn create_elicitation(
        &self,
        _request: ElicitRequestParams,
        _context: RequestContext<RoleClient>,
    ) -> Result<ElicitResult, rmcp::ErrorData> {
        Ok(ElicitResult::new(self.action.clone()).with_content(self.content.clone()))
    }
}

#[derive(Debug)]
struct TestAuthorityVerifier {
    nonces: AtomicU64,
    fixed_nonce: Option<&'static str>,
}

impl EffectAuthorityVerifier for TestAuthorityVerifier {
    fn verify(
        &self,
        request: &EffectAuthorityRequest,
    ) -> Result<EffectAuthorityAttestation, EffectAuthorityError> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| EffectAuthorityError)?
            .as_secs();
        let seq = self.nonces.fetch_add(1, Ordering::SeqCst);
        let nonce = self.fixed_nonce.map_or_else(
            || format!("track16-authority-nonce-{seq:012}"),
            str::to_owned,
        );
        Ok(EffectAuthorityAttestation {
            tool_name: request.tool_name.clone(),
            request_digest: request.request_digest.clone(),
            review_id: request.review_id.clone(),
            principal: request.principal_hint.clone(),
            policy_digest: request.policy_digest.clone(),
            store_state_digest: request.store_state_digest.clone(),
            nonce,
            issued_at_unix_seconds: now,
            expires_at_unix_seconds: now + 60,
        })
    }
}

async fn spawn_server(
    server_handler: SearchrightServer,
    capabilities: ClientCapabilities,
    preferred_version: Option<ProtocolVersion>,
) -> Result<
    (
        RunningService<RoleClient, ClientConfig>,
        tokio::task::JoinHandle<Result<(), String>>,
    ),
    Box<dyn std::error::Error>,
> {
    let (server_transport, client_transport) = tokio::io::duplex(64 * 1024);
    let server = tokio::spawn(async move {
        let service = server_handler
            .serve(server_transport)
            .await
            .map_err(|error| error.to_string())?;
        service.waiting().await.map_err(|error| error.to_string())?;
        Ok(())
    });
    let config = ClientConfig::new(capabilities, Implementation::new("track16-test", "1.0.0"));
    let client = match preferred_version {
        Some(version) => {
            config
                .with_protocol_version(version)
                .serve(client_transport)
                .await?
        }
        None => {
            config
                .serve_with_lifecycle(
                    client_transport,
                    ClientLifecycleMode::Discover {
                        preferred_versions: vec![ProtocolVersion::V_2026_07_28],
                    },
                )
                .await?
        }
    };
    Ok((client, server))
}

fn find_case_args(tool_name: &str) -> Result<JsonObject, Box<dyn std::error::Error>> {
    let cases = live_client_success_cases().map_err(std::io::Error::other)?;
    let found = cases
        .into_iter()
        .find(|case| case.tool_name == tool_name)
        .ok_or("missing fixture case")?;
    Ok(found.arguments)
}

#[tokio::test]
async fn remote_http_server_rejects_local_capabilities_and_consequential_tools()
-> Result<(), Box<dyn std::error::Error>> {
    let (client, server) = spawn_server(
        SearchrightServer::remote_http(),
        ClientCapabilities::builder().enable_tasks().build(),
        None,
    )
    .await?;

    let peer = client.peer_info().ok_or("missing peer info")?;
    assert_eq!(peer.protocol_version, ProtocolVersion::V_2026_07_28);

    let tools = client.list_tools(None).await?;
    assert!(tools.tools.iter().all(|tool| tool.name != "plan_review"));
    assert!(tools.tools.iter().any(|tool| tool.name == "validate_plan"));

    assert!(
        client
            .peer()
            .call_tool_once(CallToolRequestParams::new("plan_review"))
            .await
            .is_err()
    );
    assert!(client.list_resources(None).await.is_err());
    assert!(
        client
            .read_resource(ReadResourceRequestParams::new("searchright://workflow"))
            .await
            .is_err()
    );
    assert!(client.list_prompts(None).await.is_err());
    assert!(
        client
            .get_prompt(GetPromptRequestParams::new("plan-review"))
            .await
            .is_err()
    );
    assert!(
        client
            .complete_prompt_simple("plan-review", "mode", "f")
            .await
            .is_err()
    );
    assert!(
        client
            .peer()
            .get_task(GetTaskParams::new("task-1"))
            .await
            .is_err()
    );
    assert!(
        client
            .peer()
            .update_task(UpdateTaskParams::new("task-1", InputResponses::new()))
            .await
            .is_err()
    );
    assert!(
        client
            .peer()
            .cancel_task(CancelTaskParams::new("task-1"))
            .await
            .is_err()
    );
    assert!(
        client
            .listen(
                SubscriptionFilter::builder()
                    .resource_subscriptions(["searchright://runtime/task-activity"])
                    .build(),
            )
            .await
            .is_err()
    );

    client.cancel().await?;
    server.abort();
    Ok(())
}

#[tokio::test]
async fn local_protocol_gating_resources_prompts_completions_and_tasks()
-> Result<(), Box<dyn std::error::Error>> {
    let (legacy_client, legacy_server) = spawn_server(
        SearchrightServer::default(),
        ClientCapabilities::builder().enable_tasks().build(),
        Some(ProtocolVersion::V_2025_11_25),
    )
    .await?;
    assert!(
        legacy_client
            .peer()
            .call_tool_once(CallToolRequestParams::new("plan_review"))
            .await
            .is_err()
    );
    assert!(
        legacy_client
            .peer()
            .get_task(GetTaskParams::new("task-1"))
            .await
            .is_err()
    );
    assert!(
        legacy_client
            .peer()
            .update_task(UpdateTaskParams::new("task-1", InputResponses::new()))
            .await
            .is_err()
    );
    assert!(
        legacy_client
            .peer()
            .cancel_task(CancelTaskParams::new("task-1"))
            .await
            .is_err()
    );
    legacy_client.cancel().await?;
    legacy_server.abort();

    let (client, server) = spawn_server(
        SearchrightServer::default(),
        ClientCapabilities::builder().enable_tasks().build(),
        None,
    )
    .await?;

    assert!(
        client
            .list_tools(Some(
                PaginatedRequestParams::default().with_cursor(Some("cursor-1".to_owned()))
            ))
            .await
            .is_err()
    );
    assert!(
        client
            .list_prompts(Some(
                PaginatedRequestParams::default().with_cursor(Some("bad-cursor".to_owned()))
            ))
            .await
            .is_err()
    );

    let activity = client
        .read_resource(ReadResourceRequestParams::new(
            "searchright://runtime/task-activity",
        ))
        .await?;
    let serialized = serde_json::to_string(&activity)?;
    assert!(serialized.contains("activity_sequence"));
    assert!(serialized.contains("task_limit"));

    assert!(
        client
            .read_resource(ReadResourceRequestParams::new("searchright://unknown"))
            .await
            .is_err()
    );

    let mut press_args = JsonObject::new();
    press_args.insert("review_id".to_owned(), serde_json::json!("rev-1"));
    press_args.insert("focus".to_owned(), serde_json::json!("translation-loss"));
    let press_prompt = client
        .get_prompt(GetPromptRequestParams::new("press-check").with_arguments(press_args))
        .await?;
    assert_eq!(press_prompt.messages.len(), 1);

    let mut bad_focus = JsonObject::new();
    bad_focus.insert("focus".to_owned(), serde_json::json!("invalid"));
    assert!(
        client
            .get_prompt(GetPromptRequestParams::new("press-check").with_arguments(bad_focus))
            .await
            .is_err()
    );

    let mut non_str_mode = JsonObject::new();
    non_str_mode.insert("mode".to_owned(), serde_json::json!(123));
    assert!(
        client
            .get_prompt(GetPromptRequestParams::new("plan-review").with_arguments(non_str_mode))
            .await
            .is_err()
    );
    assert!(
        client
            .get_prompt(GetPromptRequestParams::new("unknown-prompt"))
            .await
            .is_err()
    );

    let focus_completions = client
        .complete_prompt_simple("press-check", "focus", "tr")
        .await?;
    assert_eq!(focus_completions, vec!["translation-loss"]);

    assert!(
        client
            .complete_prompt_argument(
                "plan-review",
                "mode",
                "e",
                Some(CompletionContext::with_arguments(HashMap::from([(
                    "review_id".to_owned(),
                    "r1".to_owned(),
                )]))),
            )
            .await
            .is_err()
    );
    assert!(
        client
            .complete_prompt_simple("plan-review", "mode", &"a".repeat(65))
            .await
            .is_err()
    );
    assert!(
        client
            .complete_prompt_simple("plan-review", "mode", "é")
            .await
            .is_err()
    );
    assert!(
        client
            .complete_resource_simple("searchright://workflow", "uri", "s")
            .await
            .is_err()
    );
    let mut ctx_params = CompleteRequestParams::new(
        Reference::for_prompt("plan-review"),
        rmcp::model::ArgumentInfo::new("mode", "f"),
    );
    ctx_params.context = Some(CompletionContext::with_arguments(HashMap::from([(
        "k".to_owned(),
        "v".to_owned(),
    )])));
    assert!(client.peer().complete(ctx_params).await.is_err());

    let mut apply_args = find_case_args("plan_review")?;
    apply_args.insert("apply".to_owned(), serde_json::json!(true));
    assert!(
        client
            .peer()
            .call_tool_once(CallToolRequestParams::new("plan_review").with_arguments(apply_args))
            .await
            .is_err()
    );

    let CallToolResponse::Task(created) = client
        .peer()
        .call_tool_once(CallToolRequestParams::new("workflow"))
        .await?
    else {
        return Err("workflow did not return task".into());
    };
    let task_id = created.task.task_id;
    client
        .peer()
        .update_task(UpdateTaskParams::new(
            task_id.clone(),
            InputResponses::new(),
        ))
        .await?;
    client
        .peer()
        .cancel_task(CancelTaskParams::new(task_id))
        .await?;

    client.cancel().await?;
    server.abort();
    Ok(())
}

#[tokio::test]
async fn elicitation_denial_and_malformed_responses_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    for (action, content) in [
        (
            ElicitationAction::Decline,
            serde_json::json!({"acknowledged": true}),
        ),
        (
            ElicitationAction::Accept,
            serde_json::json!({"acknowledged": false}),
        ),
        (
            ElicitationAction::Accept,
            serde_json::json!({"acknowledged": true, "extra": 1}),
        ),
    ] {
        let (server_transport, client_transport) = tokio::io::duplex(64 * 1024);
        let server = tokio::spawn(async move {
            let service = SearchrightServer::default()
                .serve(server_transport)
                .await
                .map_err(|error| error.to_string())?;
            service.waiting().await.map_err(|error| error.to_string())?;
            Result::<(), String>::Ok(())
        });
        let client = ConfigurableElicitClient { action, content }
            .serve_with_lifecycle(
                client_transport,
                ClientLifecycleMode::Discover {
                    preferred_versions: vec![ProtocolVersion::V_2026_07_28],
                },
            )
            .await?;

        assert!(
            client
                .read_resource(ReadResourceRequestParams::new(
                    "searchright://claim-boundary",
                ))
                .await
                .is_err()
        );

        let mut apply_args = find_case_args("plan_review")?;
        apply_args.insert("apply".to_owned(), serde_json::json!(true));
        assert!(
            client
                .call_tool(CallToolRequestParams::new("plan_review").with_arguments(apply_args))
                .await
                .is_err()
        );

        client.cancel().await?;
        server.abort();
    }

    let (server_transport, client_transport) = tokio::io::duplex(64 * 1024);
    let server = tokio::spawn(async move {
        let service = SearchrightServer::default()
            .serve(server_transport)
            .await
            .map_err(|error| error.to_string())?;
        service.waiting().await.map_err(|error| error.to_string())?;
        Result::<(), String>::Ok(())
    });
    let client = ConfigurableElicitClient {
        action: ElicitationAction::Accept,
        content: serde_json::json!({"acknowledged": true}),
    }
    .serve_with_lifecycle(
        client_transport,
        ClientLifecycleMode::Discover {
            preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        },
    )
    .await?;

    assert!(
        client
            .peer()
            .read_resource_once(
                ReadResourceRequestParams::new("searchright://claim-boundary")
                    .with_request_state("claim-boundary-form-v1"),
            )
            .await
            .is_err()
    );
    let mut wrong_key_responses = InputResponses::new();
    wrong_key_responses.insert("other".to_owned(), serde_json::json!({}));
    assert!(
        client
            .peer()
            .read_resource_once(
                ReadResourceRequestParams::new("searchright://claim-boundary")
                    .with_request_state("claim-boundary-form-v1")
                    .with_input_responses(wrong_key_responses),
            )
            .await
            .is_err()
    );
    let mut two_key_responses = InputResponses::new();
    two_key_responses.insert("a".to_owned(), serde_json::json!({}));
    two_key_responses.insert("b".to_owned(), serde_json::json!({}));
    assert!(
        client
            .peer()
            .read_resource_once(
                ReadResourceRequestParams::new("searchright://claim-boundary")
                    .with_request_state("claim-boundary-form-v1")
                    .with_input_responses(two_key_responses),
            )
            .await
            .is_err()
    );

    client.cancel().await?;
    server.abort();
    Ok(())
}

#[tokio::test]
async fn consequential_apply_tools_and_authority_boundaries()
-> Result<(), Box<dyn std::error::Error>> {
    let store_dir = TempDirGuard::new("apply")?;
    let store_root = store_dir.path().to_path_buf();
    let (server_transport, client_transport) = tokio::io::duplex(64 * 1024);
    let server_root = store_root.clone();
    let server = tokio::spawn(async move {
        let service = SearchrightServer::default()
            .with_local_store_root(server_root)
            .with_effect_authority_verifier(Arc::new(TestAuthorityVerifier {
                nonces: AtomicU64::new(0),
                fixed_nonce: None,
            }))
            .serve(server_transport)
            .await
            .map_err(|error| error.to_string())?;
        service.waiting().await.map_err(|error| error.to_string())?;
        Result::<(), String>::Ok(())
    });
    let client = ConfigurableElicitClient {
        action: ElicitationAction::Accept,
        content: serde_json::json!({"acknowledged": true}),
    }
    .serve_with_lifecycle(
        client_transport,
        ClientLifecycleMode::Discover {
            preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        },
    )
    .await?;

    let confirmation = serde_json::json!({
        "confirmation_id": "mcp-confirm-1",
        "confirmed_by": "review-lead",
        "confirmed_at": "2026-08-29T00:00:00Z"
    });

    let mut plan_apply = find_case_args("plan_review")?;
    plan_apply.insert("apply".to_owned(), serde_json::json!(true));
    plan_apply.insert("confirmation".to_owned(), confirmation.clone());
    let plan_ok = client
        .call_tool(CallToolRequestParams::new("plan_review").with_arguments(plan_apply))
        .await?;
    assert_eq!(plan_ok.is_error, Some(false));
    assert_eq!(
        plan_ok
            .structured_content
            .as_ref()
            .and_then(|value| value.pointer("/persistence/applied")),
        Some(&serde_json::json!(true))
    );

    let mut plan_preview_with_confirm = find_case_args("plan_review")?;
    plan_preview_with_confirm.insert("confirmation".to_owned(), confirmation.clone());
    assert!(
        client
            .call_tool(
                CallToolRequestParams::new("plan_review").with_arguments(plan_preview_with_confirm),
            )
            .await
            .is_err()
    );

    let mut plan_apply_no_confirm = find_case_args("plan_review")?;
    plan_apply_no_confirm.insert("apply".to_owned(), serde_json::json!(true));
    assert!(
        client
            .call_tool(
                CallToolRequestParams::new("plan_review").with_arguments(plan_apply_no_confirm),
            )
            .await
            .is_err()
    );

    let press_confirmation = serde_json::json!({
        "confirmation_id": "mcp-press-1",
        "confirmed_by": "information-specialist-2",
        "confirmed_at": "2026-08-29T00:00:00Z"
    });
    let mut press_apply = find_case_args("press_review_strategy")?;
    press_apply.insert("apply".to_owned(), serde_json::json!(true));
    press_apply.insert("confirmation".to_owned(), press_confirmation);
    let press_ok = client
        .call_tool(CallToolRequestParams::new("press_review_strategy").with_arguments(press_apply))
        .await?;
    assert_eq!(press_ok.is_error, Some(false));

    let mut press_mismatch = find_case_args("press_review_strategy")?;
    press_mismatch.insert("apply".to_owned(), serde_json::json!(true));
    press_mismatch.insert("confirmation".to_owned(), confirmation.clone());
    assert!(
        client
            .call_tool(
                CallToolRequestParams::new("press_review_strategy").with_arguments(press_mismatch),
            )
            .await
            .is_err()
    );

    let mut press_no_confirm = find_case_args("press_review_strategy")?;
    press_no_confirm.insert("apply".to_owned(), serde_json::json!(true));
    assert!(
        client
            .call_tool(
                CallToolRequestParams::new("press_review_strategy")
                    .with_arguments(press_no_confirm),
            )
            .await
            .is_err()
    );

    let mut press_preview_confirm = find_case_args("press_review_strategy")?;
    press_preview_confirm.insert("confirmation".to_owned(), confirmation);
    assert!(
        client
            .call_tool(
                CallToolRequestParams::new("press_review_strategy")
                    .with_arguments(press_preview_confirm),
            )
            .await
            .is_err()
    );

    let mut exec_apply = find_case_args("execute_search")?;
    let envelope_raw = exec_apply
        .get("envelope_json")
        .and_then(serde_json::Value::as_str)
        .ok_or("missing envelope_json")?;
    let mut envelope: serde_json::Value = serde_json::from_str(envelope_raw)?;
    if let Some(obj) = envelope.as_object_mut() {
        obj.insert("dry_run".to_owned(), serde_json::json!(false));
        obj.insert("approved_by".to_owned(), serde_json::json!("review-lead"));
    }
    exec_apply.insert(
        "envelope_json".to_owned(),
        serde_json::Value::String(serde_json::to_string(&envelope)?),
    );
    exec_apply.insert("apply".to_owned(), serde_json::json!(true));
    exec_apply.insert("commit_id".to_owned(), serde_json::json!("commit-1"));
    exec_apply.insert("confirmed_by".to_owned(), serde_json::json!("review-lead"));
    let exec_ok = client
        .call_tool(CallToolRequestParams::new("execute_search").with_arguments(exec_apply))
        .await?;
    assert_eq!(exec_ok.is_error, Some(false));

    let mut exec_preview_commit = find_case_args("execute_search")?;
    exec_preview_commit.insert("commit_id".to_owned(), serde_json::json!("c1"));
    assert!(
        client
            .call_tool(
                CallToolRequestParams::new("execute_search").with_arguments(exec_preview_commit),
            )
            .await
            .is_err()
    );

    let mut exec_missing_commit = find_case_args("execute_search")?;
    exec_missing_commit.insert("apply".to_owned(), serde_json::json!(true));
    exec_missing_commit.insert("confirmed_by".to_owned(), serde_json::json!("review-lead"));
    assert!(
        client
            .call_tool(
                CallToolRequestParams::new("execute_search").with_arguments(exec_missing_commit),
            )
            .await
            .is_err()
    );

    let mut exec_missing_confirmer = find_case_args("execute_search")?;
    exec_missing_confirmer.insert("apply".to_owned(), serde_json::json!(true));
    exec_missing_confirmer.insert("commit_id".to_owned(), serde_json::json!("c2"));
    assert!(
        client
            .call_tool(
                CallToolRequestParams::new("execute_search").with_arguments(exec_missing_confirmer),
            )
            .await
            .is_err()
    );

    let mut screening_args = find_case_args("record_screening_decision")?;
    let decision_raw = screening_args
        .get("decision_json")
        .and_then(serde_json::Value::as_str)
        .ok_or("missing decision_json")?;
    let mut decision_val: serde_json::Value = serde_json::from_str(decision_raw)?;
    if let Some(obj) = decision_val.as_object_mut() {
        obj.insert("decision".to_owned(), serde_json::json!("include"));
        obj.insert("exclusion_reason".to_owned(), serde_json::Value::Null);
    }
    screening_args.insert(
        "decision_json".to_owned(),
        serde_json::Value::String(serde_json::to_string(&decision_val)?),
    );
    let screen_ok = client
        .call_tool(
            CallToolRequestParams::new("record_screening_decision").with_arguments(screening_args),
        )
        .await?;
    assert_eq!(screen_ok.is_error, Some(false));

    let mut bad_screen = find_case_args("record_screening_decision")?;
    bad_screen.insert("policy_json".to_owned(), serde_json::json!("{"));
    assert!(
        client
            .call_tool(
                CallToolRequestParams::new("record_screening_decision").with_arguments(bad_screen),
            )
            .await
            .is_err()
    );

    client.cancel().await?;
    server.abort();

    let replay_dir = TempDirGuard::new("replay")?;
    let (server_transport, client_transport) = tokio::io::duplex(64 * 1024);
    let replay_root = replay_dir.path().to_path_buf();
    let replay_server = tokio::spawn(async move {
        let service = SearchrightServer::default()
            .with_local_store_root(replay_root)
            .with_effect_authority_verifier(Arc::new(TestAuthorityVerifier {
                nonces: AtomicU64::new(0),
                fixed_nonce: Some("fixed-authority-nonce-16"),
            }))
            .serve(server_transport)
            .await
            .map_err(|error| error.to_string())?;
        service.waiting().await.map_err(|error| error.to_string())?;
        Result::<(), String>::Ok(())
    });
    let replay_client = ConfigurableElicitClient {
        action: ElicitationAction::Accept,
        content: serde_json::json!({"acknowledged": true}),
    }
    .serve_with_lifecycle(
        client_transport,
        ClientLifecycleMode::Discover {
            preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        },
    )
    .await?;

    let mut replay_plan = find_case_args("plan_review")?;
    replay_plan.insert("apply".to_owned(), serde_json::json!(true));
    replay_plan.insert(
        "confirmation".to_owned(),
        serde_json::json!({
            "confirmation_id": "mcp-confirm-replay",
            "confirmed_by": "review-lead",
            "confirmed_at": "2026-08-29T00:00:00Z"
        }),
    );
    let first_apply = replay_client
        .call_tool(CallToolRequestParams::new("plan_review").with_arguments(replay_plan.clone()))
        .await?;
    assert_eq!(first_apply.is_error, Some(false));
    assert!(
        replay_client
            .call_tool(CallToolRequestParams::new("plan_review").with_arguments(replay_plan))
            .await
            .is_err()
    );

    let bad_commits_file = replay_dir.path().join("commits");
    fs::remove_dir_all(&bad_commits_file)?;
    fs::write(&bad_commits_file, b"not-a-directory")?;
    let mut bad_store_plan = find_case_args("plan_review")?;
    bad_store_plan.insert("apply".to_owned(), serde_json::json!(true));
    bad_store_plan.insert(
        "confirmation".to_owned(),
        serde_json::json!({
            "confirmation_id": "mcp-confirm-bad-dir",
            "confirmed_by": "review-lead",
            "confirmed_at": "2026-08-29T00:00:00Z"
        }),
    );
    assert!(
        replay_client
            .call_tool(CallToolRequestParams::new("plan_review").with_arguments(bad_store_plan))
            .await
            .is_err()
    );

    replay_client.cancel().await?;
    replay_server.abort();

    let file_root_dir = TempDirGuard::new("fileroot")?;
    let file_root = file_root_dir.path().join("not-a-dir");
    fs::write(&file_root, b"occupied")?;
    let (server_transport, client_transport) = tokio::io::duplex(64 * 1024);
    let file_server = tokio::spawn(async move {
        let service = SearchrightServer::default()
            .with_local_store_root(file_root)
            .with_effect_authority_verifier(Arc::new(TestAuthorityVerifier {
                nonces: AtomicU64::new(0),
                fixed_nonce: None,
            }))
            .serve(server_transport)
            .await
            .map_err(|error| error.to_string())?;
        service.waiting().await.map_err(|error| error.to_string())?;
        Result::<(), String>::Ok(())
    });
    let file_client = ConfigurableElicitClient {
        action: ElicitationAction::Accept,
        content: serde_json::json!({"acknowledged": true}),
    }
    .serve_with_lifecycle(
        client_transport,
        ClientLifecycleMode::Discover {
            preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        },
    )
    .await?;

    let mut file_plan = find_case_args("plan_review")?;
    file_plan.insert("apply".to_owned(), serde_json::json!(true));
    assert!(
        file_client
            .call_tool(CallToolRequestParams::new("plan_review").with_arguments(file_plan))
            .await
            .is_err()
    );
    let mut file_press = find_case_args("press_review_strategy")?;
    file_press.insert("apply".to_owned(), serde_json::json!(true));
    assert!(
        file_client
            .call_tool(
                CallToolRequestParams::new("press_review_strategy").with_arguments(file_press),
            )
            .await
            .is_err()
    );
    let mut file_exec = find_case_args("execute_search")?;
    file_exec.insert("apply".to_owned(), serde_json::json!(true));
    assert!(
        file_client
            .call_tool(CallToolRequestParams::new("execute_search").with_arguments(file_exec))
            .await
            .is_err()
    );
    let file_screen = find_case_args("record_screening_decision")?;
    assert!(
        file_client
            .call_tool(
                CallToolRequestParams::new("record_screening_decision").with_arguments(file_screen),
            )
            .await
            .is_err()
    );

    file_client.cancel().await?;
    file_server.abort();
    Ok(())
}

#[tokio::test]
async fn tool_input_validation_dialects_formats_and_facade_errors()
-> Result<(), Box<dyn std::error::Error>> {
    let (client, server) = spawn_server(
        SearchrightServer::default(),
        ClientCapabilities::default(),
        None,
    )
    .await?;

    let simple_strategy = serde_json::json!({
        "schema_version": "org.searchright.search-strategy.v1",
        "strategy_id": "strategy-simple-1",
        "review_id": "demo-paediatric-metabolic-search",
        "source_id": "medline-pubmed",
        "dialect": "pub_med",
        "query": {
            "op": "term",
            "term": {
                "text": "paediatric",
                "fields": [],
                "vocabulary": null,
                "explode": false,
                "phrase": false,
                "truncation": false
            }
        },
        "limits": {
            "publication_date": null,
            "languages": [],
            "publication_types": [],
            "filters": [],
            "rationale": []
        },
        "translated_from": null,
        "notes": []
    })
    .to_string();
    for dialect in [
        "ovid_medline",
        "embase",
        "europe_pmc",
        "cinahl_ebsco",
        "psycinfo_ovid",
        "scopus",
        "web_of_science",
        "crossref",
        "openalex",
        "clinicaltrials_gov",
        "generic_boolean",
    ] {
        let mut args = JsonObject::new();
        args.insert("document".to_owned(), serde_json::json!(simple_strategy));
        args.insert("format".to_owned(), serde_json::json!("json"));
        args.insert("dialect".to_owned(), serde_json::json!(dialect));
        let CallToolResponse::Complete(res) = client
            .peer()
            .call_tool_once(CallToolRequestParams::new("compile_strategy").with_arguments(args))
            .await?
        else {
            return Err("compile_strategy did not complete".into());
        };
        assert_eq!(res.is_error, Some(false), "{dialect}");
    }
    let mut bad_dialect = find_case_args("compile_strategy")?;
    bad_dialect.insert("dialect".to_owned(), serde_json::json!("unknown"));
    assert!(
        client
            .peer()
            .call_tool_once(
                CallToolRequestParams::new("compile_strategy").with_arguments(bad_dialect),
            )
            .await
            .is_err()
    );

    for fmt in [
        "json_lines",
        "csl_json",
        "ris",
        "nbib",
        "pubmed_xml",
        "csv",
        "bibtex",
        "endnote_xml",
    ] {
        let mut args = find_case_args("import_records")?;
        args.insert("input_format".to_owned(), serde_json::json!(fmt));
        args.insert("document".to_owned(), serde_json::json!(""));
        let CallToolResponse::Complete(_) = client
            .peer()
            .call_tool_once(CallToolRequestParams::new("import_records").with_arguments(args))
            .await?
        else {
            return Err("import_records did not complete".into());
        };
    }
    let mut bad_fmt = find_case_args("import_records")?;
    bad_fmt.insert("input_format".to_owned(), serde_json::json!("unknown"));
    assert!(
        client
            .peer()
            .call_tool_once(CallToolRequestParams::new("import_records").with_arguments(bad_fmt))
            .await
            .is_err()
    );

    for policy in ["sanitise_then_data_only", "human_inspection_required"] {
        let mut args = find_case_args("inspect_untrusted_content")?;
        args.insert("policy".to_owned(), serde_json::json!(policy));
        let CallToolResponse::Complete(res) = client
            .peer()
            .call_tool_once(
                CallToolRequestParams::new("inspect_untrusted_content").with_arguments(args),
            )
            .await?
        else {
            return Err("inspect_untrusted_content did not complete".into());
        };
        assert_eq!(res.is_error, Some(false));
    }
    let mut bad_policy = find_case_args("inspect_untrusted_content")?;
    bad_policy.insert("policy".to_owned(), serde_json::json!("unknown"));
    assert!(
        client
            .peer()
            .call_tool_once(
                CallToolRequestParams::new("inspect_untrusted_content").with_arguments(bad_policy),
            )
            .await
            .is_err()
    );

    let mut bad_doc_fmt = find_case_args("validate_plan")?;
    bad_doc_fmt.insert("format".to_owned(), serde_json::json!("toml"));
    assert!(
        client
            .peer()
            .call_tool_once(CallToolRequestParams::new("validate_plan").with_arguments(bad_doc_fmt))
            .await
            .is_err()
    );

    let mut bad_audit = JsonObject::new();
    bad_audit.insert(
        "audit_jsonl".to_owned(),
        serde_json::json!("\n{\"bad\":true}"),
    );
    assert!(
        client
            .peer()
            .call_tool_once(CallToolRequestParams::new("verify_audit").with_arguments(bad_audit))
            .await
            .is_err()
    );

    let mut bad_thresh = find_case_args("deduplicate_records")?;
    bad_thresh.insert("title_threshold".to_owned(), serde_json::json!(1.5));
    assert!(
        client
            .peer()
            .call_tool_once(
                CallToolRequestParams::new("deduplicate_records").with_arguments(bad_thresh),
            )
            .await
            .is_err()
    );

    let mut bad_json = JsonObject::new();
    bad_json.insert("records_json".to_owned(), serde_json::json!("{"));
    assert!(
        client
            .peer()
            .call_tool_once(
                CallToolRequestParams::new("deduplicate_records").with_arguments(bad_json),
            )
            .await
            .is_err()
    );

    let mut bad_prisma_out = find_case_args("generate_prisma")?;
    bad_prisma_out.insert("output".to_owned(), serde_json::json!("pdf"));
    assert!(
        client
            .peer()
            .call_tool_once(
                CallToolRequestParams::new("generate_prisma").with_arguments(bad_prisma_out),
            )
            .await
            .is_err()
    );

    let mut bad_prisma_flow = find_case_args("generate_prisma")?;
    let flow_raw = bad_prisma_flow
        .get("flow_json")
        .and_then(serde_json::Value::as_str)
        .ok_or("missing flow_json")?;
    let mut flow_val: serde_json::Value = serde_json::from_str(flow_raw)?;
    if let Some(obj) = flow_val.as_object_mut() {
        obj.insert("records_screened".to_owned(), serde_json::json!(99_999));
    }
    bad_prisma_flow.insert(
        "flow_json".to_owned(),
        serde_json::Value::String(serde_json::to_string(&flow_val)?),
    );
    let CallToolResponse::Complete(prisma_err) = client
        .peer()
        .call_tool_once(
            CallToolRequestParams::new("generate_prisma").with_arguments(bad_prisma_flow),
        )
        .await?
    else {
        return Err("generate_prisma did not complete".into());
    };
    assert_eq!(prisma_err.is_error, Some(true));

    for diag_out in ["json", "json_lines"] {
        let mut args = find_case_args("render_diagnostics")?;
        args.insert("output".to_owned(), serde_json::json!(diag_out));
        let CallToolResponse::Complete(res) = client
            .peer()
            .call_tool_once(CallToolRequestParams::new("render_diagnostics").with_arguments(args))
            .await?
        else {
            return Err("render_diagnostics did not complete".into());
        };
        assert_eq!(res.is_error, Some(false));
    }
    let mut bad_diag_out = find_case_args("render_diagnostics")?;
    bad_diag_out.insert("output".to_owned(), serde_json::json!("xml"));
    assert!(
        client
            .peer()
            .call_tool_once(
                CallToolRequestParams::new("render_diagnostics").with_arguments(bad_diag_out),
            )
            .await
            .is_err()
    );

    let mut bad_diag_doc = find_case_args("render_diagnostics")?;
    bad_diag_doc.insert(
        "document".to_owned(),
        serde_json::json!(serde_json::to_string(&serde_json::json!([{
            "schema_version": "org.searchright.diagnostic.v1",
            "code": "",
            "severity": "blocking",
            "message": "m",
            "remediation": "r",
            "evidence_ids": [],
            "path": null,
            "line": null,
            "column": null,
            "locale": "en_au",
            "blocking": true
        }]))?),
    );
    let CallToolResponse::Complete(diag_err) = client
        .peer()
        .call_tool_once(
            CallToolRequestParams::new("render_diagnostics").with_arguments(bad_diag_doc),
        )
        .await?
    else {
        return Err("render_diagnostics err did not complete".into());
    };
    assert_eq!(diag_err.is_error, Some(true));

    let mut bad_endpoint = find_case_args("authorise_endpoint")?;
    bad_endpoint.insert(
        "endpoint".to_owned(),
        serde_json::json!("https://disallowed.example.test/search"),
    );
    let CallToolResponse::Complete(endpoint_err) = client
        .peer()
        .call_tool_once(
            CallToolRequestParams::new("authorise_endpoint").with_arguments(bad_endpoint),
        )
        .await?
    else {
        return Err("authorise_endpoint did not complete".into());
    };
    assert_eq!(endpoint_err.is_error, Some(true));

    let mut bad_component = find_case_args("verify_provider_component")?;
    bad_component.insert(
        "component_base64".to_owned(),
        serde_json::json!(BASE64_STANDARD.encode(b"tampered")),
    );
    let CallToolResponse::Complete(comp_err) = client
        .peer()
        .call_tool_once(
            CallToolRequestParams::new("verify_provider_component").with_arguments(bad_component),
        )
        .await?
    else {
        return Err("verify_provider_component did not complete".into());
    };
    assert_eq!(comp_err.is_error, Some(true));

    let mut bad_bench = find_case_args("validate_benchmark_report")?;
    let bench_raw = bad_bench
        .get("document")
        .and_then(serde_json::Value::as_str)
        .ok_or("missing bench document")?;
    let mut bench_val: serde_json::Value = serde_json::from_str(bench_raw)?;
    if let Some(obj) = bench_val.as_object_mut() {
        obj.insert("benchmark_id".to_owned(), serde_json::json!(""));
    }
    bad_bench.insert(
        "document".to_owned(),
        serde_json::Value::String(serde_json::to_string(&bench_val)?),
    );
    let CallToolResponse::Complete(bench_err) = client
        .peer()
        .call_tool_once(
            CallToolRequestParams::new("validate_benchmark_report").with_arguments(bad_bench),
        )
        .await?
    else {
        return Err("validate_benchmark_report did not complete".into());
    };
    assert_eq!(bench_err.is_error, Some(true));

    let mut bad_strategy = find_case_args("validate_strategy")?;
    let strat_raw = bad_strategy
        .get("document")
        .and_then(serde_json::Value::as_str)
        .ok_or("missing strategy document")?;
    let mut strat_val: serde_json::Value = serde_json::from_str(strat_raw)?;
    if let Some(obj) = strat_val.as_object_mut() {
        obj.insert("strategy_id".to_owned(), serde_json::json!(""));
    }
    bad_strategy.insert(
        "document".to_owned(),
        serde_json::Value::String(serde_json::to_string(&strat_val)?),
    );
    let CallToolResponse::Complete(strat_err) = client
        .peer()
        .call_tool_once(
            CallToolRequestParams::new("validate_strategy").with_arguments(bad_strategy),
        )
        .await?
    else {
        return Err("validate_strategy did not complete".into());
    };
    assert_eq!(strat_err.is_error, Some(true));

    client.cancel().await?;
    server.abort();
    Ok(())
}

#[cfg(feature = "remote-http")]
mod remote_coverage {
    use std::{
        collections::BTreeMap,
        fs,
        net::SocketAddr,
        process::Stdio,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
    use serde::Serialize;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        process::Command,
    };

    use super::TempDirGuard;

    const TEST_PRIVATE_KEY: &str = include_str!("fixtures/remote-mcp-private.der.b64");
    const TEST_JWKS: &str = include_str!("fixtures/remote-mcp-jwks.json");

    #[derive(Serialize)]
    struct TestClaims {
        iss: String,
        sub: String,
        aud: serde_json::Value,
        exp: u64,
        iat: u64,
        jti: String,
        tenant_id: String,
        region: String,
        scope: serde_json::Value,
        principal_kind: &'static str,
    }

    fn base_claims(now: u64) -> TestClaims {
        TestClaims {
            iss: "https://issuer.example.test".to_owned(),
            sub: "reviewer-1".to_owned(),
            aud: serde_json::json!(["other-aud", "searchright-remote"]),
            exp: now + 300,
            iat: now,
            jti: "token-1".to_owned(),
            tenant_id: "tenant-demo".to_owned(),
            region: "AU".to_owned(),
            scope: serde_json::json!(["review_read"]),
            principal_kind: "human",
        }
    }

    fn sign_rs256(
        claims: &TestClaims,
        kid: Option<&str>,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let mut header = Header::new(Algorithm::RS256);
        header.kid = kid.map(str::to_owned);
        let key = STANDARD.decode(TEST_PRIVATE_KEY.trim())?;
        Ok(encode(&header, claims, &EncodingKey::from_rsa_der(&key))?)
    }

    fn valid_policy_json(rate: u32) -> serde_json::Value {
        serde_json::json!({
            "schema_version": "org.searchright.remote-mcp-policy.v1",
            "issuer": "https://issuer.example.test",
            "maximum_token_age_seconds": 300,
            "maximum_requests_per_minute": rate,
            "deployment_region": "AU",
            "tenant_policy": {
                "schema_version": "org.searchright.tenant-policy.v1",
                "tenant_id": "tenant-demo",
                "allowed_regions": ["AU"],
                "allowed_scopes": ["review_read"],
                "maximum_concurrent_tasks": 2,
                "external_model_processing_allowed": false,
                "restricted_full_text_persistence_allowed": false,
                "cross_tenant_aggregation_allowed": false,
                "approved_by": "fixture-owner",
                "policy_version": "fixture-1"
            }
        })
    }

    fn base_env(dir: &std::path::Path, bind: &str) -> BTreeMap<&'static str, String> {
        BTreeMap::from([
            ("SEARCHRIGHT_REMOTE_MCP_ENABLED", "1".to_owned()),
            ("SEARCHRIGHT_REMOTE_MCP_BIND", bind.to_owned()),
            ("SEARCHRIGHT_REMOTE_MCP_ALLOWED_HOST", bind.to_owned()),
            (
                "SEARCHRIGHT_REMOTE_MCP_ALLOWED_ORIGINS",
                "https://client.example.test".to_owned(),
            ),
            (
                "SEARCHRIGHT_REMOTE_MCP_AUDIENCE",
                "searchright-remote".to_owned(),
            ),
            (
                "SEARCHRIGHT_REMOTE_MCP_JWKS",
                dir.join("jwks.json").display().to_string(),
            ),
            (
                "SEARCHRIGHT_REMOTE_MCP_TENANT_POLICY",
                dir.join("policy.json").display().to_string(),
            ),
            (
                "SEARCHRIGHT_REMOTE_MCP_AUDIT_LOG",
                dir.join("audit.jsonl").display().to_string(),
            ),
            (
                "SEARCHRIGHT_REMOTE_MCP_REQUEST_TIMEOUT_SECONDS",
                "2".to_owned(),
            ),
            ("SEARCHRIGHT_REMOTE_MCP_AUTH_CONCURRENCY", "1".to_owned()),
        ])
    }

    fn run_http_bin_expect_fail(
        env_map: &BTreeMap<&'static str, String>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_searchright-mcp-http"));
        for key in [
            "SEARCHRIGHT_REMOTE_MCP_ENABLED",
            "SEARCHRIGHT_REMOTE_MCP_BIND",
            "SEARCHRIGHT_REMOTE_MCP_ALLOWED_HOST",
            "SEARCHRIGHT_REMOTE_MCP_ALLOWED_ORIGINS",
            "SEARCHRIGHT_REMOTE_MCP_AUDIENCE",
            "SEARCHRIGHT_REMOTE_MCP_JWKS",
            "SEARCHRIGHT_REMOTE_MCP_TENANT_POLICY",
            "SEARCHRIGHT_REMOTE_MCP_AUDIT_LOG",
            "SEARCHRIGHT_REMOTE_MCP_REQUEST_TIMEOUT_SECONDS",
            "SEARCHRIGHT_REMOTE_MCP_AUTH_CONCURRENCY",
        ] {
            cmd.env_remove(key);
        }
        cmd.envs(env_map.iter().map(|(k, v)| (*k, v.as_str())));
        let output = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()?;
        assert!(!output.status.success());
        Ok(())
    }

    async fn post_http(
        address: SocketAddr,
        extra_headers: &[(&str, &str)],
        body: &str,
    ) -> Result<(u16, String), Box<dyn std::error::Error>> {
        let mut stream = tokio::net::TcpStream::connect(address).await?;
        let mut raw = format!(
            "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAccept: application/json, text/event-stream\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
            body.len()
        );
        for (name, value) in extra_headers {
            raw.push_str(name);
            raw.push_str(": ");
            raw.push_str(value);
            raw.push_str("\r\n");
        }
        raw.push_str("\r\n");
        raw.push_str(body);
        stream.write_all(raw.as_bytes()).await?;
        let mut response = String::new();
        stream.read_to_string(&mut response).await?;
        let (head, resp_body) = response
            .split_once("\r\n\r\n")
            .ok_or("missing HTTP header separator")?;
        let status = head
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .ok_or("missing HTTP status line")?
            .parse::<u16>()?;
        Ok((status, resp_body.to_owned()))
    }

    #[tokio::test]
    async fn remote_config_and_policy_validation_fail_closed()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDirGuard::new("remote-cfg")?;
        fs::write(dir.path().join("jwks.json"), TEST_JWKS)?;
        fs::write(
            dir.path().join("policy.json"),
            serde_json::to_vec(&valid_policy_json(10))?,
        )?;

        let mut env_cases = Vec::new();

        let mut disabled = base_env(dir.path(), "127.0.0.1:18081");
        disabled.insert("SEARCHRIGHT_REMOTE_MCP_ENABLED", "0".to_owned());
        env_cases.push(disabled);

        let mut missing_bind = base_env(dir.path(), "127.0.0.1:18081");
        missing_bind.remove("SEARCHRIGHT_REMOTE_MCP_BIND");
        env_cases.push(missing_bind);

        let blank_bind = base_env(dir.path(), "   ");
        env_cases.push(blank_bind);

        let invalid_bind = base_env(dir.path(), "not-an-addr");
        env_cases.push(invalid_bind);

        let non_loopback = base_env(dir.path(), "192.0.2.10:8080");
        env_cases.push(non_loopback);

        let mut bad_timeout_parse = base_env(dir.path(), "127.0.0.1:18081");
        bad_timeout_parse.insert(
            "SEARCHRIGHT_REMOTE_MCP_REQUEST_TIMEOUT_SECONDS",
            "abc".to_owned(),
        );
        env_cases.push(bad_timeout_parse);

        let mut bad_timeout_range = base_env(dir.path(), "127.0.0.1:18081");
        bad_timeout_range.insert(
            "SEARCHRIGHT_REMOTE_MCP_REQUEST_TIMEOUT_SECONDS",
            "0".to_owned(),
        );
        env_cases.push(bad_timeout_range);

        let mut bad_conc_parse = base_env(dir.path(), "127.0.0.1:18081");
        bad_conc_parse.insert("SEARCHRIGHT_REMOTE_MCP_AUTH_CONCURRENCY", "abc".to_owned());
        env_cases.push(bad_conc_parse);

        let mut bad_conc_range = base_env(dir.path(), "127.0.0.1:18081");
        bad_conc_range.insert("SEARCHRIGHT_REMOTE_MCP_AUTH_CONCURRENCY", "257".to_owned());
        env_cases.push(bad_conc_range);

        let mut empty_origins = base_env(dir.path(), "127.0.0.1:18081");
        empty_origins.insert("SEARCHRIGHT_REMOTE_MCP_ALLOWED_ORIGINS", String::new());
        env_cases.push(empty_origins);

        let mut http_origin = base_env(dir.path(), "127.0.0.1:18081");
        http_origin.insert(
            "SEARCHRIGHT_REMOTE_MCP_ALLOWED_ORIGINS",
            "http://client.example.test".to_owned(),
        );
        env_cases.push(http_origin);

        let mut missing_policy = base_env(dir.path(), "127.0.0.1:18081");
        missing_policy.insert(
            "SEARCHRIGHT_REMOTE_MCP_TENANT_POLICY",
            dir.path().join("missing.json").display().to_string(),
        );
        env_cases.push(missing_policy);

        let mut bad_audit = base_env(dir.path(), "127.0.0.1:18081");
        bad_audit.insert(
            "SEARCHRIGHT_REMOTE_MCP_AUDIT_LOG",
            dir.path()
                .join("no-such-dir/audit.jsonl")
                .display()
                .to_string(),
        );
        env_cases.push(bad_audit);

        for case in &env_cases {
            run_http_bin_expect_fail(case)?;
        }

        let valid_env = base_env(dir.path(), "127.0.0.1:18081");
        fs::write(dir.path().join("policy.json"), b"{not-json")?;
        run_http_bin_expect_fail(&valid_env)?;

        let mut bad_tenant = valid_policy_json(10);
        if let Some(tp) = bad_tenant
            .get_mut("tenant_policy")
            .and_then(serde_json::Value::as_object_mut)
        {
            tp.insert("tenant_id".to_owned(), serde_json::json!(""));
        }
        fs::write(
            dir.path().join("policy.json"),
            serde_json::to_vec(&bad_tenant)?,
        )?;
        run_http_bin_expect_fail(&valid_env)?;

        let mut bad_region = valid_policy_json(10);
        if let Some(obj) = bad_region.as_object_mut() {
            obj.insert("deployment_region".to_owned(), serde_json::json!("EU"));
        }
        fs::write(
            dir.path().join("policy.json"),
            serde_json::to_vec(&bad_region)?,
        )?;
        run_http_bin_expect_fail(&valid_env)?;

        Ok(())
    }

    #[tokio::test]
    async fn remote_http_bin_auth_policy_scopes_rate_and_mcp_routes()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDirGuard::new("remote-live")?;
        let jwks_path = dir.path().join("jwks.json");
        let policy_path = dir.path().join("policy.json");
        let audit_path = dir.path().join("audit.jsonl");
        fs::write(&jwks_path, TEST_JWKS)?;
        fs::write(&policy_path, serde_json::to_vec(&valid_policy_json(6))?)?;

        let probe = std::net::TcpListener::bind("127.0.0.1:0")?;
        let address = probe.local_addr()?;
        drop(probe);

        let env_map = base_env(dir.path(), &address.to_string());
        let mut child = Command::new(env!("CARGO_BIN_EXE_searchright-mcp-http"))
            .envs(env_map.iter().map(|(k, v)| (*k, v.as_str())))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;

        for _ in 0..60 {
            if tokio::net::TcpStream::connect(address).await.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let init_body = serde_json::to_string(&serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2026-07-28",
                "capabilities": {},
                "clientInfo": {"name": "track16-remote", "version": "1"}
            }
        }))?;

        let (st, body) = post_http(address, &[], &init_body).await?;
        assert_eq!(st, 403);
        assert!(body.contains("access.transport.tls_required"));

        let (st, body) = post_http(
            address,
            &[("X-Forwarded-Proto", "https"), ("X-Request-Id", "   ")],
            &init_body,
        )
        .await?;
        assert_eq!(st, 403);
        assert!(body.contains("access.request_id.required"));

        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-no-auth"),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 401);
        assert!(body.contains("access.authentication.required"));

        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-empty-bearer"),
                ("Authorization", "Bearer "),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 401);
        assert!(body.contains("access.authentication.required"));

        let hs_token = encode(
            &Header::new(Algorithm::HS256),
            &base_claims(now),
            &EncodingKey::from_secret(b"track16-hmac-fixture"),
        )?;
        let hs_auth = format!("Bearer {hs_token}");
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-alg"),
                ("Authorization", &hs_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 401);
        assert!(body.contains("access.authentication.algorithm_denied"));

        let no_kid = format!("Bearer {}", sign_rs256(&base_claims(now), None)?);
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-no-kid"),
                ("Authorization", &no_kid),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 401);
        assert!(body.contains("access.authentication.key_id_required"));

        let valid_token = sign_rs256(&base_claims(now), Some("track34-fixture"))?;
        let valid_auth = format!("Bearer {valid_token}");

        fs::remove_file(&jwks_path)?;
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-missing-jwks"),
                ("Authorization", &valid_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 503);
        assert!(body.contains("access.identity.keys_unavailable"));

        fs::write(&jwks_path, b"{bad-jwks")?;
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-bad-jwks"),
                ("Authorization", &valid_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 503);
        assert!(body.contains("access.identity.keys_invalid"));

        fs::write(
            &jwks_path,
            serde_json::to_vec(&serde_json::json!({
                "keys": [{"kty": "RSA", "kid": "track34-fixture", "n": "!!invalid!!", "e": "AQAB"}]
            }))?,
        )?;
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-unusable-jwk"),
                ("Authorization", &valid_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 503);
        assert!(body.contains("access.identity.key_unusable"));

        fs::write(&jwks_path, TEST_JWKS)?;

        let mut no_read_claims = base_claims(now);
        no_read_claims.scope = serde_json::json!("review_write");
        let no_read_auth = format!(
            "Bearer {}",
            sign_rs256(&no_read_claims, Some("track34-fixture"))?
        );
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-no-read-scope"),
                ("Authorization", &no_read_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 403);
        assert!(body.contains("access.scope.review_read_required"));

        let mut all_scopes_claims = base_claims(now);
        all_scopes_claims.scope = serde_json::json!(
            "review_read review_write search_execute screening_recommend screening_decide tenant_admin external_write"
        );
        let all_scopes_auth = format!(
            "Bearer {}",
            sign_rs256(&all_scopes_claims, Some("track34-fixture"))?
        );
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-denied-scope"),
                ("Authorization", &all_scopes_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 403);
        assert!(body.contains("access.scope.denied.review_write"));

        let mut unknown_scope_claims = base_claims(now);
        unknown_scope_claims.scope = serde_json::json!("bogus_scope");
        let unknown_scope_auth = format!(
            "Bearer {}",
            sign_rs256(&unknown_scope_claims, Some("track34-fixture"))?
        );
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-unknown-scope"),
                ("Authorization", &unknown_scope_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 403);
        assert!(body.contains("access.scope.unknown"));

        let mut expired_leeway_claims = base_claims(now);
        expired_leeway_claims.exp = now.saturating_sub(5);
        let expired_leeway_auth = format!(
            "Bearer {}",
            sign_rs256(&expired_leeway_claims, Some("track34-fixture"))?
        );
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-expired-leeway"),
                ("Authorization", &expired_leeway_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 401);
        assert!(body.contains("access.authentication.invalid_time"));

        let mut bad_tenant_claims = base_claims(now);
        bad_tenant_claims.tenant_id = "other-tenant".to_owned();
        let bad_tenant_auth = format!(
            "Bearer {}",
            sign_rs256(&bad_tenant_claims, Some("track34-fixture"))?
        );
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-tenant"),
                ("Authorization", &bad_tenant_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 403);
        assert!(body.contains("access.tenant.mismatch"));

        let (st, _) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-ok-1"),
                ("Origin", "https://client.example.test"),
                ("Authorization", &valid_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 200);

        let (st, _) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-ok-2"),
                ("Origin", "https://disallowed-origin.example.test"),
                ("Authorization", &valid_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 403);

        let stateless_meta = serde_json::json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": {"name": "track16-remote", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {}
        });
        let call_validate = serde_json::to_string(&serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "_meta": stateless_meta,
                "name": "workflow",
                "arguments": {}
            }
        }))?;
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-ok-3"),
                ("Origin", "https://client.example.test"),
                ("Mcp-Protocol-Version", "2026-07-28"),
                ("Mcp-Method", "tools/call"),
                ("Mcp-Name", "workflow"),
                ("Authorization", &valid_auth),
            ],
            &call_validate,
        )
        .await?;
        assert_eq!(st, 200);
        assert!(body.contains("structuredContent"));

        let call_consequential = serde_json::to_string(&serde_json::json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "_meta": stateless_meta,
                "name": "plan_review",
                "arguments": {}
            }
        }))?;
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-ok-4"),
                ("Origin", "https://client.example.test"),
                ("Mcp-Protocol-Version", "2026-07-28"),
                ("Mcp-Method", "tools/call"),
                ("Mcp-Name", "plan_review"),
                ("Authorization", &valid_auth),
            ],
            &call_consequential,
        )
        .await?;
        assert_eq!(st, 200);
        assert!(body.contains("tool is unavailable over this transport"));

        let list_res = serde_json::to_string(&serde_json::json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "resources/list",
            "params": {
                "_meta": stateless_meta
            }
        }))?;
        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-ok-5"),
                ("Origin", "https://client.example.test"),
                ("Mcp-Protocol-Version", "2026-07-28"),
                ("Mcp-Method", "resources/list"),
                ("Authorization", &valid_auth),
            ],
            &list_res,
        )
        .await?;
        assert_eq!(st, 200);
        assert!(body.contains("advanced capabilities are available only over local stdio"));

        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-ok-1"),
                ("Origin", "https://client.example.test"),
                ("Authorization", &valid_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 403);
        assert!(body.contains("access.replay.request_reused"));

        let (st, _) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-ok-6"),
                ("Origin", "https://client.example.test"),
                ("Authorization", &valid_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 200);

        let (st, body) = post_http(
            address,
            &[
                ("X-Forwarded-Proto", "https"),
                ("X-Request-Id", "req-rate-7"),
                ("Origin", "https://client.example.test"),
                ("Authorization", &valid_auth),
            ],
            &init_body,
        )
        .await?;
        assert_eq!(st, 403);
        assert!(body.contains("access.rate.exceeded"));

        let audit_text = fs::read_to_string(&audit_path)?;
        assert!(audit_text.contains("\"outcome\":\"admitted\""));
        assert!(audit_text.contains("\"outcome\":\"completed\""));
        assert!(audit_text.contains("\"outcome\":\"completed_error\""));

        child.kill().await?;
        let _ = child.wait().await;
        Ok(())
    }
}
