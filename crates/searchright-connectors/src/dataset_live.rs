// Included in the existing live module to share its single guarded HTTP transport.

/// Explicit public `DataCite` Dataset metadata adapter.
#[derive(Debug, Clone)]
pub struct DataCiteProvider;

#[async_trait]
impl SearchProvider for DataCiteProvider {
    fn manifest(&self) -> ProviderManifest {
        let mut manifest = open_manifest(
            "datacite",
            "DataCite Findable datasets",
            &["api.datacite.org"],
            1_000,
        );
        concat!(env!("CARGO_PKG_VERSION"), ".datacite.parser.1").clone_into(&mut manifest.version);
        manifest.support_level = ProviderSupportLevel::FixtureBacked;
        manifest.policy_notes.push(
            "public Findable DOI metadata with fixed Dataset filter; rights and files unverified"
                .to_owned(),
        );
        manifest
    }

    fn mode(&self) -> ProviderMode {
        ProviderMode::Live
    }

    fn endpoint_label(&self) -> Option<String> {
        Some(super::DATACITE_ENDPOINT.to_owned())
    }

    async fn execute_page(&self, request: &SearchRequest) -> Result<ProviderPage, ProviderError> {
        if !request.policy.live_enabled {
            return Err(ProviderError::LiveDisabled("datacite".to_owned()));
        }
        let query = super::DataCiteRequest {
            query: request.strategy.query.clone(),
            cursor: request.cursor.clone(),
            page_size: request.page_size,
        };
        let (payload, digest) = fetch_json("datacite", query.endpoint()?, request).await?;
        let mut page = super::parse_datacite_page(&payload, &query)?;
        page.diagnostics
            .insert("raw_response_digest".to_owned(), Value::String(digest));
        Ok(page)
    }
}

/// Explicit GEO `DataSets` `ESearch` plus `ESummary` discovery adapter.
#[derive(Debug, Clone)]
pub struct GeoProvider;

#[async_trait]
impl SearchProvider for GeoProvider {
    fn manifest(&self) -> ProviderManifest {
        let mut manifest = open_manifest(
            "geo",
            "NCBI GEO DataSets",
            &["eutils.ncbi.nlm.nih.gov"],
            1_000,
        );
        concat!(env!("CARGO_PKG_VERSION"), ".geo.parser.1").clone_into(&mut manifest.version);
        manifest.support_level = ProviderSupportLevel::FixtureBacked;
        manifest.policy_notes.push("native gds discovery; each ESearch and ESummary shares NCBI request admission; assay, rights and files unverified".to_owned());
        manifest
    }

    fn mode(&self) -> ProviderMode {
        ProviderMode::Live
    }

    fn endpoint_label(&self) -> Option<String> {
        Some(super::GEO_SEARCH_ENDPOINT.to_owned())
    }

    async fn execute_page(&self, _: &SearchRequest) -> Result<ProviderPage, ProviderError> {
        Err(ProviderError::InvalidRequest(
            "GEO multi-request execution requires registry admission".to_owned(),
        ))
    }

    async fn execute_page_with_context(
        &self,
        request: &SearchRequest,
        context: &mut PageExecutionContext<'_>,
    ) -> Result<ProviderPage, ProviderError> {
        self.execute_with(request, context, &HttpBytes).await
    }
}

impl GeoProvider {
    async fn execute_with(
        &self,
        request: &SearchRequest,
        context: &mut PageExecutionContext<'_>,
        transport: &dyn ByteTransport,
    ) -> Result<ProviderPage, ProviderError> {
        if !request.policy.live_enabled {
            return Err(ProviderError::LiveDisabled("geo".to_owned()));
        }
        let offset = request
            .cursor
            .as_deref()
            .map_or(Ok(0_u64), str::parse::<u64>)
            .map_err(|_| ProviderError::InvalidRequest("invalid GEO cursor".to_owned()))?;
        let query = super::GeoSearchRequest {
            query: request.strategy.query.clone(),
            offset,
            page_size: request.page_size,
        };
        let maximum = request
            .policy
            .max_response_bytes
            .unwrap_or(DEFAULT_MAX_RESPONSE_BYTES);
        let endpoint = query.endpoint()?;
        let search_bytes = context
            .run_subrequest(|| transport.fetch("geo", endpoint, request, maximum))
            .await?;
        enforce_byte_limit(&search_bytes, maximum)?;
        let payload = decode_json("geo", &search_bytes)?;
        let (count, ids, translation) = super::parse_geo_search_page(&payload, &query)?;
        let mut digests = vec![Value::String(
            blake3::hash(&search_bytes).to_hex().to_string(),
        )];
        let mut page = if ids.is_empty() {
            ProviderPage {
                schema_version: evidence_search_contracts::PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
                records: Vec::new(),
                next_cursor: None,
                total_available: Some(count),
                diagnostics: BTreeMap::new(),
            }
        } else {
            let endpoint = super::geo_summary_endpoint(&ids)?;
            let bytes = context
                .run_subrequest(|| transport.fetch("geo", endpoint, request, maximum))
                .await?;
            enforce_byte_limit(&bytes, maximum)?;
            digests.push(Value::String(blake3::hash(&bytes).to_hex().to_string()));
            let payload = decode_json("geo", &bytes)?;
            super::parse_geo_summary_page(&payload, &ids, translation.as_deref())?
        };
        let next = offset.checked_add(ids.len() as u64).ok_or_else(|| {
            ProviderError::InvalidRequest("GEO result offset overflow".to_owned())
        })?;
        page.total_available = Some(count);
        page.next_cursor = (next < count).then(|| next.to_string());
        page.diagnostics
            .insert("raw_response_digests".to_owned(), Value::Array(digests));
        if let Some(translation) = translation {
            page.diagnostics.insert(
                "source_query_translation".to_owned(),
                Value::String(translation),
            );
        }
        Ok(page)
    }
}

/// Register only the explicit dataset-discovery adapters. Registration makes no network call.
/// GEO shares the same registry-local NCBI rate group as PubMed and `EFetch`.
pub fn register_dataset_live_providers(
    registry: &mut ProviderRegistry,
) -> Result<(), ProviderError> {
    register_omicsdi_candidate(registry)?;
    registry.register(Arc::new(DataCiteProvider))?;
    registry.register_with_rate_group(Arc::new(GeoProvider), NCBI_RATE_GROUP)
}
