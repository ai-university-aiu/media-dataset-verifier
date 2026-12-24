// Import process running - Purpose: Any language can run the same cases
use std::process::Command;

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test every conformance case and the report schema - Purpose: Same answers everywhere
fn every_case_gives_the_expected_findings_and_a_valid_report() {
    // Locate the repository - Purpose: Cases and schemas
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    // Define a closure called load - Purpose: Read one JSON file
    let load = |path: std::path::PathBuf| -> serde_json::Value { serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap() };
    // Build the report validator - Purpose: Published schema
    let report_schema = jsonschema::validator_for(&load(root.join("schemas/report.schema.json"))).unwrap();
    // Build the contract validator - Purpose: Published schema
    let contract_schema = jsonschema::validator_for(&load(root.join("schemas/contract.schema.json"))).unwrap();
    // Count the cases - Purpose: An empty folder must not pass
    let mut cases = 0;
    // Loop block: each case - Purpose: Run and compare
    for case in std::fs::read_dir(root.join("conformance/cases")).unwrap().map(|item| item.unwrap().path()) {
        // Run the program - Purpose: JSON output
        let output = Command::new(env!("CARGO_BIN_EXE_media_dataset_verifier")).args(["check", "--format", "json", "--dataset"]).arg(case.join("dataset")).arg("--contract").arg(case.join("contract.toml")).output().unwrap();
        // Read both documents - Purpose: Actual and expected
        let (report, expected) = (serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap(), load(case.join("expected.json")));
        // Check the schema of the report - Purpose: Open format
        assert!(report_schema.is_valid(&report), "{case:?}");
        // Check the contract against its schema - Purpose: Schema matches the loader
        assert!(contract_schema.is_valid(&serde_json::to_value(toml::from_str::<toml::Table>(&std::fs::read_to_string(case.join("contract.toml")).unwrap()).unwrap()).unwrap()), "{case:?}");
        // Gather violations - Purpose: Path and check pairs
        let violations: Vec<serde_json::Value> = report["files"].as_array().unwrap().iter().flat_map(|file| file["violations"].as_array().unwrap().iter().map(|violation| serde_json::json!([file["path"], violation["check"]]))).collect();
        // Gather unchecked paths - Purpose: Never passed
        let unchecked: Vec<serde_json::Value> = report["files"].as_array().unwrap().iter().filter(|file| file["status"] == "unchecked").map(|file| file["path"].clone()).collect();
        // Compare all three - Purpose: The case verdict
        assert_eq!((serde_json::json!(output.status.code()), serde_json::json!(violations), serde_json::json!(unchecked)), (expected["exit_code"].clone(), expected["violations"].clone(), expected["unchecked"].clone()), "{case:?}");
        // Count it - Purpose: Guard against none
        cases += 1;
    }
    // Require all cases - Purpose: Six are published
    assert_eq!(cases, 6);
}
