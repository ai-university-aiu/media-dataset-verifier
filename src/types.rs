// Import the error type - Purpose: Boundaries report failures with it
use crate::error_model::VerifierError;
// Import the serialization traits - Purpose: Contracts are read and written and reports are written
use serde::{Deserialize, Serialize};
// Import the path types - Purpose: A file made available for reading has a local path
use std::path::{Path, PathBuf};

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[serde(rename_all = "lowercase")]
// Define the enumeration called Modality - Purpose: The three kinds of media
pub enum Modality {
    // Pictures - Purpose: Still image files
    Image,
    // Sound - Purpose: Audio files
    Audio,
    // Moving pictures - Purpose: Video files
    Video,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, Serialize, Deserialize)]
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[serde(deny_unknown_fields)]
// Define the structure called Rule - Purpose: The declared properties for one kind of media in one folder
pub struct Rule {
    // The rule name - Purpose: Findings say which rule was broken
    pub name: String,
    // The kind of media - Purpose: A rule covers one kind
    pub modality: Modality,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(default)]
    // The folder covered - Purpose: Empty means the whole dataset
    pub folder: String,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    // Allowed content types - Purpose: Empty means any
    pub content_types: Vec<String>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    // Allowed sample rates - Purpose: Empty means any
    pub sample_rates_hertz: Vec<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    // Allowed channel counts - Purpose: Empty means any
    pub channel_counts: Vec<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    // Allowed width by height texts - Purpose: Empty means any
    pub resolutions: Vec<String>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Smallest width - Purpose: Optional lower bound
    pub minimum_width_pixels: Option<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Largest width - Purpose: Optional upper bound
    pub maximum_width_pixels: Option<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Smallest height - Purpose: Optional lower bound
    pub minimum_height_pixels: Option<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Largest height - Purpose: Optional upper bound
    pub maximum_height_pixels: Option<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Shortest duration - Purpose: Optional lower bound
    pub minimum_duration_seconds: Option<f64>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Longest duration - Purpose: Optional upper bound
    pub maximum_duration_seconds: Option<f64>,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[serde(rename_all = "lowercase")]
// Define the enumeration called UncheckedPolicy - Purpose: Say whether unchecked files fail the run
pub enum UncheckedPolicy {
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[default]
    // Unchecked files are findings - Purpose: The safe default, so nothing unjudged passes
    Fail,
    // Unchecked files are only listed - Purpose: The user may choose this
    Report,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, Serialize, Deserialize)]
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[serde(deny_unknown_fields)]
// Define the structure called Contract - Purpose: Everything the user declares
pub struct Contract {
    // The contract format version - Purpose: Must be the text 1
    pub schema_version: String,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(default)]
    // What unchecked files mean - Purpose: Fail by default
    pub unchecked_files: UncheckedPolicy,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(default)]
    // Whether to decode all data - Purpose: Off by default because it is slower
    pub full_decode: bool,
    // The rules - Purpose: At least one
    pub rules: Vec<Rule>,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
// Define the structure called Measured - Purpose: The values read from one file
pub struct Measured {
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Width - Purpose: Pictures and video
    pub width_pixels: Option<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Height - Purpose: Pictures and video
    pub height_pixels: Option<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Channels - Purpose: Sound channels or picture color channels
    pub channel_count: Option<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Sample rate - Purpose: Sound
    pub sample_rate_hertz: Option<u32>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Duration - Purpose: Sound and video
    pub duration_seconds: Option<f64>,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, PartialEq)]
// Define the enumeration called ProbeOutcome - Purpose: How reading a file went
pub enum ProbeOutcome {
    // Read as asked - Purpose: The measured values can be judged
    Read,
    // The data is damaged - Purpose: A decodable violation with the reason
    Damaged(String),
    // The tool cannot judge it - Purpose: Unchecked with the reason
    Unsupported(String),
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, PartialEq)]
// Define the structure called Probe - Purpose: The answer of a media prober
pub struct Probe {
    // The kind of media - Purpose: Chooses the rule
    pub modality: Modality,
    // The values - Purpose: Compared with the rule
    pub measured: Measured,
    // The outcome - Purpose: Read, damaged or unsupported
    pub outcome: ProbeOutcome,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, PartialEq)]
