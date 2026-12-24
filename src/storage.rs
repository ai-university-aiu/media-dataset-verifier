// Import errors and types - Purpose: The source boundary
use crate::{error_model::VerifierError, types::*};
// Import file handling - Purpose: Local folders and files
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}};

// Define the constant called FILE_COUNT_LIMIT - Purpose: A dataset is bounded
pub const FILE_COUNT_LIMIT: usize = 1_000_000;
// Define the constant called HEAD_LENGTH - Purpose: Enough bytes to identify any supported content
pub const HEAD_LENGTH: u64 = 64;

// Define a function called storage_is_cloud with a location - Purpose: Tell cloud addresses from local paths
pub fn storage_is_cloud(location: &str) -> bool {
    // Check the three forms - Purpose: Google, Amazon and Azure
    ["gs://", "s3://", "abfss://"].iter().any(|prefix| location.starts_with(prefix))
}

// Define a function called storage_unreadable with a location and a reason - Purpose: One shape for location errors
pub fn storage_unreadable(location: &str, reason: impl std::fmt::Display) -> VerifierError { VerifierError::Unreadable(format!("cannot use {location}: {reason}")) }

// Define a function called storage_head with a path - Purpose: Read the first bytes
pub fn storage_head(path: &Path) -> std::io::Result<Vec<u8>> {
    // Prepare the buffer - Purpose: Holds the head
    let mut head = Vec::new();
    // Read at most the head length - Purpose: Small files give fewer
    fs::File::open(path)?.take(HEAD_LENGTH).read_to_end(&mut head)?;
    // Return it - Purpose: Sniffed by the core
    Ok(head)
}

// Define the structure called LocalSource - Purpose: A dataset folder on this machine
pub struct LocalSource(pub PathBuf);

// Implement the source boundary - Purpose: Walk and open local files
impl DatasetSource for LocalSource {
    // Define a function called types_entries - Purpose: List every file in sorted order without following pointers
    fn types_entries(&self) -> Result<Vec<SourceEntry>, VerifierError> {
        // Name the root for messages - Purpose: Errors say where
        let root = self.0.display().to_string();
        // Prepare the lists - Purpose: Folders still to visit and files found
        let (mut folders, mut entries) = (vec![self.0.clone()], Vec::new());
        // Loop block: visit folders - Purpose: No recursion, so deep trees are safe
        while let Some(folder) = folders.pop() {
            // Loop block: folder items - Purpose: Any read failure is exit three
            for item in fs::read_dir(&folder).map_err(|error| storage_unreadable(&root, error))? {
                // Read the item - Purpose: Name and kind
                let item = item.map_err(|error| storage_unreadable(&root, error))?;
                // Read the kind without following - Purpose: Pointers stay pointers
                let metadata = item.path().symlink_metadata().map_err(|error| storage_unreadable(&root, error))?;
                // Queue folders - Purpose: Visit later
                if metadata.is_dir() { folders.push(item.path()); continue; }
                // Make the relative name - Purpose: Forward slashes everywhere
                let relative = item.path().strip_prefix(&self.0).ok().and_then(|path| path.to_str().map(|text| text.replace(std::path::MAIN_SEPARATOR, "/"))).ok_or_else(|| storage_unreadable(&root, "a file name is not valid UTF-8 text"))?;
                // Skip nothing else - Purpose: Devices and pipes are treated like pointers and never opened
                entries.push(SourceEntry { path: relative, bytes: metadata.len(), symbolic_link: !metadata.is_file() });
                // Bound the count - Purpose: Refuse runaway folders
                if entries.len() > FILE_COUNT_LIMIT { return Err(storage_unreadable(&root, "more than one million files")); }
            }
        }
        // Sort by path - Purpose: Repeatable output
        entries.sort_by(|left, right| left.path.cmp(&right.path));
        // Return them - Purpose: Done
        Ok(entries)
    }

