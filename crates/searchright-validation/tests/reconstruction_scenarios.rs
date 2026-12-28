//! Integration tests for Track 43.2 literal and plausible query reconstruction scenarios.

use std::error::Error;

use searchright_validation::ValidationError;
use searchright_validation::reconstruction::{
    FrozenAssumption, ReconstructionMode, ReconstructionScenario, ReconstructionScenarioSetReport,
    validate_reconstruction_scenarios,
};

type TestResult = Result<(), Box<dyn Error>>;

const REPORT_ID: &str = "report-track-43-2";

fn frozen_assumption(
    id: &str,
    category: &str,
    description: &str,
    frozen_before_execution: bool,
) -> FrozenAssumption {
    FrozenAssumption {
        assumption_id: id.to_owned(),
        category: category.to_owned(),
        description: description.to_owned(),
        frozen_before_execution,
        evidence_location_ref: Some("appendix-table-s2".to_owned()),
    }
}

fn literal_scenario(
    scenario_id: &str,
    query: &str,
    executable_as_written: bool,
    syntax_defect_note: Option<&str>,
) -> ReconstructionScenario {
    ReconstructionScenario {
        scenario_id: scenario_id.to_owned(),
        report_id: REPORT_ID.to_owned(),
        source_label: "medline-native-interface".to_owned(),
        mode: ReconstructionMode::LiteralAsPublished,
        published_native_query: query.to_owned(),
        reconstructed_query: query.to_owned(),
        assumptions: Vec::new(),
        silently_auto_repaired: false,
        executable_as_written,
        syntax_defect_note: syntax_defect_note.map(str::to_owned),
    }
}

fn reconstructed_scenario(
    scenario_id: &str,
    mode: ReconstructionMode,
    published_query: &str,
    reconstructed_query: &str,
    assumptions: Vec<FrozenAssumption>,
) -> ReconstructionScenario {
    ReconstructionScenario {
        scenario_id: scenario_id.to_owned(),
        report_id: REPORT_ID.to_owned(),
        source_label: "medline-native-interface".to_owned(),
        mode,
        published_native_query: published_query.to_owned(),
        reconstructed_query: reconstructed_query.to_owned(),
        assumptions,
        silently_auto_repaired: false,
        executable_as_written: true,
        syntax_defect_note: None,
    }
}

fn assert_invariant_err(
    result: Result<ReconstructionScenarioSetReport, ValidationError>,
) -> TestResult {
    match result {
        Err(ValidationError::Invariant(_)) => Ok(()),
        Err(other) => Err(format!("expected ValidationError::Invariant, got {other}").into()),
        Ok(report) => Err(format!("expected error, got report {report:?}").into()),
    }
}

#[test]
fn valid_literal_plausible_clarified_and_corrected_scenarios_succeed() -> TestResult {
    let published = "(asthma[tiab] OR wheez*[tiab]) AND child[mh]";
    let scenarios = vec![
        reconstructed_scenario(
            "scn-z-corrected",
            ReconstructionMode::LabelledCorrected,
            published,
            "(asthma[Title/Abstract] OR wheez*[Title/Abstract]) AND child[MeSH Terms]",
            vec![frozen_assumption(
                "asm-tag-norm",
                "field_tag_explicit",
                "Expanded shorthand field tags to canonical interface qualifiers.",
                true,
            )],
        ),
        reconstructed_scenario(
            "scn-b-plausible-narrow",
            ReconstructionMode::PlausibleDefensible,
            published,
            "(asthma[tiab] OR wheeze[tiab]) AND child[mh:noexp]",
            vec![frozen_assumption(
                "asm-noexp",
                "explosion_scope",
                "Interpreted ambiguous MeSH entry without automatic explosion.",
                true,
            )],
        ),
        reconstructed_scenario(
            "scn-c-plausible-broad",
            ReconstructionMode::PlausibleDefensible,
            published,
            "(asthma[all] OR wheez*[all]) AND child[mh]",
            vec![
                frozen_assumption(
                    "asm-all-fields",
                    "field_scope",
                    "Assumed unlabelled sub-clause searched all fields.",
                    true,
                ),
                frozen_assumption(
                    "asm-truncation",
                    "wildcard_retention",
                    "Preserved right-hand truncation operator.",
                    true,
                ),
            ],
        ),
        reconstructed_scenario(
            "scn-d-clarified",
            ReconstructionMode::AuthorClarified,
            published,
            "(asthma[tiab] OR wheezing[tiab]) AND child[mh]",
            vec![frozen_assumption(
                "asm-author-email",
                "author_correspondence",
                "Corresponding author confirmed unstemmed 'wheezing' was executed.",
                true,
            )],
        ),
        literal_scenario("scn-a-literal", published, true, None),
    ];

    let summary = validate_reconstruction_scenarios(REPORT_ID, &scenarios)?;
    assert_eq!(summary.report_id, REPORT_ID);
    assert_eq!(summary.scenario_count, 5);
    assert!(summary.has_literal_baseline);
    assert!(summary.literal_executable);
    assert_eq!(summary.plausible_scenario_count, 2);
    assert_eq!(summary.corrected_scenario_count, 1);
    assert_eq!(summary.total_frozen_assumptions, 5);
    assert!(!summary.silent_auto_repair_detected);
    assert_eq!(
        summary.scenario_ids,
        vec![
            "scn-a-literal".to_owned(),
            "scn-b-plausible-narrow".to_owned(),
            "scn-c-plausible-broad".to_owned(),
            "scn-d-clarified".to_owned(),
            "scn-z-corrected".to_owned(),
        ]
    );

    Ok(())
}

