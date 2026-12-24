// Import the storage helpers - Purpose: Shared error shape, head reading and limits
use crate::storage::{storage_head, storage_unreadable, FILE_COUNT_LIMIT};
// Import errors and types - Purpose: The source boundary
use crate::{error_model::VerifierError, types::*};
// Import stream handling - Purpose: Listings and downloads arrive in pieces
use futures::StreamExt;
// Import the store types - Purpose: One interface for the three clouds
use object_store::{aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, gcp::{GcpCredential, GoogleCloudStorageBuilder}, path::Path as ObjectPath, ObjectStore, ObjectStoreExt, PutMode, PutOptions, StaticCredentialProvider};
// Import writing and sharing - Purpose: Temporary copies and shared stores
use std::{io::Write, sync::atomic::{AtomicU64, Ordering}, sync::Arc};
// Import the runtime - Purpose: The store library is asynchronous
use tokio::runtime::Runtime;

// Define the constant called OBJECT_LIMIT - Purpose: One object may not fill the disk without bound
const OBJECT_LIMIT: u64 = 8 * 1024 * 1024 * 1024;
// Define the counter called COPY_NUMBER - Purpose: Temporary names never repeat within a run
static COPY_NUMBER: AtomicU64 = AtomicU64::new(0);

// Define a function called cloud_storage_reason with a store error - Purpose: Say what went wrong without copying text that could carry tokens
fn cloud_storage_reason(error: &object_store::Error) -> &'static str {
    // Match on the kind - Purpose: A fixed message for each
    match error { object_store::Error::NotFound { .. } => "the object was not found", object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing", object_store::Error::AlreadyExists { .. } => "it already exists and is not overwritten", _ => "the storage service did not answer as expected" }
}

