// Import reading and seeking - Purpose: Only small headers are read, never whole files
use std::io::{Read, Seek, SeekFrom};

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Default, Clone)]
// Define the structure called ContainerFacts - Purpose: What a video or MP4 file declares
pub struct ContainerFacts {
    // Whether a picture track exists - Purpose: Decides video or audio
    pub has_video: bool,
    // Whether a sound track exists - Purpose: A file with no track at all is damaged
    pub has_audio: bool,
    // Picture width - Purpose: First video track
    pub width: Option<u32>,
    // Picture height - Purpose: First video track
    pub height: Option<u32>,
    // Sound sample rate - Purpose: First sound track
    pub sample_rate: Option<u32>,
    // Sound channels - Purpose: First sound track
    pub channels: Option<u32>,
    // Length in seconds - Purpose: Absent when the file does not say
    pub duration: Option<f64>,
}

// Define the constant called STEP_LIMIT - Purpose: A hostile file cannot make the walk endless
const STEP_LIMIT: u32 = 100_000;

// Define a function called container_reading_bytes with a reader, a position and a count - Purpose: Read a small piece or report a short file
fn container_reading_bytes<R: Read + Seek>(reader: &mut R, position: u64, count: usize) -> Result<Vec<u8>, String> {
    // Move there - Purpose: Random access
    reader.seek(SeekFrom::Start(position)).map_err(|_| "cannot seek in the file".to_string())?;
    // Prepare the buffer - Purpose: The count is bounded by the callers
    let mut buffer = vec![0; count];
    // Fill it - Purpose: A short file is damage
    reader.read_exact(&mut buffer).map_err(|_| "the file ends inside a header".to_string())?;
    // Return the bytes - Purpose: Parsed by the caller
    Ok(buffer)
}

// Define a function called container_reading_number with bytes - Purpose: Read a big-endian whole number of up to eight bytes
fn container_reading_number(bytes: &[u8]) -> u64 {
    // Fold the bytes - Purpose: Most significant first
    bytes.iter().fold(0, |total, byte| (total << 8) | u64::from(*byte))
}

// Define a function called container_reading_boxes with a range - Purpose: Walk MP4 boxes, which are labelled blocks that state their own length
fn container_reading_boxes<R: Read + Seek>(reader: &mut R, start: u64, end: u64, depth: u8, state: &mut (ContainerFacts, [u8; 4], u32, bool)) -> Result<(), String> {
    // Set the position - Purpose: Begin at the range start
    let mut position = start;
    // Loop block: one box at a time - Purpose: Until fewer bytes remain than a box header needs
    while position + 8 <= end {
        // Count the step - Purpose: Bound the work
        state.2 += 1;
        // Stop hostile files - Purpose: Bound the work
        if state.2 > STEP_LIMIT { return Err("too many boxes".into()); }
        // Read the header - Purpose: Size then name
        let header = container_reading_bytes(reader, position, 8)?;
        // Decode the size - Purpose: One means a long size follows and zero means to the end
        let (mut size, mut header_length) = (container_reading_number(&header[..4]), 8u64);
        // Conditional block: long size - Purpose: Large files
        if size == 1 { size = container_reading_number(&container_reading_bytes(reader, position + 8, 8)?); header_length = 16; }
        // Conditional block: open size - Purpose: Runs to the end of the range
        if size == 0 { size = end - position; }
        // Check the size - Purpose: A box past the end means the file was cut short
        if size < header_length || size > end - position { return Err(format!("a box of {size} bytes does not fit in the {} bytes left", end - position)); }
        // Locate the payload - Purpose: Content of the box
        let (name, payload, stop) = (&header[4..8], position + header_length, position + size);
        // Match on the name - Purpose: Read only what is needed
        match name {
            // Containers - Purpose: Descend, within a depth limit
            b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" if depth < 8 => { state.3 |= name == b"moov"; if name == b"trak" { state.1 = [0; 4]; } container_reading_boxes(reader, payload, stop, depth + 1, state)?; }
            // Movie header - Purpose: Total length
            b"mvhd" => {
                // Read the version - Purpose: It sets the field widths
                let version = container_reading_bytes(reader, payload, 1)?[0];
                // Read the time scale and length - Purpose: Seconds are length divided by scale
                let (scale, length) = if version == 1 { let data = container_reading_bytes(reader, payload + 20, 12)?; (container_reading_number(&data[..4]), container_reading_number(&data[4..])) } else { let data = container_reading_bytes(reader, payload + 12, 8)?; (container_reading_number(&data[..4]), container_reading_number(&data[4..])) };
                // Keep a real length only - Purpose: Zero and all ones mean unknown
                if scale > 0 && length > 0 && length != u64::from(u32::MAX) && length != u64::MAX { state.0.duration = Some(length as f64 / scale as f64); }
            }
            // First handler box of a track - Purpose: Says picture or sound, while QuickTime adds a second data handler
            b"hdlr" if state.1 == [0; 4] => state.1.copy_from_slice(&container_reading_bytes(reader, payload + 8, 4)?),
            // Sample description of a picture track - Purpose: Width and height
            b"stsd" if &state.1 == b"vide" && !state.0.has_video => {
                // Read the fixed part - Purpose: Sizes sit at a fixed place
                let data = container_reading_bytes(reader, payload + 40, 4)?;
                // Store the values - Purpose: First picture track
                (state.0.has_video, state.0.width, state.0.height) = (true, Some(container_reading_number(&data[..2]) as u32), Some(container_reading_number(&data[2..]) as u32));
            }
            // Sample description of a sound track - Purpose: Channels and rate
            b"stsd" if &state.1 == b"soun" && !state.0.has_audio => {
                // Read the fixed part - Purpose: Channel count then sample size then rate
                let data = container_reading_bytes(reader, payload + 32, 12)?;
                // Store the values - Purpose: The rate is a fixed-point number whose upper half is the whole part
                (state.0.has_audio, state.0.channels, state.0.sample_rate) = (true, Some(container_reading_number(&data[..2]) as u32), Some(container_reading_number(&data[8..10]) as u32).filter(|rate| *rate > 0));
            }
            // Other boxes - Purpose: Skipped
            _ => {}
        }
        // Advance - Purpose: Next box
        position = stop;
    }
    // Refuse stray bytes at the top of the file - Purpose: A cut can fall inside the next box header
    if depth == 0 && position != end { return Err("the file ends inside a box header".into()); }
    // Finished - Purpose: Range walked
    Ok(())
}

