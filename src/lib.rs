// Declare the error model module - Purpose: Map failures to exit codes
pub mod error_model;
// Declare the types module - Purpose: Hold the records and boundaries that the other modules share
pub mod types;
// Declare the contract module - Purpose: Load and check the declared contract
pub mod contract;
// Declare the content sniffing module - Purpose: Identify content from its first bytes
pub mod content_sniffing;
// Declare the container reading module - Purpose: Read MP4 boxes and Matroska elements within bounds
pub mod container_reading;
// Declare the media reading module - Purpose: Measure pictures, sound and video
pub mod media_reading;
// Declare the verification module - Purpose: Judge files against rules and build the report
pub mod verification;
// Declare the storage module - Purpose: List, read and write files at any location
pub mod storage;
// Apply the attribute below to the next item - Purpose: Build the cloud adapter only when asked
#[cfg(feature = "cloud_storage")]
// Declare the cloud storage module - Purpose: Serve gs, s3 and abfss addresses
pub mod cloud_storage;
// Declare the command line module - Purpose: Arguments, output and exit codes
pub mod command_line;
