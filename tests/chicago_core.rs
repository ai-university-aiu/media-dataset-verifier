// Share the helpers - Purpose: Tiny media files
mod common;
// Import the real parts - Purpose: Chicago School tests use them together
use media_dataset_verifier::{content_sniffing::*, contract::contract_load, media_reading::RealProber, types::*};
// Import the helpers - Purpose: Paths
use common::{common_folder, common_media};

// Define a function called probe with a name and a decode setting - Purpose: Sniff and measure a tiny file
fn probe(name: &str, full: bool) -> (&'static str, Probe) {
    // Read the bytes - Purpose: The head identifies the type
    let bytes = std::fs::read(common_media(name)).unwrap();
    // Identify - Purpose: From content
    let content = content_sniffing_identify(&bytes[..bytes.len().min(64)]).unwrap();
    // Measure - Purpose: The real reader
    (content, RealProber.types_probe(&common_media(name), content, full))
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test every picture format - Purpose: Header and full decode
fn pictures_report_size_and_channels() {
    // Each format - Purpose: All six
    for (name, kind) in [("still.png", "png"), ("still.jpg", "jpeg"), ("still.gif", "gif"), ("still.bmp", "bmp"), ("still.tiff", "tiff"), ("still.webp", "webp")] {
        // Both depths - Purpose: Header then every pixel
        for full in [false, true] {
            // Probe - Purpose: Real decoder
            let (content, result) = probe(name, full);
            // Check the values - Purpose: The generated size
            assert_eq!((content, result.outcome, result.measured.width_pixels, result.measured.height_pixels, result.modality), (kind, ProbeOutcome::Read, Some(64), Some(48), Modality::Image), "{name}");
            // Color channels exist - Purpose: Three or four
            assert!(result.measured.channel_count.unwrap() >= 3, "{name}");
        }
    }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test sound formats - Purpose: Rate, channels and duration
fn sounds_report_rate_channels_and_duration() {
    // Each format - Purpose: Opus always reports 48000
    for (name, rate) in [("tone.wav", 16000), ("tone.flac", 16000), ("tone.mp3", 16000), ("tone.ogg", 16000), ("tone.opus", 48000), ("tone.aiff", 16000), ("tone.m4a", 16000)] {
        // Probe the header - Purpose: Default mode
        let (_, result) = probe(name, false);
        // Check the values - Purpose: As generated
        assert_eq!((result.outcome, result.measured.sample_rate_hertz, result.measured.channel_count, result.modality), (ProbeOutcome::Read, Some(rate), Some(1), Modality::Audio), "{name}");
        // Check the duration - Purpose: About two tenths of a second
        assert!((result.measured.duration_seconds.unwrap() - 0.2).abs() < 0.15, "{name} {:?}", result.measured.duration_seconds);
        // Full decode - Purpose: Opus has no decoder, the rest succeed
        assert_eq!(matches!(probe(name, true).1.outcome, ProbeOutcome::Unsupported(_)), name == "tone.opus", "{name}");
        // Full decode finds no damage - Purpose: Healthy files are not accused
        assert!(!matches!(probe(name, true).1.outcome, ProbeOutcome::Damaged(_)), "{name}");
    }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test video containers - Purpose: Size and duration from headers
fn videos_report_size_and_duration() {
    // Each container - Purpose: MP4, MOV, MKV, WebM
    for name in ["clip.mp4", "clip.mov", "sound.mkv", "clip.webm"] {
        // Probe - Purpose: Own readers
        let (_, result) = probe(name, false);
        // Check the values - Purpose: As generated
        assert_eq!((result.outcome, result.modality, result.measured.width_pixels, result.measured.height_pixels), (ProbeOutcome::Read, Modality::Video, Some(64), Some(48)), "{name}");
        // Check the duration - Purpose: Under one second
        assert!(result.measured.duration_seconds.unwrap() > 0.1 && result.measured.duration_seconds.unwrap() < 1.0, "{name}");
        // Full decode is not available - Purpose: Never pass it as fully decoded
        assert!(matches!(probe(name, true).1.outcome, ProbeOutcome::Unsupported(_)), "{name}");
    }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test files cut short - Purpose: Damage is found
fn truncated_files_are_damaged() {
    // Make a folder - Purpose: Cut copies
    let folder = common_folder("truncated");
    // Each case with its depth - Purpose: Containers are caught from headers, the rest by full decode
    for (name, full) in [("clip.mp4", false), ("clip.webm", false), ("sound.mkv", false), ("tone.wav", true), ("tone.flac", true), ("tone.aiff", true), ("still.png", true), ("still.jpg", true), ("still.bmp", true), ("still.gif", true), ("still.tiff", true), ("still.webp", true)] {
        // Read the file - Purpose: Source bytes
        let bytes = std::fs::read(common_media(name)).unwrap();
        // Write two thirds - Purpose: Header stays valid
        std::fs::write(folder.join(name), &bytes[..bytes.len() * 2 / 3]).unwrap();
        // Identify - Purpose: From content
        let content = content_sniffing_identify(&bytes[..64]).unwrap();
        // Probe - Purpose: Real reader
        let outcome = RealProber.types_probe(&folder.join(name), content, full).outcome;
        // Expect damage - Purpose: Never read as healthy
        assert!(matches!(outcome, ProbeOutcome::Damaged(_)), "{name} {outcome:?}");
    }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test recognised formats without readers - Purpose: Unchecked, never passed
fn avi_is_unsupported() { assert!(matches!(probe("clip.avi", false).1.outcome, ProbeOutcome::Unsupported(_))); }

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test name endings - Purpose: Endings map to content types
fn endings_allow_their_content() {
    // Check pairs - Purpose: Common endings
    assert!(content_sniffing_allowed_types("jpg").contains(&"jpeg") && content_sniffing_allowed_types("mov").contains(&"quicktime") && content_sniffing_allowed_types("m4a").contains(&"mp4"));
    // Unknown endings allow nothing - Purpose: They are not media endings
    assert!(content_sniffing_allowed_types("csv").is_empty());
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test strict contracts - Purpose: Mistakes are refused with exit code two
fn bad_contracts_are_refused() {
    // A sound rule head - Purpose: Shared text
    let head = "schema_version='1'\n[[rules]]\nname='a'\nmodality='audio'\n";
    // Each mistake - Purpose: Unknown key, repeated key, wrong modality key, reversed bounds, unknown content type, repeated rule
    for tail in ["colour=1", "name='b'", "resolutions=['1x1']", "minimum_duration_seconds=2\nmaximum_duration_seconds=1", "content_types=['exe']", "[[rules]]\nname='a'\nmodality='image'", "[[rules]]\nname='b'\nmodality='audio'", "maximum_duration_seconds=nan"] {
        // Expect refusal - Purpose: Exit two
        assert_eq!(contract_load("c.toml", format!("{head}{tail}").as_bytes()).unwrap_err().error_model_exit_code(), 2, "{tail}");
    }
    // Repeated JSON key - Purpose: Refused too
    assert!(contract_load("c.json", br#"{"schema_version":"1","schema_version":"1","rules":[{"name":"a","modality":"audio"}]}"#).is_err());
    // Version and emptiness - Purpose: Both refused
    assert!(contract_load("c.json", br#"{"schema_version":"2","rules":[{"name":"a","modality":"audio"}]}"#).is_err() && contract_load("c.json", br#"{"schema_version":"1","rules":[]}"#).is_err());
    // Oversize - Purpose: One mebibyte limit
    assert!(contract_load("c.toml", &vec![b'#'; 1_048_577]).is_err());
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test healthy sound of many lengths - Purpose: A partial last packet is not damage
fn healthy_sound_of_odd_lengths_is_not_accused() {
    // Make a folder - Purpose: Generated files
    let folder = common_folder("lengths");
    // Each frame count - Purpose: Around packet boundaries, odd and even
    for frames in [1u32, 1151, 1153, 3204, 4097] {
        // Build a one channel sixteen bit WAV header - Purpose: Exact declared sizes
        let mut bytes = [b"RIFF".as_slice(), &(36 + frames * 2).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 1, 0], &8000u32.to_le_bytes(), &16000u32.to_le_bytes(), &[2, 0, 16, 0], b"data", &(frames * 2).to_le_bytes()].concat();
        // Add silence - Purpose: The samples
        bytes.resize(bytes.len() + frames as usize * 2, 0);
        // Write it - Purpose: A real file
        std::fs::write(folder.join("a.wav"), bytes).unwrap();
        // Full decode - Purpose: Must read
        assert_eq!(RealProber.types_probe(&folder.join("a.wav"), "wav", true).outcome, ProbeOutcome::Read, "{frames}");
    }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Test files missing only their end - Purpose: A small cut behind a valid header is found
fn files_missing_their_end_are_damaged() {
    // Make a folder - Purpose: Cut copies
    let folder = common_folder("tails");
    // Each case with the bytes removed and the decode depth - Purpose: End markers and declared lengths
    for (name, removed, full) in [("tone.ogg", 40, true), ("tone.mp3", 100, true), ("still.gif", 1, true), ("still.png", 6, true), ("fragmented.mp4", 0, false)] {
        // Read the file - Purpose: Source bytes
        let mut bytes = std::fs::read(common_media(name)).unwrap();
        // Identify - Purpose: From content
        let content = content_sniffing_identify(&bytes[..64]).unwrap();
        // The whole file is healthy - Purpose: No false accusation
        assert_eq!(RealProber.types_probe(&common_media(name), content, false).outcome, ProbeOutcome::Read, "{name}");
        // Cut the end or add a broken box header - Purpose: The two ways a tail goes wrong
        if removed > 0 { bytes.truncate(bytes.len() - removed); } else { bytes.extend_from_slice(&[0, 0, 1]); }
        // Write it - Purpose: A real file
        std::fs::write(folder.join(name), bytes).unwrap();
        // Probe - Purpose: Real reader
        let outcome = RealProber.types_probe(&folder.join(name), content, full).outcome;
        // Expect damage - Purpose: Never read as healthy
        assert!(matches!(outcome, ProbeOutcome::Damaged(_)), "{name} {outcome:?}");
    }
}
