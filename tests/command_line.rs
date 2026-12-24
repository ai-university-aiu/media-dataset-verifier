// Share the helpers - Purpose: Tiny datasets
mod common;
// Import the helpers - Purpose: Paths and copies
use common::{common_folder, common_place};
// Import process running - Purpose: Run the program as a user would
use std::process::Command;

// Define a function called run - Purpose: Run the program and give code and output
fn run(arguments: &[&str]) -> (i32, String) {
    // Run it - Purpose: Capture both streams
    let output = Command::new(env!("CARGO_BIN_EXE_media_dataset_verifier")).args(arguments).output().unwrap();
    // Return code and text - Purpose: Assertions
    (output.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test the whole story - Purpose: init, check, report and every exit code
fn story_from_init_to_findings() {
    // Make a dataset - Purpose: Two classes and a note
    let folder = common_folder("story");
    // Place files - Purpose: Healthy ones
    for (media, target) in [("tone.wav", "data/speech/a.wav"), ("tone.flac", "data/speech/b.flac"), ("still.png", "data/pictures/c.png"), ("clip.mp4", "data/videos/d.mp4")] { common_place(&folder, media, target); }
    // Add a note file - Purpose: Not media
    std::fs::write(folder.join("data/labels.csv"), "a,b\n").unwrap();
    // Build paths - Purpose: Arguments
    let (data, contract, summary) = (folder.join("data"), folder.join("contract.toml"), folder.join("summary.json"));
    // Name them as text - Purpose: Command line
    let (data, contract, summary) = (data.to_str().unwrap(), contract.to_str().unwrap(), summary.to_str().unwrap());
    // Propose a contract - Purpose: From observed values
    assert_eq!(run(&["init", "--dataset", data, "--output", contract]).0, 0);
    // Refuse to overwrite - Purpose: Protect user work
    assert_eq!(run(&["init", "--dataset", data, "--output", contract]).0, 2);
    // The clean set conforms - Purpose: Exit zero
    let (code, text) = run(&["check", "--dataset", data, "--contract", contract]);
    // Check success - Purpose: Show text on failure
    assert_eq!(code, 0, "{text}");
    // Report bytes per class - Purpose: Exit zero
    assert_eq!(run(&["report", "--dataset", data, "--output", summary]).0, 0);
    // Read the summary - Purpose: Classes are present
    assert!(std::fs::read_to_string(summary).unwrap().contains("\"speech\""));
    // Add a misnamed file - Purpose: WAV content with a PNG ending
    common_place(&folder, "tone.wav", "data/pictures/e.png");
    // Expect findings - Purpose: Exit one and named check
    let (code, text) = run(&["check", "--dataset", data, "--contract", contract, "--format", "json"]);
    // Check the finding - Purpose: Extension mismatch
    assert!(code == 1 && text.contains("extension_matches_content"), "{text}");
    // Same input gives the same bytes - Purpose: Determinism
    assert_eq!(run(&["check", "--dataset", data, "--contract", contract, "--format", "json"]).1, text);
    // Full decode from the command line - Purpose: Video becomes unchecked
    assert!(run(&["check", "--dataset", data, "--contract", contract, "--full-decode"]).1.contains("unchecked"));
    // Missing dataset - Purpose: Exit three
    assert_eq!(run(&["check", "--dataset", "/no/such/folder", "--contract", contract]).0, 3);
    // Missing contract - Purpose: Exit three
    assert_eq!(run(&["check", "--dataset", data, "--contract", "/no/such.toml"]).0, 3);
    // Bad arguments - Purpose: Exit two
    assert_eq!(run(&["check"]).0, 2);
    // Help - Purpose: Exit zero
    assert_eq!(run(&["--help"]).0, 0);
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(not(feature = "cloud_storage"))]
// Test cloud addresses in a local build - Purpose: Say honestly that the feature is missing
fn cloud_address_without_feature_is_unreadable() { assert_eq!(run(&["report", "--dataset", "s3://bucket/x"]).0, 3); }

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test hostile file names - Purpose: Text output must not carry terminal control codes
fn control_characters_are_escaped_in_text_output() {
    // Make a dataset - Purpose: One file with an escape code in its ending
    let folder = common_folder("escape");
    // Place WAV content - Purpose: Mismatching ending
    common_place(&folder, "tone.wav", "data/a.\u{1b}[31m");
    // Write a contract - Purpose: Any sound
    std::fs::write(folder.join("c.toml"), "schema_version='1'\n[[rules]]\nname='a'\nmodality='audio'\n").unwrap();
    // Run - Purpose: Text form
    let (code, text) = run(&["check", "--dataset", folder.join("data").to_str().unwrap(), "--contract", folder.join("c.toml").to_str().unwrap()]);
    // Check - Purpose: Found but escaped
    assert!(code == 1 && !text.contains('\u{1b}'), "{text:?}");
}