// Define a function called container_reading_mp4 with a reader and the file length - Purpose: Read an MP4 or QuickTime file
pub fn container_reading_mp4<R: Read + Seek>(reader: &mut R, length: u64) -> Result<ContainerFacts, String> {
    // Prepare the walk state - Purpose: Facts, current track kind, step count and whether the movie box was seen
    let mut state = (ContainerFacts::default(), [0u8; 4], 0u32, false);
    // Walk the file - Purpose: Every top-level box is checked against the length
    container_reading_boxes(reader, 0, length, 0, &mut state)?;
    // Require the movie box and a track - Purpose: Without them nothing can be played
    if !state.3 || !(state.0.has_video || state.0.has_audio) { return Err("no movie description with a track was found".into()); }
    // Return the facts - Purpose: Judged by the caller
    Ok(state.0)
}

// Define a function called container_reading_variable with a reader and a position - Purpose: Read a Matroska variable-length number, giving its raw value, value without marker and width
fn container_reading_variable<R: Read + Seek>(reader: &mut R, position: u64) -> Result<(u64, u64, u64), String> {
    // Read the first byte - Purpose: Its leading zeros give the width
    let first = container_reading_bytes(reader, position, 1)?[0];
    // Compute the width - Purpose: One to eight bytes
    let width = first.leading_zeros() as u64 + 1;
    // Reject an impossible width - Purpose: A zero first byte is damage
    if width > 8 { return Err("a bad element number".into()); }
    // Read the whole number - Purpose: Raw value keeps the marker bit
    let raw = container_reading_number(&container_reading_bytes(reader, position, width as usize)?);
    // Return both values - Purpose: Names keep the marker and sizes drop it
    Ok((raw, raw & ((1u64 << (7 * width)) - 1), width))
}

// Define a function called container_reading_float with bytes - Purpose: Read a four or eight byte decimal number
fn container_reading_float(bytes: &[u8]) -> f64 {
    // Match on the width - Purpose: Both widths are allowed
    match bytes.len() { 4 => f64::from(f32::from_bits(container_reading_number(bytes) as u32)), 8 => f64::from_bits(container_reading_number(bytes)), _ => 0.0 }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Default)]
// Define the structure called MatroskaState - Purpose: Values gathered during the walk
struct MatroskaState { facts: ContainerFacts, scale: u64, length: f64, track_type: u64, width: u32, height: u32, rate: f64, channels: u64, steps: u32, tracks_seen: bool }

