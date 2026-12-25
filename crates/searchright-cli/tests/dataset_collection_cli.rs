//! The actual local CLI boundary, including preview and explicit fixture execution.
#![allow(
    clippy::indexing_slicing,
    reason = "fixed synthetic JSON fixtures deliberately fail the test on shape drift"
)]
use std::{path::PathBuf, process::Command};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn source_collect_preview_and_fixture_have_distinct_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let manifest = root().join("contracts/examples/dataset-collection-manifest.v1.json");
    let fixtures = root().join("tests/fixtures/dataset-collection-pages.json");
    let preview = Command::new(env!("CARGO_BIN_EXE_searchright"))
        .args(["source", "collect"])
        .arg(&manifest)
        .args(["--producer-revision", REVISION])
        .output()?;
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&preview.stdout)?;
    assert_eq!(value["execution"], "preview");
    assert!(value.get("records").is_none());
    let fixture = Command::new(env!("CARGO_BIN_EXE_searchright"))
        .args(["source", "collect"])
        .arg(&manifest)
        .args(["--producer-revision", REVISION, "--fixtures"])
        .arg(&fixtures)
        .output()?;
    assert!(
        fixture.status.success(),
        "{}",
        String::from_utf8_lossy(&fixture.stderr)
    );
    let value: searchright::contracts::DatasetCollection = serde_json::from_slice(&fixture.stdout)?;
    searchright::contracts::Validate::validate(&value)?;
    assert_eq!(value.records.len(), 3);
    assert!(value.sources.iter().all(|source| {
        source
            .receipt
            .as_ref()
            .is_some_and(|receipt| receipt.execution_mode == "fixture")
    }));
    Ok(())
}

#[test]
fn source_collect_refuses_ambiguous_mode_and_unpinned_revision()
-> Result<(), Box<dyn std::error::Error>> {
    let manifest = root().join("contracts/examples/dataset-collection-manifest.v1.json");
    for arguments in [
        vec![
            "--producer-revision",
            REVISION,
            "--live",
            "--fixtures",
            "unused.json",
        ],
        vec!["--producer-revision", "main"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_searchright"))
            .args(["source", "collect"])
            .arg(&manifest)
            .args(arguments)
            .output()?;
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    }
    Ok(())
}

#[test]
fn source_collect_live_requires_manifest_permission() -> Result<(), Box<dyn std::error::Error>> {
    let result = Command::new(env!("CARGO_BIN_EXE_searchright"))
        .args(["source", "collect"])
        .arg(root().join("contracts/examples/dataset-collection-manifest.v1.json"))
        .args(["--producer-revision", REVISION, "--live"])
        .output()?;
    assert_eq!(result.status.code(), Some(3));
    assert!(result.stdout.is_empty());
    let error: serde_json::Value = serde_json::from_slice(&result.stderr)?;
    assert_eq!(error["code"], "cli.contract_or_authority");
    assert_eq!(error["stage"], "collect-datasets");
    assert_eq!(error["partial_output_safe"], false);
    Ok(())
}

#[test]
fn public_references_are_explicit_and_evidence_bound() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = root().join("contracts/examples/reference-collection-manifest.v1.json");
    let command = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_searchright"))
            .args(["source", "references"])
            .arg(&manifest)
            .arg("--producer-revision")
            .arg(REVISION)
            .args(flags)
            .output()
    };
    let preview = command(&[])?;
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let summary: serde_json::Value = serde_json::from_slice(&preview.stdout)?;
    assert_eq!(summary["mode"], "preview");
    assert_eq!(summary["requests"], 5);
    assert!(summary.get("outcomes").is_none());
    let fixture = command(&["--fixture"])?;
    assert!(
        fixture.status.success(),
        "{}",
        String::from_utf8_lossy(&fixture.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&fixture.stdout)?;
    assert_eq!(result["manifest_sha256"], summary["manifest_sha256"]);
    assert_eq!(result["mode"], "fixture");
    assert_eq!(result["scientific_admission"], false);
    let rows = result["outcomes"].as_array().ok_or("absent outcomes")?;
    assert_eq!(rows.len(), 5);
    for row in rows {
        let receipt = &row["result"];
        assert_eq!(receipt["mode"], "fixture");
        assert_eq!(receipt["status"], "complete");
        assert_eq!(receipt["records"], 0);
        assert_eq!(receipt["pages"], 1);
        assert_eq!(receipt["strategy_id"], row["id"]);
        assert_eq!(receipt["references"], serde_json::json!([]));
        assert_eq!(receipt["run_id"], result["source_revision"]);
    }
    assert!(!command(&["--fixture", "--live"])?.status.success());
    // The submitted manifest denies live operation even in a live-capable build.
    assert!(!command(&["--live"])?.status.success());
    Ok(())
}
