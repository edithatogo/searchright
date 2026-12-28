//! Integration coverage tests for `searchright-interchange`.

#![forbid(unsafe_code)]

use searchright_contracts::{
    BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION, BibliographicRecord, InterchangeFormat, RecordIdentifiers,
    RecordKind,
};
use searchright_interchange::{
    InterchangeError, export_records, import_bibtex, import_csv, import_records,
};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn sample_record(native_id: &str, kind: RecordKind) -> BibliographicRecord {
    BibliographicRecord {
        schema_version: BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION.to_owned(),
        record_id: format!("rec-{native_id}"),
        source_receipt_id: "rcpt-cov".to_owned(),
        native_id: native_id.to_owned(),
        kind,
        identifiers: RecordIdentifiers::default(),
        title: format!("Title {native_id}"),
        abstract_text: None,
        authors: Vec::new(),
        container_title: None,
        publication_year: None,
        publication_date: None,
        languages: Vec::new(),
        subjects: Vec::new(),
        urls: Vec::new(),
        provider_metadata: Value::Null,
    }
}

#[test]
fn unsupported_import_and_export_formats_return_explicit_errors() {
    for format in [
        InterchangeFormat::Parquet,
        InterchangeFormat::Custom("yaml".to_owned()),
    ] {
        assert!(matches!(
            import_records("[]", format.clone(), "rcpt-cov"),
            Err(InterchangeError::UnsupportedImport(_))
        ));
        assert!(matches!(
            export_records(&[], format),
            Err(InterchangeError::UnsupportedExport(_))
        ));
    }
}

#[test]
fn searchright_json_and_jsonl_quarantine_invalid_and_malformed_records() -> TestResult {
    let mut invalid = sample_record("bad-year", RecordKind::JournalArticle);
    invalid.publication_year = Some(50_000);
    let valid = sample_record("good-1", RecordKind::JournalArticle);

    let array_input = serde_json::to_string(&vec![valid.clone(), invalid.clone()])?;
    let array_res = import_records(&array_input, InterchangeFormat::SearchrightJson, "rcpt-cov")?;
    assert_eq!(array_res.records.len(), 1);
    assert_eq!(array_res.quarantined.first().map(|q| q.index), Some(2));

    let lines_input = format!(
        "\n{}\n{}\n{{not valid json\n",
        serde_json::to_string(&valid)?,
        serde_json::to_string(&invalid)?
    );
    let lines_res = import_records(&lines_input, InterchangeFormat::JsonLines, "rcpt-cov")?;
    assert_eq!(lines_res.records.len(), 1);
    let lines: Vec<usize> = lines_res.quarantined.iter().map(|q| q.start_line).collect();
    assert_eq!(lines, vec![3, 4]);
    Ok(())
}

#[test]
fn csl_json_import_covers_kinds_missing_titles_and_validation_quarantine() -> TestResult {
    let input = json!([
        {"id": "c1", "type": "paper-conference", "title": "Conf Paper"},
        {"id": "c2", "type": "thesis", "title": "Thesis Work"},
        {"id": "c3", "type": "report", "title": "Tech Report"},
        {"id": "c4", "type": "dataset", "title": "Open Dataset"},
        {"id": "c5", "type": "book"},
        {"id": "c6", "title": "No Type"},
        {"id": "bad-csl", "type": "article-journal", "title": "Bad Year", "issued": {"date-parts": [[50000]]}}
    ]);
    let res = import_records(
        &serde_json::to_string(&input)?,
        InterchangeFormat::CslJson,
        "rcpt-cov",
    )?;
    assert_eq!(res.quarantined.len(), 1);
    assert!(res.warnings.iter().any(|w| w.contains("had no title")));
    let kinds: Vec<RecordKind> = res.records.into_iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            RecordKind::Conference,
            RecordKind::Thesis,
            RecordKind::Report,
            RecordKind::Dataset,
            RecordKind::Other("book".to_owned()),
            RecordKind::Other("csl".to_owned()),
        ]
    );
    Ok(())
}

#[test]
fn csl_json_export_covers_all_kinds_literal_authors_and_empty_authors() -> TestResult {
    let mut custom = sample_record("other-1", RecordKind::Other("book".to_owned()));
    custom.authors = vec!["Ada Lovelace".to_owned()];
    custom.provider_metadata = json!({
        "id": "other-1",
        "type": "book",
        "author": [{"literal": "Ada Lovelace"}]
    });

    let mut cleared_authors = sample_record("cleared-1", RecordKind::Conference);
    cleared_authors.provider_metadata = json!({
        "id": "cleared-1",
        "type": "paper-conference",
        "author": [{"literal": "Removed Author"}]
    });

    let records = vec![
        custom,
        cleared_authors,
        sample_record("thesis-1", RecordKind::Thesis),
        sample_record("report-1", RecordKind::Report),
        sample_record("dataset-1", RecordKind::Dataset),
        sample_record("preprint-1", RecordKind::Preprint),
    ];
    let exported = export_records(&records, InterchangeFormat::CslJson)?;
    let parsed: Vec<Value> = serde_json::from_str(&exported)?;
    let types: Vec<Option<&str>> = parsed
        .iter()
        .map(|item| item.get("type").and_then(Value::as_str))
        .collect();
    assert_eq!(
        types,
        vec![
            Some("book"),
            Some("paper-conference"),
            Some("thesis"),
            Some("report"),
            Some("dataset"),
            Some("article"),
        ]
    );
    assert!(parsed.get(1).and_then(|v| v.get("author")).is_none());
    Ok(())
}

