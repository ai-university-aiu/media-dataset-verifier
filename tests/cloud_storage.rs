// Apply the attribute below to the whole file - Purpose: These tests need the cloud build
#![cfg(feature = "cloud_storage")]
// Share the helpers - Purpose: Tiny media files
mod common;
// Import the adapter - Purpose: Tested against an in-memory store
use media_dataset_verifier::{cloud_storage::*, media_reading::RealProber, verification::verification_verify_dataset};
// Import the store types - Purpose: A stand-in that lives in memory
use object_store::{memory::InMemory, path::Path, ObjectStore, ObjectStoreExt};
// Import Arc - Purpose: Share the store
use std::sync::Arc;

// Define a function called filled - Purpose: A store holding two media objects under a prefix and one outside it
fn filled() -> Arc<dyn ObjectStore> {
    // Make the store - Purpose: Empty
    let store: Arc<dyn ObjectStore> = Arc::new(InMemory::new());
    // Start a runtime - Purpose: The store is asynchronous
    let runtime = tokio::runtime::Builder::new_multi_thread().build().unwrap();
    // Loop block: upload objects - Purpose: Two inside and one outside the prefix
    for (name, key) in [("tone.wav", "set/speech/a.wav"), ("still.png", "set/pictures/b.png"), ("tone.wav", "setting/c.wav")] {
        // Upload the bytes - Purpose: Real media
        runtime.block_on(store.put(&Path::from(key), std::fs::read(common::common_media(name)).unwrap().into())).unwrap();
    }
    // Return the store - Purpose: Ready
    store
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test listing and reading - Purpose: Only the prefix is judged and copies are removed
fn prefix_is_listed_checked_and_cleaned_up() {
    // Open the source - Purpose: Prefix set
    let source = CloudSource::cloud_storage_new(filled(), "set").unwrap();
    // Verify without a contract - Purpose: Real prober
    let report = verification_verify_dataset(&source, &RealProber, None).unwrap();
    // Two files in two classes - Purpose: The neighbor prefix is excluded
    assert_eq!((report.counts.conforms, report.classes.len()), (2, 2));
    // Fetch one and drop it - Purpose: The temporary copy disappears
    let entry = media_dataset_verifier::types::DatasetSource::types_entries(&source).unwrap()[0].clone();
    // Materialize - Purpose: Download
    let file = media_dataset_verifier::types::DatasetSource::types_materialize(&source, &entry).unwrap();
    // Remember the path - Purpose: Check removal
    let path = file.path.clone();
    // Drop the copy - Purpose: Cleanup
    drop(file);
    // Check it is gone - Purpose: No leftovers
    assert!(!path.exists());
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test address parsing - Purpose: All three forms and mistakes
fn addresses_are_parsed() {
    // Google and Amazon - Purpose: Bucket then prefix
    assert_eq!(cloud_storage_parse("gs://b/x/y/").unwrap(), ("gs", "b".into(), String::new(), "x/y".into()));
    // Azure - Purpose: Container, account and prefix
    assert_eq!(cloud_storage_parse("abfss://box@acct.dfs.core.windows.net/x").unwrap(), ("abfss", "box".into(), "acct".into(), "x".into()));
    // A missing bucket - Purpose: Refused
    assert!(cloud_storage_parse("s3:///x").is_err() && cloud_storage_parse("ftp://b").is_err());
}