#[test]
fn non_executable_literal_preserved_alongside_alternatives() -> TestResult {
    let broken_published = "(asthma[tiab] OR wheez*[tiab] AND child[mh]";
    let scenarios = vec![
        literal_scenario(
            "scn-literal-broken",
            broken_published,
            false,
            Some("Missing closing parenthesis after 'wheez*[tiab]'."),
        ),
        reconstructed_scenario(
            "scn-plausible-inner",
            ReconstructionMode::PlausibleDefensible,
            broken_published,
            "(asthma[tiab] OR wheez*[tiab]) AND child[mh]",
            vec![frozen_assumption(
                "asm-paren-inner",
                "precedence_interpretation",
                "Closed grouping before AND operator.",
                true,
            )],
        ),
        reconstructed_scenario(
            "scn-labelled-outer",
            ReconstructionMode::LabelledCorrected,
            broken_published,
            "(asthma[tiab] OR (wheez*[tiab] AND child[mh]))",
            vec![frozen_assumption(
                "asm-paren-outer",
                "syntax_repair",
                "Explicitly closed outer parenthesis at end of strategy.",
                true,
            )],
        ),
    ];

    let summary = validate_reconstruction_scenarios(REPORT_ID, &scenarios)?;
    assert!(summary.has_literal_baseline);
    assert!(!summary.literal_executable);
    assert_eq!(summary.scenario_count, 3);
    assert_eq!(summary.plausible_scenario_count, 1);
    assert_eq!(summary.corrected_scenario_count, 1);
    assert_eq!(summary.total_frozen_assumptions, 2);
    assert!(!summary.silent_auto_repair_detected);

    // Adding a second executable literal still keeps literal_executable == false.
    let mut mixed_literals = scenarios;
    mixed_literals.push(literal_scenario(
        "scn-literal-secondary-ok",
        "asthma[tiab]",
        true,
        None,
    ));
    let mixed_summary = validate_reconstruction_scenarios(REPORT_ID, &mixed_literals)?;
    assert!(!mixed_summary.literal_executable);

    Ok(())
}

#[test]
fn rejects_silent_auto_repair_flag() -> TestResult {
    let mut literal = literal_scenario("scn-literal", "asthma[tiab]", true, None);
    literal.silently_auto_repaired = true;

    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &[literal]))?;

    let mut plausible = reconstructed_scenario(
        "scn-plausible",
        ReconstructionMode::PlausibleDefensible,
        "asthma[tiab",
        "asthma[tiab]",
        vec![frozen_assumption(
            "asm-bracket",
            "syntax_repair",
            "Closed missing bracket.",
            true,
        )],
    );
    plausible.silently_auto_repaired = true;

    let scenarios = vec![
        literal_scenario(
            "scn-literal",
            "asthma[tiab",
            false,
            Some("Unclosed field qualifier bracket."),
        ),
        plausible,
    ];
    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &scenarios))
}

