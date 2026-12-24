// Import the content type list - Purpose: Rules may only name known types
use crate::content_sniffing::KNOWN_CONTENT_TYPES;
// Import errors and types - Purpose: Schema errors and the contract
use crate::{error_model::VerifierError, types::*};

// Define the constant called CONTRACT_LIMIT - Purpose: One mebibyte is plenty for a contract
pub const CONTRACT_LIMIT: usize = 1_048_576;

// Define a function called contract_load with the file name and bytes - Purpose: Parse strictly and check every rule
pub fn contract_load(name: &str, bytes: &[u8]) -> Result<Contract, VerifierError> {
    // Define a closure called refuse - Purpose: Every problem is a schema error
    let refuse = |reason: String| VerifierError::Configuration(format!("{name}: {reason}"));
    // Check the size - Purpose: Bound the input
    if bytes.len() > CONTRACT_LIMIT { return Err(refuse("the contract is larger than one mebibyte".into())); }
    // Parse by name ending - Purpose: Both parsers refuse unknown and repeated keys of these structures
    let mut contract: Contract = if name.to_lowercase().ends_with(".json") { serde_json::from_slice(bytes).map_err(|error| refuse(error.to_string()))? } else { toml::from_str(std::str::from_utf8(bytes).map_err(|_| refuse("not UTF-8 text".into()))?).map_err(|error| refuse(error.to_string()))? };
    // Check the version and the rule list - Purpose: Only version 1 exists
    if contract.schema_version != "1" || contract.rules.is_empty() { return Err(refuse("schema_version must be \"1\" and at least one rule is needed".into())); }
    // Remember seen rules - Purpose: Find repeats
    let mut seen: Vec<(String, Modality, String)> = Vec::new();
    // Loop block: every rule - Purpose: Normalize and check
    for rule in &mut contract.rules {
        // Normalize the folder - Purpose: Trailing slashes do not matter
        rule.folder = rule.folder.trim_matches('/').to_string();
        // Refuse repeats - Purpose: The chosen rule must be certain
        if seen.iter().any(|(other, modality, folder)| *other == rule.name || (*modality == rule.modality && *folder == rule.folder)) { return Err(refuse(format!("rule {} repeats a name or a modality and folder pair", rule.name))); }
        // Remember it - Purpose: For later rules
        seen.push((rule.name.clone(), rule.modality, rule.folder.clone()));
        // Check the keys - Purpose: A key that cannot apply is a mistake
        contract_check_rule(rule).map_err(|reason| refuse(format!("rule {}: {reason}", rule.name)))?;
    }
    // Return the contract - Purpose: Ready to use
    Ok(contract)
}

// Define a function called contract_resolution with a text - Purpose: Split a width by height text
pub fn contract_resolution(text: &str) -> Option<(u32, u32)> {
    // Split and parse - Purpose: Both sides must be numbers
    let (width, height) = text.split_once('x')?;
    // Return the pair - Purpose: Used for comparison
    Some((width.parse().ok()?, height.parse().ok()?))
}

// Define a function called contract_check_rule with a rule - Purpose: Refuse keys that do not apply and impossible bounds
fn contract_check_rule(rule: &Rule) -> Result<(), String> {
    // Note which picture keys are used - Purpose: Pictures and video only
    let sized = !rule.resolutions.is_empty() || [rule.minimum_width_pixels, rule.maximum_width_pixels, rule.minimum_height_pixels, rule.maximum_height_pixels].iter().any(Option::is_some);
    // Note whether duration keys are used - Purpose: Sound and video only
    let timed = rule.minimum_duration_seconds.is_some() || rule.maximum_duration_seconds.is_some();
    // Check each group against the kind - Purpose: Specification rules
    if (sized && rule.modality == Modality::Audio) || (timed && rule.modality == Modality::Image) || (!rule.sample_rates_hertz.is_empty() && rule.modality != Modality::Audio) || (!rule.channel_counts.is_empty() && rule.modality == Modality::Video) { return Err("a key does not apply to this modality".into()); }
    // Check content type names - Purpose: Misspellings must not pass silently
    if rule.content_types.iter().any(|name| !KNOWN_CONTENT_TYPES.contains(&name.as_str())) { return Err("unknown content type".into()); }
    // Check resolution texts - Purpose: Width by height
    if rule.resolutions.iter().any(|text| contract_resolution(text).is_none()) { return Err("a resolution must look like 640x480".into()); }
    // Check durations are ordinary numbers - Purpose: Not a number would compare as false everywhere
    if [rule.minimum_duration_seconds, rule.maximum_duration_seconds].iter().flatten().any(|value| !value.is_finite() || *value < 0.0) { return Err("durations must be zero or more".into()); }
    // Check bound order - Purpose: A minimum above its maximum can never pass
    if rule.minimum_width_pixels > rule.maximum_width_pixels.or(Some(u32::MAX)) || rule.minimum_height_pixels > rule.maximum_height_pixels.or(Some(u32::MAX)) || rule.minimum_duration_seconds.unwrap_or(0.0) > rule.maximum_duration_seconds.unwrap_or(f64::MAX) { return Err("a minimum is larger than its maximum".into()); }
    // Accept the rule - Purpose: All checks passed
    Ok(())
}
