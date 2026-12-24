// Import the core and its boundaries - Purpose: London School tests replace the neighbors
use media_dataset_verifier::{contract::contract_load, error_model::VerifierError, types::*, verification::verification_verify_dataset};
// Import a cell - Purpose: Mocks record the conversation
use std::cell::RefCell;

// Define the structure called MockSource - Purpose: Stand in for storage
struct MockSource(Vec<(SourceEntry, Vec<u8>)>, RefCell<Vec<String>>);
// Implement the source boundary - Purpose: Answer from memory and record fetches
impl DatasetSource for MockSource {
    // Define the listing - Purpose: Fixed entries
    fn types_entries(&self) -> Result<Vec<SourceEntry>, VerifierError> { Ok(self.0.iter().map(|item| item.0.clone()).collect()) }
    // Define the fetch - Purpose: Record which files were opened
    fn types_materialize(&self, entry: &SourceEntry) -> Result<Materialized, VerifierError> {
        // Record the call - Purpose: Tests inspect it
        self.1.borrow_mut().push(entry.path.clone());
        // Find the head - Purpose: Content identification
        let head = self.0.iter().find(|item| item.0.path == entry.path).unwrap().1.clone();
        // Return the stand-in - Purpose: The path is never opened by the mock prober
        Ok(Materialized { path: "unused".into(), head, temporary: false })
    }
}

// Define the structure called MockProber - Purpose: Stand in for the decoders
struct MockProber(Probe, RefCell<Vec<(String, bool)>>);
// Implement the prober boundary - Purpose: Fixed answer and a record of calls
impl MediaProber for MockProber {
    // Define the probe - Purpose: Record content type and decode setting
    fn types_probe(&self, _path: &std::path::Path, content_type: &str, full_decode: bool) -> Probe {
        // Record the call - Purpose: Tests inspect it
        self.1.borrow_mut().push((content_type.to_string(), full_decode));
        // Answer - Purpose: The planned probe
        self.0.clone()
    }
}

// Define a function called entry - Purpose: Build a source entry with WAV content
fn entry(path: &str, symbolic_link: bool) -> (SourceEntry, Vec<u8>) { (SourceEntry { path: path.into(), bytes: 10, symbolic_link }, b"RIFF\0\0\0\0WAVEfmt ".to_vec()) }
// Define a function called audio - Purpose: Build a probe of a sound file
fn audio(rate: u32, outcome: ProbeOutcome) -> MockProber { MockProber(Probe { modality: Modality::Audio, measured: Measured { sample_rate_hertz: Some(rate), ..Measured::default() }, outcome }, RefCell::new(vec![])) }
// Define a function called contract - Purpose: Load a small contract
fn contract(extra: &str) -> Contract { contract_load("c.toml", format!("schema_version='1'\n{extra}\n[[rules]]\nname='speech'\nmodality='audio'\nsample_rates_hertz=[16000]\n[[rules]]\nname='music'\nmodality='audio'\nfolder='music'\nsample_rates_hertz=[44100]\n").as_bytes()).unwrap() }

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test the deepest folder rule - Purpose: Longest folder wins
fn longest_folder_rule_wins_and_classes_are_totalled() {
    // Two files at the same rate - Purpose: Only one folder allows it
    let source = MockSource(vec![entry("music/a.wav", false), entry("talk/b.wav", false)], RefCell::new(vec![]));
    // Verify - Purpose: Run the core
    let report = verification_verify_dataset(&source, &audio(44100, ProbeOutcome::Read), Some(&contract(""))).unwrap();
    // One violation under the root rule - Purpose: The music folder conforms
    assert_eq!((report.counts.conforms, report.counts.violates, report.passed), (1, 1, Some(false)));
    // Name the rule and values - Purpose: Findings are actionable
    assert_eq!((report.files[0].violations[0].rule.as_str(), report.files[0].violations[0].found.as_str()), ("speech", "44100"));
    // Totals by class - Purpose: Bytes per class
    assert_eq!(report.classes.iter().map(|class| (class.class_folder.as_str(), class.audio_bytes)).collect::<Vec<_>>(), [("music", 10), ("talk", 10)]);
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test symbolic links - Purpose: Pointers are neither fetched nor probed
fn symbolic_link_is_unchecked_and_never_fetched() {
    // One pointer - Purpose: Nothing else
    let source = MockSource(vec![entry("a.wav", true)], RefCell::new(vec![]));
    // A prober - Purpose: It must stay silent
    let prober = audio(16000, ProbeOutcome::Read);
    // Verify - Purpose: Default policy fails unchecked
    let report = verification_verify_dataset(&source, &prober, Some(&contract(""))).unwrap();
    // Check the conversation - Purpose: No calls
    assert!(source.1.borrow().is_empty() && prober.1.borrow().is_empty());
    // Check the verdict - Purpose: Never passed
    assert_eq!((report.counts.unchecked, report.passed), (1, Some(false)));
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test the decode setting and the policy - Purpose: The setting reaches the prober
fn full_decode_reaches_prober_and_report_policy_passes_unchecked() {
    // One file - Purpose: Minimal
    let source = MockSource(vec![entry("a.wav", false)], RefCell::new(vec![]));
    // An unsupported answer - Purpose: Unchecked
    let prober = audio(16000, ProbeOutcome::Unsupported("no reader".into()));
    // Verify with report policy - Purpose: User accepts unchecked
    let report = verification_verify_dataset(&source, &prober, Some(&contract("full_decode=true\nunchecked_files='report'"))).unwrap();
    // Check the conversation - Purpose: WAV with full decode
    assert_eq!(*prober.1.borrow(), [("wav".to_string(), true)]);
    // Check the verdict - Purpose: Listed but passing
    assert_eq!((report.counts.unchecked, report.passed, report.files.len()), (1, Some(true), 1));
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test damage and missing values - Purpose: Damage violates and an unread value is unchecked
fn damage_violates_and_missing_value_is_unchecked() {
    // One file - Purpose: Minimal
    let source = MockSource(vec![entry("a.wav", false)], RefCell::new(vec![]));
    // Damaged answer - Purpose: Decodable check
    let damaged = verification_verify_dataset(&source, &audio(16000, ProbeOutcome::Damaged("cut".into())), Some(&contract(""))).unwrap();
    // Check the finding - Purpose: Named decodable
    assert_eq!(damaged.files[0].violations[0].check, "decodable");
    // A probe with no sample rate - Purpose: The declared value cannot be read
    let silent = MockProber(Probe { modality: Modality::Audio, measured: Measured::default(), outcome: ProbeOutcome::Read }, RefCell::new(vec![]));
    // Verify - Purpose: Unchecked, not passed
    assert_eq!(verification_verify_dataset(&source, &silent, Some(&contract(""))).unwrap().counts.unchecked, 1);
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test an empty dataset - Purpose: Nothing to check must not pass
fn empty_dataset_is_unreadable() {
    // No entries - Purpose: A wrong folder looks like this
    let source = MockSource(vec![], RefCell::new(vec![]));
    // Expect exit code three - Purpose: Refuse to pass nothing
    assert_eq!(verification_verify_dataset(&source, &audio(1, ProbeOutcome::Read), None).unwrap_err().error_model_exit_code(), 3);
}