#[test]
fn rejects_literal_query_mutation_including_parens_and_whitespace() -> TestResult {
    let missing_paren = literal_scenario(
        "scn-literal-paren-fix",
        "(asthma[tiab] OR copd[tiab]",
        false,
        Some("Missing closing parenthesis."),
    );
    let mut fixed_paren = missing_paren;
    fixed_paren.reconstructed_query = "(asthma[tiab] OR copd[tiab])".to_owned();
    fixed_paren.executable_as_written = true;
    fixed_paren.syntax_defect_note = None;

    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &[fixed_paren]))?;

    let mut trimmed_whitespace =
        literal_scenario("scn-literal-whitespace-fix", "  asthma[tiab]  ", true, None);
    trimmed_whitespace.reconstructed_query = "asthma[tiab]".to_owned();

    assert_invariant_err(validate_reconstruction_scenarios(
        REPORT_ID,
        &[trimmed_whitespace],
    ))
}

#[test]
fn rejects_non_executable_literal_missing_syntax_defect_note() -> TestResult {
    let missing_note = literal_scenario("scn-literal-broken", "(asthma[tiab]", false, None);
    assert_invariant_err(validate_reconstruction_scenarios(
        REPORT_ID,
        &[missing_note],
    ))?;

    let blank_note = literal_scenario(
        "scn-literal-blank-note",
        "(asthma[tiab]",
        false,
        Some("   "),
    );
    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &[blank_note]))
}

#[test]
fn rejects_unfrozen_assumption() -> TestResult {
    let published = "asthma[tiab]";
    let scenarios = vec![
        literal_scenario("scn-literal", published, true, None),
        reconstructed_scenario(
            "scn-plausible",
            ReconstructionMode::PlausibleDefensible,
            published,
            "asthma[Title/Abstract]",
            vec![frozen_assumption(
                "asm-post-hoc",
                "field_mapping",
                "Added after inspecting retrieval counts.",
                false,
            )],
        ),
    ];

    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &scenarios))
}

#[test]
fn rejects_diverging_reconstructions_without_assumptions() -> TestResult {
    let published = "asthma[tiab]";
    let baseline = literal_scenario("scn-literal", published, true, None);

    for (scenario_id, mode) in [
        (
            "scn-plausible-no-asm",
            ReconstructionMode::PlausibleDefensible,
        ),
        ("scn-clarified-no-asm", ReconstructionMode::AuthorClarified),
        (
            "scn-corrected-no-asm",
            ReconstructionMode::LabelledCorrected,
        ),
    ] {
        let diverging = reconstructed_scenario(
            scenario_id,
            mode,
            published,
            "asthma[Title/Abstract]",
            Vec::new(),
        );
        assert_invariant_err(validate_reconstruction_scenarios(
            REPORT_ID,
            &[baseline.clone(), diverging],
        ))?;
    }

    // Matching published_native_query verbatim without divergence does not require assumptions.
    let non_diverging = reconstructed_scenario(
        "scn-plausible-verbatim",
        ReconstructionMode::PlausibleDefensible,
        published,
        published,
        Vec::new(),
    );
    let summary = validate_reconstruction_scenarios(REPORT_ID, &[baseline, non_diverging])?;
    assert_eq!(summary.plausible_scenario_count, 1);

    Ok(())
}

#[test]
fn rejects_missing_literal_baseline_duplicate_ids_and_cross_report_mismatch() -> TestResult {
    let published = "asthma[tiab]";

    // Missing LiteralAsPublished baseline
    let no_literal = vec![reconstructed_scenario(
        "scn-plausible",
        ReconstructionMode::PlausibleDefensible,
        published,
        "asthma[Title/Abstract]",
        vec![frozen_assumption(
            "asm-1",
            "field_mapping",
            "Expanded field tag.",
            true,
        )],
    )];
    let err = validate_reconstruction_scenarios(REPORT_ID, &no_literal);
    match err {
        Err(ValidationError::Invariant(message)) => {
            assert!(
                message.contains("scenario set must retain a literal_as_published baseline"),
                "unexpected error message: {message}"
            );
        }
        other => {
            return Err(format!("expected missing-baseline invariant error, got {other:?}").into());
        }
    }

    // Duplicate scenario_id
    let duplicate_scenarios = vec![
        literal_scenario("scn-dup", published, true, None),
        literal_scenario("scn-dup", published, true, None),
    ];
    assert_invariant_err(validate_reconstruction_scenarios(
        REPORT_ID,
        &duplicate_scenarios,
    ))?;

    // Duplicate assumption_id within the same scenario
    let duplicate_assumptions = vec![
        literal_scenario("scn-literal", published, true, None),
        reconstructed_scenario(
            "scn-plausible",
            ReconstructionMode::PlausibleDefensible,
            published,
            "asthma[Title/Abstract]",
            vec![
                frozen_assumption("asm-dup", "field_mapping", "First.", true),
                frozen_assumption("asm-dup", "field_mapping", "Second.", true),
            ],
        ),
    ];
    assert_invariant_err(validate_reconstruction_scenarios(
        REPORT_ID,
        &duplicate_assumptions,
    ))?;

    // Cross-report mismatch
    let mut foreign = literal_scenario("scn-foreign", published, true, None);
    foreign.report_id = "other-report".to_owned();
    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &[foreign]))?;

    Ok(())
}

