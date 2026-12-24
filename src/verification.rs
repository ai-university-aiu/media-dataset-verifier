// Import the sniffer - Purpose: Content and name endings
use crate::content_sniffing::{content_sniffing_allowed_types, content_sniffing_identify};
// Import helpers - Purpose: Resolution texts and the kind before reading
use crate::{contract::contract_resolution, media_reading::media_reading_modality};
// Import errors and types - Purpose: The core works only with these
use crate::{error_model::VerifierError, types::*};
// Import ordered collections - Purpose: Sorted and repeatable output
use std::collections::{BTreeMap, BTreeSet};

// Define a function called verification_class_folder with a path - Purpose: The first folder names the class
fn verification_class_folder(path: &str) -> String {
    // Split at the first slash - Purpose: Files at the top belong to the root class
    path.split_once('/').map_or("(root)".to_string(), |(first, _)| first.to_string())
}

// Define a function called verification_extension with a path - Purpose: The lowercase name ending
fn verification_extension(path: &str) -> String {
    // Take the text after the last dot of the file name - Purpose: Dots in folder names do not count
    path.rsplit('/').next().and_then(|name| name.rsplit_once('.')).map_or(String::new(), |(_, ending)| ending.to_lowercase())
}

// Define a function called verification_find_rule - Purpose: The rule with the deepest folder that holds the file
fn verification_find_rule<'a>(contract: &'a Contract, modality: Modality, path: &str) -> Option<&'a Rule> {
    // Keep matching rules and take the longest folder - Purpose: The most specific rule wins
    contract.rules.iter().filter(|rule| rule.modality == modality && (rule.folder.is_empty() || path.strip_prefix(&rule.folder).is_some_and(|rest| rest.starts_with('/')))).max_by_key(|rule| rule.folder.len())
}

// Define a function called verification_apply_rule - Purpose: Compare every declared property with the measured value
fn verification_apply_rule(rule: &Rule, record: &mut FileRecord) {
    // Copy the values - Purpose: The record is changed below
    let measured = record.measured.clone();
    // Define a closure called judge - Purpose: A missing value is a doubt and a wrong value is a finding
    let mut judge = |check: &str, declared: bool, expected: String, found: Option<(String, bool)>| {
        // Skip undeclared properties - Purpose: Only the contract is enforced
        if !declared { return; }
        // Match on the reading - Purpose: Three possible results
        match found { None => record.notes.push(format!("{check} is declared but could not be read")), Some((value, false)) => record.violations.push(Violation { rule: rule.name.clone(), check: check.into(), expected, found: value }), Some(_) => {} }
    };
    // Check the content type - Purpose: Allowed list
    judge("content_type", !rule.content_types.is_empty(), rule.content_types.join(" or "), record.content_type.clone().map(|name| (name.clone(), rule.content_types.contains(&name))));
    // Check the sample rate - Purpose: Allowed list
    judge("sample_rate_hertz", !rule.sample_rates_hertz.is_empty(), format!("{:?}", rule.sample_rates_hertz), measured.sample_rate_hertz.map(|value| (value.to_string(), rule.sample_rates_hertz.contains(&value))));
    // Check the channels - Purpose: Allowed list
    judge("channel_count", !rule.channel_counts.is_empty(), format!("{:?}", rule.channel_counts), measured.channel_count.map(|value| (value.to_string(), rule.channel_counts.contains(&value))));
    // Pair the sizes - Purpose: Resolution needs both
    let size = measured.width_pixels.zip(measured.height_pixels);
    // Check the resolution - Purpose: Allowed list
    judge("resolution", !rule.resolutions.is_empty(), rule.resolutions.join(" or "), size.map(|pair| (format!("{}x{}", pair.0, pair.1), rule.resolutions.iter().any(|text| contract_resolution(text) == Some(pair)))));
    // Loop block: width and height bounds - Purpose: Same logic for both
    for (check, low, high, value) in [("width_pixels", rule.minimum_width_pixels, rule.maximum_width_pixels, measured.width_pixels), ("height_pixels", rule.minimum_height_pixels, rule.maximum_height_pixels, measured.height_pixels)] {
        // Check the bounds - Purpose: Inclusive limits
        judge(check, low.is_some() || high.is_some(), format!("from {} to {}", low.map_or("any".into(), |number| number.to_string()), high.map_or("any".into(), |number| number.to_string())), value.map(|number| (number.to_string(), low.is_none_or(|bound| number >= bound) && high.is_none_or(|bound| number <= bound))));
    }
    // Read the duration bounds - Purpose: Inclusive limits
    let (low, high) = (rule.minimum_duration_seconds, rule.maximum_duration_seconds);
    // Check the duration - Purpose: Sound and video
    judge("duration_seconds", low.is_some() || high.is_some(), format!("from {} to {}", low.map_or("any".into(), |number| number.to_string()), high.map_or("any".into(), |number| number.to_string())), measured.duration_seconds.map(|number| (format!("{number:.3}"), low.is_none_or(|bound| number >= bound) && high.is_none_or(|bound| number <= bound))));
}