    // Define a function called types_materialize - Purpose: A local file is already available
    fn types_materialize(&self, entry: &SourceEntry) -> Result<Materialized, VerifierError> {
        // Build the path - Purpose: Under the root
        let path = self.0.join(&entry.path);
        // Read the head - Purpose: An unreadable file stops the run with exit three
        let head = storage_head(&path).map_err(|error| storage_unreadable(&entry.path, error))?;
        // Return it - Purpose: Never deleted
        Ok(Materialized { path, head, temporary: false })
    }
}

// Define a function called storage_open_source with a location - Purpose: Choose the local or cloud source
pub fn storage_open_source(location: &str) -> Result<Box<dyn DatasetSource>, VerifierError> {
    // Conditional block: cloud address - Purpose: Needs the cloud feature
    if storage_is_cloud(location) {
        // Apply the attribute below to the next item - Purpose: Cloud build
        #[cfg(feature = "cloud_storage")]
        // Open the cloud dataset - Purpose: Same boundary
        return Ok(Box::new(crate::cloud_storage::CloudSource::cloud_storage_open(location)?));
        // Apply the attribute below to the next item - Purpose: Local build
        #[cfg(not(feature = "cloud_storage"))]
        // Say honestly it is missing - Purpose: Exit three
        return Err(storage_unreadable(location, "this program was built without the feature cloud_storage"));
    }
    // Require a folder - Purpose: A file or a missing path is unreadable
    if !Path::new(location).is_dir() { return Err(storage_unreadable(location, "it is not a folder")); }
    // Return the local source - Purpose: Done
    Ok(Box::new(LocalSource(PathBuf::from(location))))
}

// Define a function called storage_read_bytes with a location and a limit - Purpose: Read a small file such as the contract
pub fn storage_read_bytes(location: &str, limit: u64) -> Result<Vec<u8>, VerifierError> {
    // Conditional block: cloud address - Purpose: Needs the cloud feature
    if storage_is_cloud(location) {
        // Apply the attribute below to the next item - Purpose: Cloud build
        #[cfg(feature = "cloud_storage")]
        // Read the object - Purpose: Bounded
        return crate::cloud_storage::cloud_storage_read(location, limit);
        // Apply the attribute below to the next item - Purpose: Local build
        #[cfg(not(feature = "cloud_storage"))]
        // Say honestly it is missing - Purpose: Exit three
        return Err(storage_unreadable(location, "this program was built without the feature cloud_storage"));
    }
    // Refuse things that are not plain files - Purpose: A pipe or device could never end
    if !fs::metadata(location).map_err(|error| storage_unreadable(location, error))?.is_file() { return Err(storage_unreadable(location, "it is not a file")); }
    // Prepare the buffer - Purpose: Holds the content
    let mut bytes = Vec::new();
    // Read one byte past the limit - Purpose: The caller can tell that it is too large
    fs::File::open(location).and_then(|file| file.take(limit + 1).read_to_end(&mut bytes)).map_err(|error| storage_unreadable(location, error))?;
    // Return the bytes - Purpose: Done
    Ok(bytes)
}

// Define a function called storage_write_bytes - Purpose: Write a result, optionally refusing to replace a file
pub fn storage_write_bytes(location: &str, bytes: &[u8], only_new: bool) -> Result<(), VerifierError> {
    // Conditional block: cloud address - Purpose: Needs the cloud feature
    if storage_is_cloud(location) {
        // Apply the attribute below to the next item - Purpose: Cloud build
        #[cfg(feature = "cloud_storage")]
        // Write the object - Purpose: Same overwrite rule
        return crate::cloud_storage::cloud_storage_write(location, bytes, only_new);
        // Apply the attribute below to the next item - Purpose: Local build
        #[cfg(not(feature = "cloud_storage"))]
        // Say honestly it is missing - Purpose: Exit three
        return Err(storage_unreadable(location, "this program was built without the feature cloud_storage"));
    }
    // Refuse to replace when asked - Purpose: Protect the user's contract
    if only_new && Path::new(location).exists() { return Err(VerifierError::Configuration(format!("{location} already exists and is not overwritten"))); }
    // Write the file - Purpose: A failure is exit three
    fs::File::create(location).and_then(|mut file| file.write_all(bytes)).map_err(|error| storage_unreadable(location, error))
}