// Define a function called container_reading_elements with a range - Purpose: Walk Matroska elements
fn container_reading_elements<R: Read + Seek>(reader: &mut R, start: u64, end: u64, depth: u8, state: &mut MatroskaState) -> Result<(), String> {
    // Set the position - Purpose: Begin at the range start
    let mut position = start;
    // Loop block: one element at a time - Purpose: Until the range ends
    while position < end {
        // Count the step - Purpose: Bound the work
        state.steps += 1;
        // Stop hostile files - Purpose: Bound the work
        if state.steps > STEP_LIMIT { return Err("too many elements".into()); }
        // Read the name - Purpose: Identifies the element
        let (name, _, name_width) = container_reading_variable(reader, position)?;
        // Read the size - Purpose: Length of the content
        let (_, size, size_width) = container_reading_variable(reader, position + name_width)?;
        // Locate the content - Purpose: After both numbers
        let payload = position + name_width + size_width;
        // Detect an unknown size - Purpose: All value bits set means it runs on
        let unknown = size == (1u64 << (7 * size_width)) - 1;
        // Conditional block: an unknown sized cluster after the tracks - Purpose: Sound and picture data need not be walked
        if name == 0x1F43_B675 && unknown && state.tracks_seen { break; }
        // Check the size - Purpose: An element past the end means the file was cut short
        if payload > end || (!unknown && size > end - payload) { return Err("an element runs past the end of the file".into()); }
        // Compute the end - Purpose: Unknown sizes run to the range end
        let stop = if unknown { end } else { payload + size };
        // Match on the name - Purpose: Read only what is needed
        match name {
            // Segment, information, tracks, picture and sound containers - Purpose: Descend, within a depth limit
            0x1853_8067 | 0x1549_A966 | 0x1654_AE6B | 0xE0 | 0xE1 if depth < 6 => { if name == 0x1654_AE6B { state.tracks_seen = true; } container_reading_elements(reader, payload, stop, depth + 1, state)?; }
            // One track - Purpose: Gather its values, then keep them by kind
            0xAE if depth < 6 => {
                // Reset the track values - Purpose: Defaults come from the format
                (state.track_type, state.width, state.height, state.rate, state.channels) = (0, 0, 0, 8000.0, 1);
                // Walk the track - Purpose: Fill the values
                container_reading_elements(reader, payload, stop, depth + 1, state)?;
                // Keep the first picture track - Purpose: Width and height
                if state.track_type == 1 && !state.facts.has_video { (state.facts.has_video, state.facts.width, state.facts.height) = (true, Some(state.width), Some(state.height)); }
                // Keep the first sound track - Purpose: Rate and channels
                if state.track_type == 2 && !state.facts.has_audio { (state.facts.has_audio, state.facts.sample_rate, state.facts.channels) = (true, Some(state.rate.round() as u32), Some(state.channels as u32)); }
            }
            // Numeric fields of at most eight bytes - Purpose: Read the values that matter
            0x2AD7B1 | 0x4489 | 0x83 | 0xB0 | 0xBA | 0xB5 | 0x9F if stop - payload <= 8 => {
                // Read the content - Purpose: A few bytes
                let data = container_reading_bytes(reader, payload, (stop - payload) as usize)?;
                // Store by name - Purpose: Each field has one home
                match name { 0x2AD7B1 => state.scale = container_reading_number(&data), 0x4489 => state.length = container_reading_float(&data), 0x83 => state.track_type = container_reading_number(&data), 0xB0 => state.width = container_reading_number(&data) as u32, 0xBA => state.height = container_reading_number(&data) as u32, 0xB5 => state.rate = container_reading_float(&data), _ => state.channels = container_reading_number(&data) }
            }
            // Other elements - Purpose: Skipped
            _ => {}
        }
        // Advance - Purpose: Next element
        position = stop;
    }
    // Finished - Purpose: Range walked
    Ok(())
}

// Define a function called container_reading_matroska with a reader and the file length - Purpose: Read a Matroska or WebM file
pub fn container_reading_matroska<R: Read + Seek>(reader: &mut R, length: u64) -> Result<ContainerFacts, String> {
    // Prepare the state - Purpose: The default time scale is one million nanoseconds
    let mut state = MatroskaState { scale: 1_000_000, ..MatroskaState::default() };
    // Walk the file - Purpose: Sizes are checked against the length
    container_reading_elements(reader, 0, length, 0, &mut state)?;
    // Require a track - Purpose: Without one nothing can be played
    if !(state.facts.has_video || state.facts.has_audio) { return Err("no track description was found".into()); }
    // Compute the length - Purpose: Scale is in nanoseconds
    if state.length > 0.0 && state.length.is_finite() { state.facts.duration = Some(state.length * state.scale as f64 / 1e9); }
    // Return the facts - Purpose: Judged by the caller
    Ok(state.facts)
}
