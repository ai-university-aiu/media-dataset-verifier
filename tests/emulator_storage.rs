// Apply the attribute below to the whole file - Purpose: These tests need the cloud build
#![cfg(feature = "cloud_storage")]
// Import process running - Purpose: Run the program against local look-alikes
use std::process::Command;

// Define the constant called BUCKET - Purpose: Unique to this tool
const BUCKET: &str = "media-dataset-verifier-test";

// Define a function called run with variables and arguments - Purpose: Run with only dummy settings
fn run(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String) {
    // Run it with a cleared environment - Purpose: No real credential can be picked up
    let output = Command::new(env!("CARGO_BIN_EXE_media_dataset_verifier")).env_clear().envs(environment.iter().copied()).args(arguments).output().unwrap();
    // Return code and text - Purpose: Assertions
    (output.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test reading and writing on each look-alike - Purpose: Only run when asked
fn check_report_and_init_on_each_emulator() {
    // Skip unless asked - Purpose: The look-alikes may not be running
    if std::env::var("EMULATOR_TESTS").as_deref() != Ok("1") { eprintln!("skipped: set EMULATOR_TESTS=1"); return; }
    // Store the objects - Purpose: Seeding does not use the adapter under test
    assert!(Command::new("python3").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/emulators/seed.py")).status().unwrap().success());
    // List the Amazon settings - Purpose: Dummy values only
    let amazon: &[(&str, &str)] = &[("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")];
    // Loop block: each platform - Purpose: Same checks
    for (root, environment, can_write) in [(format!("s3://{BUCKET}"), amazon, true), (format!("abfss://{BUCKET}@devstoreaccount1.dfs.core.windows.net"), &[("AZURE_STORAGE_USE_EMULATOR", "true")][..], true), (format!("gs://{BUCKET}"), &[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")][..], false)] {
        // Check the dataset with a cloud contract - Purpose: One misnamed file
        let (code, text) = run(environment, &["check", "--dataset", &format!("{root}/set"), "--contract", &format!("{root}/contract.toml")]);
        // Expect the one finding - Purpose: The healthy files conform
        assert!(code == 1 && text.contains("2 conform, 1 violate") && text.contains("pictures/c.jpg"), "{root}: {code} {text}");
        // A missing prefix - Purpose: Exit three, never a pass
        assert_eq!(run(environment, &["report", "--dataset", &format!("{root}/absent")]).0, 3, "{root}");
        // Writing is skipped for Google - Purpose: The look-alike refuses the upload of the store library
        if !can_write { continue; }
        // Write a report object - Purpose: Output to the cloud
        let (code, text) = run(environment, &["report", "--dataset", &format!("{root}/set"), "--output", &format!("{root}/out/summary.json")]);
        // Expect success - Purpose: Written
        assert_eq!(code, 0, "{root}: {text}");
        // Refuse to replace an object - Purpose: Init never overwrites
        let (code, text) = run(environment, &["init", "--dataset", &format!("{root}/set"), "--output", &format!("{root}/contract.toml")]);
        // Expect the schema exit - Purpose: Protected
        assert_eq!(code, 2, "{root}: {text}");
    }
}