#[test]
fn ris_nbib_and_csv_cover_eof_kinds_warnings_and_quarantine() -> TestResult {
    // RIS without trailing ER or blank line exercises EOF block flush, untitled warning, and all kinds.
    let ris_input = concat!(
        "TY  - PREPRINT\nID  - r1\nTI  - Preprint Study\nER  - \n\n",
        "TY  - CONF\nID  - r2\nTI  - Conf Study\nER  - \n\n",
        "TY  - THES\nID  - r3\nTI  - Thesis Study\nER  - \n\n",
        "TY  - RPRT\nID  - r4\nTI  - Report Study\nER  - \n\n",
        "TY  - BOOK\nID  - r5\nKW  -    \nER  - \n\n",
        "TY  - JOUR\nID  - r6\nAU  - Smith, J."
    );
    let ris_res = import_records(ris_input, InterchangeFormat::Ris, "rcpt-cov")?;
    assert_eq!(ris_res.quarantined.len(), 1);
    let kinds: Vec<RecordKind> = ris_res.records.into_iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            RecordKind::Preprint,
            RecordKind::Conference,
            RecordKind::Thesis,
            RecordKind::Report,
            RecordKind::JournalArticle,
        ]
    );
    assert!(ris_res.warnings.iter().any(|w| w.contains("had no title")));

    let all_kinds = [
        sample_record("k1", RecordKind::Conference),
        sample_record("k2", RecordKind::Thesis),
        sample_record("k3", RecordKind::Report),
        sample_record("k4", RecordKind::Dataset),
        sample_record("k5", RecordKind::Preprint),
    ];
    let ris_exported = export_records(&all_kinds, InterchangeFormat::Ris)?;
    assert!(ris_exported.contains("TY  - CONF"));
    assert!(ris_exported.contains("TY  - THES"));
    assert!(ris_exported.contains("TY  - RPRT"));
    assert!(ris_exported.contains("TY  - DATA"));
    assert!(ris_exported.contains("TY  - GEN"));

    let csv_res = import_csv("id,title\nrow-1,\n", "rcpt-cov")?;
    assert_eq!(csv_res.records.len(), 1);
    assert!(csv_res.warnings.iter().any(|w| w.contains("had no title")));
    Ok(())
}

#[test]
fn bibtex_import_and_export_cover_quarantine_escapes_and_entry_types() -> TestResult {
    let bib = concat!(
        "stray preamble text\n",
        "@inproceedings{conf1,, title = {Conf \\{Escaped\\} \"Quote\"}}\n",
        "@phdthesis{thes1, author = {Doe, Jane}}\n",
        "@techreport{rep1, title = {Report Title}}\n",
        "@book{book1, title = {}}\n",
        "@misc{onlykey}\n",
        "trailing stray text\n",
        "@article broken_no_delim"
    );
    let res = import_bibtex(bib, "rcpt-cov")?;
    assert_eq!(res.quarantined.len(), 4);
    let kinds: Vec<RecordKind> = res.records.iter().map(|r| r.kind.clone()).collect();
    assert_eq!(
        kinds,
        vec![
            RecordKind::Conference,
            RecordKind::Thesis,
            RecordKind::Report,
            RecordKind::Other("misc".to_owned()),
        ]
    );
    assert_eq!(
        res.records.get(1).map(|r| r.title.as_str()),
        Some("Untitled imported record")
    );

    let exported = export_records(&res.records, InterchangeFormat::Bibtex)?;
    assert!(exported.contains("@inproceedings{conf1,"));
    assert!(exported.contains("@phdthesis{thes1,"));
    assert!(exported.contains("@techreport{rep1,"));
    assert!(exported.contains("@misc{bibtex-"));
    Ok(())
}

#[test]
fn xml_import_and_export_cover_structured_authors_and_empty_optional_sections() -> TestResult {
    let pubmed_xml = concat!(
        "<PubmedArticleSet><PubmedArticle><MedlineCitation>",
        "<PMID>987654</PMID>",
        "<Article><ArticleTitle>Structured Author Study</ArticleTitle>",
        "<AuthorList>",
        "<Author><LastName>Lovelace</LastName><ForeName>Ada</ForeName></Author>",
        "<Author><LastName>Turing</LastName><Initials>AM</Initials></Author>",
        "</AuthorList>",
        "</Article></MedlineCitation></PubmedArticle></PubmedArticleSet>"
    );
    let imported = import_records(pubmed_xml, InterchangeFormat::PubmedXml, "rcpt-cov")?;
    assert_eq!(imported.records.len(), 1);
    assert_eq!(
        imported.records.first().map(|r| r.authors.as_slice()),
        Some(["Lovelace, Ada".to_owned(), "Turing, AM".to_owned()].as_slice())
    );

    let minimal = vec![sample_record("min-1", RecordKind::JournalArticle)];
    let pubmed_exported = export_records(&minimal, InterchangeFormat::PubmedXml)?;
    assert!(!pubmed_exported.contains("<AuthorList>"));
    assert!(!pubmed_exported.contains("<Journal>"));

    let endnote_exported = export_records(&minimal, InterchangeFormat::EndnoteXml)?;
    assert!(!endnote_exported.contains("<contributors>"));
    Ok(())
}