// Define a function called verification_verify_file - Purpose: Judge one dataset entry
pub fn verification_verify_file(source: &dyn DatasetSource, prober: &dyn MediaProber, contract: Option<&Contract>, entry: &SourceEntry) -> Result<FileRecord, VerifierError> {
    // Start the record - Purpose: Filled step by step
    let mut record = FileRecord { path: entry.path.clone(), class_folder: verification_class_folder(&entry.path), bytes: entry.bytes, status: "unchecked".into(), content_type: None, modality: None, measured: Measured::default(), violations: vec![], notes: vec![] };
    // Conditional block: pointers - Purpose: Never followed, never passed
    if entry.symbolic_link { record.notes.push("a symbolic link is not followed".into()); return Ok(record); }
    // Fetch the file - Purpose: Local path and first bytes
    let file = source.types_materialize(entry)?;
    // Identify the content - Purpose: From the first bytes
    let content_type = content_sniffing_identify(&file.head);
    // Look at the name ending - Purpose: What the name claims
    let extension = verification_extension(&entry.path);
    // List what the ending allows - Purpose: Empty for names that are not media
    let allowed = content_sniffing_allowed_types(&extension);
    // Conditional block: content unknown - Purpose: Either not media or unreadable media
    let Some(content_type) = content_type else {
        // Separate the two cases - Purpose: A media ending with unreadable content is a finding
        if allowed.is_empty() { record.status = "other".into(); } else { record.status = "violates".into(); record.violations.push(Violation { rule: String::new(), check: "decodable".into(), expected: format!("content matching the ending .{extension}"), found: "not a recognised media format".into() }); }
        // Return now - Purpose: Nothing can be read
        return Ok(record);
    };
    // Record the content type - Purpose: Evidence
    record.content_type = Some(content_type.to_string());
    // Check the ending - Purpose: Names must not lie
    if !allowed.contains(&content_type) { record.violations.push(Violation { rule: String::new(), check: "extension_matches_content".into(), expected: format!("an ending for {content_type}"), found: if extension.is_empty() { "no ending".into() } else { format!(".{extension}") } }); }
    // Measure the file - Purpose: The prober decides how
    let probe = prober.types_probe(&file.path, content_type, contract.is_some_and(|contract| contract.full_decode));
    // Record kind and values - Purpose: Evidence
    (record.modality, record.measured) = (Some(probe.modality), probe.measured);
    // Match on the outcome - Purpose: Damage is a finding and no reader is a doubt
    let damaged = match probe.outcome { ProbeOutcome::Read => false, ProbeOutcome::Damaged(reason) => { record.violations.push(Violation { rule: String::new(), check: "decodable".into(), expected: "a file that can be decoded".into(), found: reason }); true } ProbeOutcome::Unsupported(reason) => { record.notes.push(reason); false } };
    // Conditional block: apply the rule - Purpose: Only healthy files have values worth judging
    if let Some(contract) = contract.filter(|_| !damaged) {
        // Find the rule - Purpose: By kind and folder
        match verification_find_rule(contract, record.modality.unwrap_or_else(|| media_reading_modality(content_type)), &record.path) { Some(rule) => verification_apply_rule(rule, &mut record), None => record.notes.push("no rule covers this file".into()) }
    }
    // Choose the status - Purpose: A finding outranks a doubt
    record.status = if !record.violations.is_empty() { "violates" } else if !record.notes.is_empty() { "unchecked" } else { "conforms" }.into();
    // Return the record - Purpose: Done
    Ok(record)
}

