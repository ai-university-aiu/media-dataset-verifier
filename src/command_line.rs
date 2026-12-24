// Import the parts the commands use - Purpose: Load, verify and write
use crate::{contract::{contract_load, CONTRACT_LIMIT}, error_model::VerifierError, media_reading::RealProber, storage::*, types::Report, verification::*};
// Import the argument parser - Purpose: Commands and options
use clap::{Parser, Subcommand, ValueEnum};
// Import writing - Purpose: Output goes to a given writer so tests can capture it
use std::io::Write;

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Parser)]
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[command(name = "media_dataset_verifier", version, about = "Check a media dataset against a declared contract")]
// Define the structure called Arguments - Purpose: The whole command line
struct Arguments {
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[command(subcommand)]
    // The command - Purpose: One of three
    command: Command,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Subcommand)]
// Define the enumeration called Command - Purpose: The three commands
enum Command {
    // Describe the command for the help text - Purpose: Shown to users
    #[command(about = "Check every file against the contract")]
    // Declare the command - Purpose: Check every file against the contract
    Check {
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Dataset location - Purpose: Folder or cloud address
        dataset: String,
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Contract location - Purpose: TOML or JSON
        contract: String,
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long, value_enum, default_value_t = Format::Text)]
        // Output form - Purpose: People or programs
        format: Format,
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Output location - Purpose: Otherwise standard output
        output: Option<String>,
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Decode all data - Purpose: Overrides the contract to on
        full_decode: bool,
    },
    // Describe the command for the help text - Purpose: Shown to users
    #[command(about = "Report bytes per class")]
    // Declare the command - Purpose: Report bytes per class
    Report {
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Dataset location - Purpose: Folder or cloud address
        dataset: String,
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Output location - Purpose: Otherwise standard output
        output: Option<String>,
    },
    // Describe the command for the help text - Purpose: Shown to users
    #[command(about = "Write a starting contract from the dataset")]
    // Declare the command - Purpose: Write a starting contract from the dataset
    Init {
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Dataset location - Purpose: Folder or cloud address
        dataset: String,
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // New contract location - Purpose: Never overwritten
        output: String,
    },
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Clone, Copy, PartialEq, ValueEnum)]
// Define the enumeration called Format - Purpose: Text or JSON
enum Format { Text, Json }

// Define a function called command_line_json with a value - Purpose: Stable indented JSON with a final newline
fn command_line_json(value: &impl serde::Serialize) -> Result<String, VerifierError> {
    // Serialize - Purpose: Failure here would be a program fault
    serde_json::to_string_pretty(value).map(|text| text + "\n").map_err(|error| VerifierError::Internal(error.to_string()))
}

// Define a function called command_line_text with a report - Purpose: A readable summary for people
fn command_line_text(report: &Report) -> String {
    // Start with the verdict and counts - Purpose: The answer first
    let mut text = format!("{}: {} conform, {} violate, {} unchecked, {} other\n", if report.passed == Some(true) { "PASSED" } else { "FAILED" }, report.counts.conforms, report.counts.violates, report.counts.unchecked, report.counts.other);
    // Loop block: each listed file - Purpose: One line per finding or doubt
    for file in &report.files {
        // Loop block: findings - Purpose: Expected against found
        for violation in &file.violations { text += &format!("violates {} {}: expected {}, found {}\n", file.path.escape_debug(), violation.check, violation.expected, violation.found.escape_debug()); }
        // Loop block: doubts - Purpose: Why it could not be judged
        for note in &file.notes { text += &format!("unchecked {}: {note}\n", file.path.escape_debug()); }
    }
    // Loop block: classes - Purpose: Bytes per class
    for class in &report.classes { text += &format!("class {}: {} files, {} bytes\n", class.class_folder.escape_debug(), class.file_count, class.bytes); }
    // Return the text - Purpose: Done
    text
}

// Define a function called command_line_deliver - Purpose: Write to the location or the writer
fn command_line_deliver(text: &str, location: Option<&str>, output: &mut dyn Write) -> Result<(), VerifierError> {
    // Match on the destination - Purpose: A file or cloud object, or standard output
    match location { Some(location) => storage_write_bytes(location, text.as_bytes(), false), None => output.write_all(text.as_bytes()).map_err(|error| VerifierError::Internal(error.to_string())) }
}

// Define a function called command_line_execute - Purpose: Run one command and give its exit code
fn command_line_execute(command: Command, output: &mut dyn Write) -> Result<i32, VerifierError> {
    // Match on the command - Purpose: Three paths
    match command {
        // Check - Purpose: Judge against the contract
        Command::Check { dataset, contract, format, output: location, full_decode } => {
            // Load the contract - Purpose: Fail early on mistakes
            let mut loaded = contract_load(&contract, &storage_read_bytes(&contract, CONTRACT_LIMIT as u64)?)?;
            // Apply the option - Purpose: It can only turn decoding on
            loaded.full_decode |= full_decode;
            // Verify - Purpose: The core
            let report = verification_verify_dataset(storage_open_source(&dataset)?.as_ref(), &RealProber, Some(&loaded))?;
            // Render - Purpose: Chosen form
            let text = if format == Format::Json { command_line_json(&report)? } else { command_line_text(&report) };
            // Deliver - Purpose: Write it
            command_line_deliver(&text, location.as_deref(), output)?;
            // Choose the code - Purpose: Zero passes and one has findings
            Ok(if report.passed == Some(true) { 0 } else { 1 })
        }
        // Report - Purpose: Bytes per class without judging
        Command::Report { dataset, output: location } => {
            // Read the dataset - Purpose: No contract
            let report = verification_verify_dataset(storage_open_source(&dataset)?.as_ref(), &RealProber, None)?;
            // Deliver JSON - Purpose: Specified form
            command_line_deliver(&command_line_json(&report)?, location.as_deref(), output)?;
            // Succeed - Purpose: A report is not a judgement
            Ok(0)
        }
        // Initialize - Purpose: A starting contract
        Command::Init { dataset, output: location } => {
            // Propose - Purpose: From observed values
            let contract = verification_propose_contract(storage_open_source(&dataset)?.as_ref(), &RealProber)?;
            // Render in the form the name asks for - Purpose: TOML or JSON
            let text = if location.to_lowercase().ends_with(".json") { command_line_json(&contract)? } else { toml::to_string(&contract).map_err(|error| VerifierError::Internal(error.to_string()))? };
            // Write without replacing - Purpose: Protect user work
            storage_write_bytes(&location, text.as_bytes(), true)?;
            // Succeed - Purpose: Done
            Ok(0)
        }
    }
}

// Define a function called command_line_run with the arguments and a writer - Purpose: The entry point used by main
pub fn command_line_run(arguments: Vec<String>, output: &mut dyn Write) -> i32 {
    // Parse the arguments - Purpose: Help and version succeed and mistakes are exit two
    let parsed = match Arguments::try_parse_from(arguments) { Ok(parsed) => parsed, Err(error) => { let _ = if error.use_stderr() { write!(std::io::stderr(), "{error}") } else { write!(output, "{error}") }; return if error.use_stderr() { 2 } else { 0 }; } };
    // Run and map failures - Purpose: Message to standard error and the specified code
    command_line_execute(parsed.command, output).unwrap_or_else(|error| { let _ = writeln!(std::io::stderr(), "error: {}", error.error_model_message()); error.error_model_exit_code() })
}