// Define the structure called SourceEntry - Purpose: One file of the dataset
pub struct SourceEntry {
    // Relative path with forward slashes - Purpose: Names the file in the report
    pub path: String,
    // Size - Purpose: Class totals
    pub bytes: u64,
    // Whether it is a pointer to another file - Purpose: Pointers are not followed
    pub symbolic_link: bool,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug)]
// Define the structure called Materialized - Purpose: A dataset file made available on this machine
pub struct Materialized {
    // Local path - Purpose: The readers open it
    pub path: PathBuf,
    // First bytes - Purpose: Content identification
    pub head: Vec<u8>,
    // Whether the file is a temporary copy - Purpose: Delete copies after use
    pub temporary: bool,
}

// Delete temporary copies when done - Purpose: Never leave downloaded data behind
impl Drop for Materialized {
    // Define a function called drop - Purpose: Remove the copy
    fn drop(&mut self) {
        // Conditional block: only copies are removed - Purpose: The user's own files are never touched
        if self.temporary { let _ = std::fs::remove_file(&self.path); }
    }
}

// Define the trait called DatasetSource - Purpose: The boundary for listing and fetching dataset files
pub trait DatasetSource {
    // List all files - Purpose: Sorted by path
    fn types_entries(&self) -> Result<Vec<SourceEntry>, VerifierError>;
    // Make one file available - Purpose: Local path and first bytes
    fn types_materialize(&self, entry: &SourceEntry) -> Result<Materialized, VerifierError>;
}

// Define the trait called MediaProber - Purpose: The boundary for measuring a file
pub trait MediaProber {
    // Measure one file - Purpose: The core does not know which decoder answered
    fn types_probe(&self, path: &Path, content_type: &str, full_decode: bool) -> Probe;
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, PartialEq, Serialize)]
// Define the structure called Violation - Purpose: One failed check
pub struct Violation {
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "String::is_empty")]
    // The rule name - Purpose: Empty for checks that need no rule
    pub rule: String,
    // The check name - Purpose: Which property failed
    pub check: String,
    // What was declared - Purpose: Tell the user what to aim for
    pub expected: String,
    // What was found - Purpose: Tell the user what is there
    pub found: String,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, PartialEq, Serialize)]
// Define the structure called FileRecord - Purpose: The judgement of one file
pub struct FileRecord {
    // Relative path - Purpose: Which file
    pub path: String,
    // Class folder - Purpose: Grouping
    pub class_folder: String,
    // Size - Purpose: Totals
    pub bytes: u64,
    // Status - Purpose: conforms, violates, unchecked or other
    pub status: String,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Content type - Purpose: As identified from the first bytes
    pub content_type: Option<String>,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Kind of media - Purpose: Absent for other files
    pub modality: Option<Modality>,
    // Values read - Purpose: Evidence
    pub measured: Measured,
    // Failed checks - Purpose: Findings
    pub violations: Vec<Violation>,
    // Why unchecked or other - Purpose: Never leave a doubt unexplained
    pub notes: Vec<String>,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
// Define the structure called ClassSummary - Purpose: Totals for one class folder
pub struct ClassSummary {
    // Class folder name - Purpose: Which class
    pub class_folder: String,
    // Number of files - Purpose: Total
    pub file_count: u64,
    // All bytes - Purpose: Storage volume
    pub bytes: u64,
    // Picture bytes - Purpose: By modality
    pub image_bytes: u64,
    // Sound bytes - Purpose: By modality
    pub audio_bytes: u64,
    // Video bytes - Purpose: By modality
    pub video_bytes: u64,
    // Remaining bytes - Purpose: Other and unidentified files
    pub other_bytes: u64,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
// Define the structure called Counts - Purpose: Number of files per status
pub struct Counts {
    // Conforming - Purpose: Passed every check
    pub conforms: u64,
    // Violating - Purpose: Failed a check
    pub violates: u64,
    // Unchecked - Purpose: Could not be judged
    pub unchecked: u64,
    // Other - Purpose: Not media
    pub other: u64,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, PartialEq, Serialize)]
// Define the structure called Report - Purpose: The result of one run
pub struct Report {
    // Report format version - Purpose: Readers can check it
    pub schema_version: String,
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Overall verdict - Purpose: Absent when no contract was applied
    pub passed: Option<bool>,
    // Counts per status - Purpose: Summary
    pub counts: Counts,
    // Totals per class - Purpose: Bytes per class
    pub classes: Vec<ClassSummary>,
    // Files that do not conform - Purpose: Findings and doubts
    pub files: Vec<FileRecord>,
}
