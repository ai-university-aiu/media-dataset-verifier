// Allow helpers that only some test files use - Purpose: Each test file compiles this module on its own
#![allow(dead_code)]
// Import path types - Purpose: Build temporary datasets
use std::path::{Path, PathBuf};

// Define a function called common_media with a name - Purpose: Locate a tiny generated media file
pub fn common_media(name: &str) -> PathBuf {
    // Join the folder - Purpose: The files live beside the tests
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media").join(name)
}

// Define a function called common_folder with a label - Purpose: Make an empty temporary folder unique to the test
pub fn common_folder(label: &str) -> PathBuf {
    // Build the name - Purpose: Process number and label keep tests apart
    let folder = std::env::temp_dir().join(format!("media_dataset_verifier_test_{}_{label}", std::process::id()));
    // Remove leftovers - Purpose: Start empty
    let _ = std::fs::remove_dir_all(&folder);
    // Create it - Purpose: Ready for files
    std::fs::create_dir_all(&folder).unwrap();
    // Return it - Purpose: The test fills it
    folder
}

// Define a function called common_place with a folder, a media name and a target - Purpose: Copy a tiny file into a dataset
pub fn common_place(folder: &Path, media: &str, target: &str) {
    // Compute the destination - Purpose: Targets may be nested
    let destination = folder.join(target);
    // Make the parent - Purpose: Class folders
    std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
    // Copy the file - Purpose: Real bytes
    std::fs::copy(common_media(media), destination).unwrap();
}
