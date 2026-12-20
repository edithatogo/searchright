// Included beside existing scripted PubMed tests to reuse the transport harness.

struct ScriptedGeo {
    transport: Arc<ScriptedBytes>,
}

#[async_trait]
impl SearchProvider for ScriptedGeo {
    fn manifest(&self) -> ProviderManifest {
        GeoProvider.manifest()
    }
    fn mode(&self) -> ProviderMode {
        ProviderMode::Live
    }
    fn endpoint_label(&self) -> Option<String> {
        GeoProvider.endpoint_label()
    }
    async fn execute_page(&self, request: &SearchRequest) -> Result<ProviderPage, ProviderError> {
        GeoProvider.execute_page(request).await
    }
    async fn execute_page_with_context(
        &self,
        request: &SearchRequest,
        context: &mut PageExecutionContext<'_>,
    ) -> Result<ProviderPage, ProviderError> {
        GeoProvider
            .execute_with(request, context, self.transport.as_ref())
            .await
    }
}

fn geo_adapter() -> Result<Arc<ScriptedGeo>, serde_json::Error> {
    let summary = serde_json::json!({"result":{"uids":["1"],"1":{"uid":"1","accession":"GSE1","entrytype":"GSE","title":"Synthetic GEO dataset","pubmedids":[]}}});
    Ok(Arc::new(ScriptedGeo {
        transport: Arc::new(ScriptedBytes {
            replies: Mutex::new(vec![search(1, &["1"]), serde_json::to_vec(&summary)?].into()),
            calls: std::sync::Mutex::new(Vec::new()),
            factories: AtomicUsize::new(0),
            fail_second: AtomicBool::new(false),
        }),
    }))
}

#[tokio::test(start_paused = true)]
async fn geo_subrequests_share_ncbi_admission_with_pubmed() -> TestResult {
    let geo = geo_adapter()?;
    let pubmed = adapter(false, vec![search(0, &[])])?;
    let mut registry = ProviderRegistry::new();
    registry.register_with_rate_group(geo.clone(), NCBI_RATE_GROUP)?;
    registry.register_with_rate_group(pubmed.clone(), NCBI_RATE_GROUP)?;
    let result = registry
        .execute("geo", request(), "GEO fixture transport")
        .await?;
    assert!(result.complete);
    assert_eq!(result.records.len(), 1);
    registry
        .execute("pubmed", request(), "PubMed fixture transport")
        .await?;
    let summary_time = {
        let calls = geo
            .transport
            .calls
            .lock()
            .map_err(|_| "calls poisoned")?
            .clone();
        assert_eq!(calls.len(), 2);
        let first = calls.first().ok_or("first request missing")?;
        let second = calls.get(1).ok_or("summary missing")?;
        assert!(first.0.contains("db=gds"));
        assert!(second.0.contains("esummary.fcgi"));
        assert!(second.1.duration_since(first.1) >= std::time::Duration::from_secs(1));
        second.1
    };
    let pubmed_time = pubmed
        .transport
        .calls
        .lock()
        .map_err(|_| "calls poisoned")?
        .first()
        .ok_or("PubMed request missing")?
        .1;
    assert!(pubmed_time.duration_since(summary_time) >= std::time::Duration::from_secs(1));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn geo_live_permission_and_each_response_byte_budget_precede_export() -> TestResult {
    let geo = geo_adapter()?;
    let mut registry = ProviderRegistry::new();
    registry.register_with_rate_group(geo.clone(), NCBI_RATE_GROUP)?;
    let mut denied = request();
    denied.policy.live_enabled = false;
    assert!(
        registry
            .execute("geo", denied, "GEO fixture transport")
            .await
            .is_err()
    );
    assert_eq!(geo.transport.factories.load(Ordering::SeqCst), 0);
    let mut bounded = request();
    bounded.policy.max_response_bytes = Some(80);
    assert!(matches!(
        registry
            .execute("geo", bounded, "GEO fixture transport")
            .await,
        Err(ProviderError::BudgetExceeded {
            kind: "response_bytes",
            limit: 80
        })
    ));
    assert_eq!(geo.transport.factories.load(Ordering::SeqCst), 2);
    Ok(())
}