// Define a function called verification_verify_dataset - Purpose: Judge every file and add up the classes
pub fn verification_verify_dataset(source: &dyn DatasetSource, prober: &dyn MediaProber, contract: Option<&Contract>) -> Result<Report, VerifierError> {
    // List the files - Purpose: Sorted by the source
    let entries = source.types_entries()?;
    // Refuse an empty dataset - Purpose: A wrong folder or prefix must not pass
    if entries.is_empty() { return Err(VerifierError::Unreadable("the dataset location holds no files".into())); }
    // Prepare the totals - Purpose: Filled per file
    let (mut classes, mut counts, mut files) = (BTreeMap::<String, ClassSummary>::new(), Counts::default(), Vec::new());
    // Loop block: every entry - Purpose: One at a time so copies are deleted promptly
    for entry in &entries {
        // Judge the file - Purpose: Core step
        let record = verification_verify_file(source, prober, contract, entry)?;
        // Find the class - Purpose: Create it on first sight
        let class = classes.entry(record.class_folder.clone()).or_insert_with(|| ClassSummary { class_folder: record.class_folder.clone(), ..ClassSummary::default() });
        // Add the totals - Purpose: All files count
        (class.file_count, class.bytes) = (class.file_count + 1, class.bytes + record.bytes);
        // Add by kind - Purpose: Bytes per class and modality
        match record.modality { Some(Modality::Image) => class.image_bytes += record.bytes, Some(Modality::Audio) => class.audio_bytes += record.bytes, Some(Modality::Video) => class.video_bytes += record.bytes, None => class.other_bytes += record.bytes }
        // Count the status - Purpose: Summary numbers
        match record.status.as_str() { "conforms" => counts.conforms += 1, "violates" => counts.violates += 1, "other" => counts.other += 1, _ => counts.unchecked += 1 }
        // Keep files needing attention - Purpose: Only with a contract
        if contract.is_some() && (record.status == "violates" || record.status == "unchecked") { files.push(record); }
    }
    // Decide the verdict - Purpose: Unchecked files fail unless the contract says to report them
    let passed = contract.map(|contract| counts.violates == 0 && (counts.unchecked == 0 || contract.unchecked_files == UncheckedPolicy::Report));
    // Return the report - Purpose: Done
    Ok(Report { schema_version: "1".into(), passed, counts, classes: classes.into_values().collect(), files })
}

// Define the type called Observed - Purpose: Values seen for one kind of media in one class
type Observed = (BTreeSet<String>, BTreeSet<u32>, BTreeSet<u32>, BTreeSet<String>);

// Define a function called verification_propose_contract - Purpose: Write a starting contract from what the dataset holds
pub fn verification_propose_contract(source: &dyn DatasetSource, prober: &dyn MediaProber) -> Result<Contract, VerifierError> {
    // Prepare the groups - Purpose: By class folder and kind name
    let mut groups = BTreeMap::<(String, &str), (Modality, Observed)>::new();
    // Loop block: every entry - Purpose: Observe healthy files
    for entry in source.types_entries()? {
        // Read the file - Purpose: No contract yet
        let record = verification_verify_file(source, prober, None, &entry)?;
        // Skip anything not healthy media - Purpose: Faults must not become the contract
        let (Some(modality), "conforms", Some(content_type)) = (record.modality, record.status.as_str(), record.content_type) else { continue };
        // Name the group - Purpose: The root class covers the whole dataset
        let folder = if record.class_folder == "(root)" { String::new() } else { record.class_folder };
        // Find the group - Purpose: Create on first sight
        let group = &mut groups.entry((folder, match modality { Modality::Image => "image", Modality::Audio => "audio", Modality::Video => "video" })).or_insert_with(|| (modality, Observed::default())).1;
        // Add the content type - Purpose: Allowed list
        group.0.insert(content_type);
        // Add the rate and channels - Purpose: Allowed lists
        group.1.extend(record.measured.sample_rate_hertz);
        // Add the channels - Purpose: Video has none
        group.2.extend(record.measured.channel_count);
        // Add the resolution - Purpose: Allowed list
        group.3.extend(record.measured.width_pixels.zip(record.measured.height_pixels).map(|(width, height)| format!("{width}x{height}")));
    }
    // Refuse an empty proposal - Purpose: A contract needs a rule
    if groups.is_empty() { return Err(VerifierError::Unreadable("no healthy media file was found to learn from".into())); }
    // Build the rules - Purpose: One per group
    let rules = groups.into_iter().map(|((folder, kind), (modality, seen))| Rule { name: if folder.is_empty() { kind.to_string() } else { format!("{kind} in {folder}") }, modality, folder, content_types: seen.0.into_iter().collect(), sample_rates_hertz: seen.1.into_iter().collect(), channel_counts: seen.2.into_iter().collect(), resolutions: seen.3.into_iter().collect(), minimum_width_pixels: None, maximum_width_pixels: None, minimum_height_pixels: None, maximum_height_pixels: None, minimum_duration_seconds: None, maximum_duration_seconds: None }).collect();
    // Return the contract - Purpose: The user edits it
    Ok(Contract { schema_version: "1".into(), unchecked_files: UncheckedPolicy::Fail, full_decode: false, rules })
}