#[test]
fn rejects_empty_sets_blank_fields_and_disallowed_control_characters() -> TestResult {
    // Empty scenario list
    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &[]))?;

    // Blank report_id argument
    let valid_literal = literal_scenario("scn-literal", "asthma[tiab]", true, None);
    assert_invariant_err(validate_reconstruction_scenarios(
        "   ",
        std::slice::from_ref(&valid_literal),
    ))?;

    // Multiline newline and tab permitted inside query strings
    let multiline_query = "1. exp Asthma/\n\t2. asthma.ti,ab.\n\t3. 1 or 2";
    let multiline_literal = literal_scenario("scn-multiline", multiline_query, true, None);
    let multiline_summary = validate_reconstruction_scenarios(REPORT_ID, &[multiline_literal])?;
    assert_eq!(multiline_summary.scenario_count, 1);

    // Control character (NUL) rejected inside query strings
    let nul_literal = literal_scenario("scn-nul", "asthma[tiab]\0", true, None);
    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &[nul_literal]))?;

    // Newline rejected inside identifier/label fields
    let newline_id = literal_scenario("scn-bad\nid", "asthma[tiab]", true, None);
    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &[newline_id]))?;

    let mut bad_source = valid_literal.clone();
    bad_source.source_label = "source\nlabel".to_owned();
    assert_invariant_err(validate_reconstruction_scenarios(REPORT_ID, &[bad_source]))?;

    // Blank evidence_location_ref rejected
    let mut bad_ref_assumption =
        frozen_assumption("asm-ref", "field_mapping", "Expanded field.", true);
    bad_ref_assumption.evidence_location_ref = Some("  ".to_owned());
    let bad_ref_scenario = reconstructed_scenario(
        "scn-bad-ref",
        ReconstructionMode::PlausibleDefensible,
        "asthma[tiab]",
        "asthma[Title/Abstract]",
        vec![bad_ref_assumption],
    );
    assert_invariant_err(validate_reconstruction_scenarios(
        REPORT_ID,
        &[valid_literal, bad_ref_scenario],
    ))
}

#[test]
fn yaml_roundtrip_preserves_snake_case_modes_and_denies_unknown_fields() -> TestResult {
    let scenarios = vec![
        literal_scenario("scn-a", "asthma[tiab]", true, None),
        reconstructed_scenario(
            "scn-b",
            ReconstructionMode::AuthorClarified,
            "asthma[tiab]",
            "asthma[Title/Abstract]",
            vec![frozen_assumption(
                "asm-1",
                "author_clarification",
                "Confirmed via email.",
                true,
            )],
        ),
    ];

    let report = validate_reconstruction_scenarios(REPORT_ID, &scenarios)?;
    let report_yaml = noyalib::to_string(&report)?;
    let decoded_report: ReconstructionScenarioSetReport = noyalib::from_str(&report_yaml)?;
    assert_eq!(decoded_report, report);

    let scenarios_yaml = noyalib::to_string(&scenarios)?;
    assert!(scenarios_yaml.contains("literal_as_published"));
    assert!(scenarios_yaml.contains("author_clarified"));
    let decoded_scenarios: Vec<ReconstructionScenario> = noyalib::from_str(&scenarios_yaml)?;
    assert_eq!(decoded_scenarios, scenarios);

    let unknown_field_yaml = format!("{report_yaml}\nunexpected_extra: true\n");
    let unknown_res: Result<ReconstructionScenarioSetReport, _> =
        noyalib::from_str(&unknown_field_yaml);
    assert!(unknown_res.is_err());

    Ok(())
}