// Define a function called cloud_storage_parse with a location - Purpose: Split an address into scheme, container, account and path
pub fn cloud_storage_parse(location: &str) -> Result<(&'static str, String, String, String), VerifierError> {
    // Recognise the scheme - Purpose: Three forms
    let (scheme, rest) = ["gs", "s3", "abfss"].iter().find_map(|scheme| location.strip_prefix(&format!("{scheme}://")).map(|rest| (*scheme, rest))).ok_or_else(|| storage_unreadable(location, "it is not a cloud address"))?;
    // Split the first part from the path - Purpose: Container then path
    let (first, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Split the Azure account from the container - Purpose: container@account.host
    let (container, account) = if scheme == "abfss" { first.split_once('@').map_or((first, ""), |(container, host)| (container, host.split('.').next().unwrap_or(""))) } else { (first, "") };
    // Require a container - Purpose: Nothing to open otherwise
    if container.is_empty() { return Err(storage_unreadable(location, "no bucket or container is named")); }
    // Return the parts - Purpose: Used to open the store
    Ok((scheme, container.into(), account.into(), path.trim_matches('/').into()))
}

// Define a function called cloud_storage_store with a location - Purpose: Open the store with the platform's standard credential search
fn cloud_storage_store(location: &str) -> Result<(Arc<dyn ObjectStore>, String), VerifierError> {
    // Split the address - Purpose: Choose the platform
    let (scheme, container, account, path) = cloud_storage_parse(location)?;
    // Define a closure called refuse - Purpose: The builder's text is not copied because it could name a credential file
    let refuse = |_: object_store::Error| storage_unreadable(location, "the store could not be set up; check the platform's standard credentials and settings");
    // Match on the scheme - Purpose: One builder for each platform
    let store: Arc<dyn ObjectStore> = match scheme {
        // Amazon - Purpose: Standard environment variables, including the endpoint for look-alikes
        "s3" => Arc::new(AmazonS3Builder::from_env().with_bucket_name(container).build().map_err(refuse)?),
        // Google - Purpose: Standard variables and the emulator host convention
        "gs" => {
            // Start from the environment - Purpose: Standard credential search
            let mut builder = GoogleCloudStorageBuilder::from_env().with_bucket_name(container);
            // Conditional block: a local look-alike is named - Purpose: Send no real credential and search for none
            if let Some(host) = std::env::var("STORAGE_EMULATOR_HOST").ok().filter(|host| !host.trim().is_empty()) {
                // Add a web scheme when missing - Purpose: The convention allows host and port alone
                let base = if host.contains("://") { host } else { format!("http://{host}") };
                // Use a placeholder that is not a secret - Purpose: The write path always asks for a credential
                builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(Arc::new(StaticCredentialProvider::new(GcpCredential { bearer: "local-emulator-placeholder".into() })));
            }
            // Finish the store - Purpose: Same error shape
            Arc::new(builder.build().map_err(refuse)?)
        }
        // Azure - Purpose: The account in the address wins over the environment
        _ => { let builder = MicrosoftAzureBuilder::from_env().with_container_name(container); Arc::new(if account.is_empty() { builder } else { builder.with_account(account) }.build().map_err(refuse)?) }
    };
    // Return store and path - Purpose: Ready
    Ok((store, path))
}

// Define a function called cloud_storage_runtime - Purpose: A small runtime to wait on the store
fn cloud_storage_runtime() -> Result<Runtime, VerifierError> {
    // Build it - Purpose: One worker is enough
    tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().map_err(|_| VerifierError::Internal("the storage runtime could not be started".into()))
}

// Define the structure called CloudSource - Purpose: A dataset under a prefix in object storage
pub struct CloudSource { store: Arc<dyn ObjectStore>, prefix: ObjectPath, runtime: Runtime }

// Implement the constructors - Purpose: From an address or from any store
impl CloudSource {
    // Define a function called cloud_storage_new with a store and a prefix - Purpose: Tests pass an in-memory store
    pub fn cloud_storage_new(store: Arc<dyn ObjectStore>, prefix: &str) -> Result<Self, VerifierError> {
        // Parse the prefix - Purpose: Refuse odd path parts
        let prefix = ObjectPath::parse(prefix).map_err(|_| storage_unreadable(prefix, "the path inside the store is not usable"))?;
        // Build the source - Purpose: Ready
        Ok(CloudSource { store, prefix, runtime: cloud_storage_runtime()? })
    }
    // Define a function called cloud_storage_open with an address - Purpose: Used by the command line
    pub fn cloud_storage_open(location: &str) -> Result<Self, VerifierError> {
        // Open the store - Purpose: Platform choice
        let (store, prefix) = cloud_storage_store(location)?;
        // Build the source - Purpose: Same path as tests
        Self::cloud_storage_new(store, &prefix)
    }
}

// Implement the source boundary - Purpose: List and download objects
impl DatasetSource for CloudSource {
    // Define a function called types_entries - Purpose: Every object under the prefix, sorted
    fn types_entries(&self) -> Result<Vec<SourceEntry>, VerifierError> {
        // Wait on the listing - Purpose: It arrives in pages
        let mut entries = self.runtime.block_on(async {
            // Start listing - Purpose: The store matches whole path parts
            let mut listing = self.store.list(Some(&self.prefix).filter(|prefix| !prefix.as_ref().is_empty()));
            // Prepare the list - Purpose: Filled below
            let mut entries = Vec::new();
            // Loop block: each object - Purpose: Any failure is exit three
            while let Some(item) = listing.next().await {
                // Read the item - Purpose: Name and size
                let item = item.map_err(|error| storage_unreadable("the dataset", cloud_storage_reason(&error)))?;
                // Make the name relative - Purpose: Same report shape as local folders
                let full = item.location.as_ref();
                // Strip the prefix and its slash - Purpose: Relative path
                let relative = full.strip_prefix(self.prefix.as_ref()).unwrap_or(full).trim_start_matches('/');
                // Keep it - Purpose: Objects are never pointers
                entries.push(SourceEntry { path: relative.to_string(), bytes: item.size, symbolic_link: false });
                // Bound the count - Purpose: Refuse runaway prefixes
                if entries.len() > FILE_COUNT_LIMIT { return Err(storage_unreadable("the dataset", "more than one million objects")); }
            }
            // Return the list - Purpose: Sorted below
            Ok(entries)
        })?;
        // Sort by path - Purpose: Repeatable output
        entries.sort_by(|left, right| left.path.cmp(&right.path));
        // Return them - Purpose: Done
        Ok(entries)
    }

    // Define a function called types_materialize - Purpose: Download one object to a private temporary file
    fn types_materialize(&self, entry: &SourceEntry) -> Result<Materialized, VerifierError> {
        // Define a closure called fail - Purpose: One error shape
        let fail = |reason: &str| storage_unreadable(&entry.path, reason);
        // Refuse huge objects - Purpose: Bound disk use
        if entry.bytes > OBJECT_LIMIT { return Err(fail("the object is larger than eight gibibytes")); }
        // Build the object name - Purpose: Prefix then relative path
        let key = if self.prefix.as_ref().is_empty() { entry.path.clone() } else { format!("{}/{}", self.prefix.as_ref(), entry.path) };
        // Parse it without changing it - Purpose: The listed name is used as is
        let key = ObjectPath::parse(key).map_err(|_| fail("the object name is not usable"))?;
        // Choose a temporary name - Purpose: Unique to this run
        let path = std::env::temp_dir().join(format!("media_dataset_verifier_{}_{}.part", std::process::id(), COPY_NUMBER.fetch_add(1, Ordering::Relaxed)));
        // Set creation rules - Purpose: Never reuse an existing file
        let mut options = std::fs::OpenOptions::new();
        // Require a new file - Purpose: No planted file is followed
        options.write(true).create_new(true);
        // Apply the attribute below to the next item - Purpose: Unix only
        #[cfg(unix)]
        // Keep the copy private - Purpose: Only this user can read it
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        // Create it - Purpose: Ready to fill
        let mut file = options.open(&path).map_err(|_| fail("a temporary file could not be created"))?;
        // Own the copy now - Purpose: It is deleted on any later failure
        let mut copy = Materialized { path, head: vec![], temporary: true };
        // Stream the object into the file - Purpose: Memory use stays small
        self.runtime.block_on(async {
            // Ask for the object - Purpose: A stream of pieces
            let mut pieces = self.store.get(&key).await.map_err(|error| fail(cloud_storage_reason(&error)))?.into_stream();
            // Loop block: each piece - Purpose: Write as it arrives
            while let Some(piece) = pieces.next().await { file.write_all(&piece.map_err(|error| fail(cloud_storage_reason(&error)))?).map_err(|_| fail("the temporary file could not be written"))?; }
            // Finished - Purpose: All pieces written
            Ok::<(), VerifierError>(())
        })?;
        // Read the first bytes - Purpose: Content identification
        copy.head = storage_head(&copy.path).map_err(|_| fail("the temporary file could not be read"))?;
        // Return the copy - Purpose: Deleted when dropped
        Ok(copy)
    }
}

// Define a function called cloud_storage_read with an address and a limit - Purpose: Read a small object such as the contract
pub fn cloud_storage_read(location: &str, limit: u64) -> Result<Vec<u8>, VerifierError> {
    // Open the store - Purpose: Platform choice
    let (store, path) = cloud_storage_store(location)?;
    // Parse the path - Purpose: Object name
    let path = ObjectPath::parse(path).map_err(|_| storage_unreadable(location, "the path is not usable"))?;
    // Wait on the download - Purpose: Size is checked before the content is taken
    cloud_storage_runtime()?.block_on(async {
        // Ask for the object - Purpose: Size arrives first
        let result = store.get(&path).await.map_err(|error| storage_unreadable(location, cloud_storage_reason(&error)))?;
        // Refuse a large object - Purpose: The caller reports the schema error for one byte over
        if result.meta.size > limit { return Err(VerifierError::Configuration(format!("{location}: the file is larger than the limit"))); }
        // Take the bytes - Purpose: Small by now
        result.bytes().await.map(|bytes| bytes.to_vec()).map_err(|error| storage_unreadable(location, cloud_storage_reason(&error)))
    })
}

// Define a function called cloud_storage_write with an address, bytes and a rule - Purpose: Write a result object
pub fn cloud_storage_write(location: &str, bytes: &[u8], only_new: bool) -> Result<(), VerifierError> {
    // Open the store - Purpose: Platform choice
    let (store, path) = cloud_storage_store(location)?;
    // Parse the path - Purpose: Object name
    let path = ObjectPath::parse(path).map_err(|_| storage_unreadable(location, "the path is not usable"))?;
    // Choose the write rule - Purpose: Creation only protects an existing contract
    let options = PutOptions::from(if only_new { PutMode::Create } else { PutMode::Overwrite });
    // Wait on the upload - Purpose: A failure is exit three
    cloud_storage_runtime()?.block_on(store.put_opts(&path, bytes.to_vec().into(), options)).map(|_| ()).map_err(|error| if matches!(error, object_store::Error::AlreadyExists { .. }) { VerifierError::Configuration(format!("{location} already exists and is not overwritten")) } else { storage_unreadable(location, cloud_storage_reason(&error)) })
}
