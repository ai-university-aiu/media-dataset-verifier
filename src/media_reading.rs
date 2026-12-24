// Import the container readers - Purpose: Video and MP4 files
use crate::container_reading::{container_reading_matroska, container_reading_mp4};
// Import the shared types - Purpose: Probes and the boundary
use crate::types::*;
// Import the picture decoder - Purpose: Headers and pixels
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits};
// Import file handling - Purpose: Open and read
use std::{fs::File, io::{BufReader, Read, Seek, SeekFrom}, path::Path};
// Import the sound library parts - Purpose: Headers and packets
use symphonia::core::{codecs::DecoderOptions, errors::Error as SoundError, formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint};

// Define the constant called DECODE_MEMORY_LIMIT - Purpose: A picture cannot claim unlimited memory
const DECODE_MEMORY_LIMIT: u64 = 512 * 1024 * 1024;

// Define the structure called RealProber - Purpose: The prober that reads real files
pub struct RealProber;

// Implement the prober boundary - Purpose: The core calls this
impl MediaProber for RealProber {
    // Define a function called types_probe - Purpose: Choose a reader by content type and survive its failures
    fn types_probe(&self, path: &Path, content_type: &str, full_decode: bool) -> Probe {
        // Run the reader - Purpose: A decoder that stops unexpectedly is damage, not a crash
        std::panic::catch_unwind(|| media_reading_dispatch(path, content_type, full_decode)).unwrap_or_else(|_| media_reading_failure(media_reading_modality(content_type), ProbeOutcome::Damaged("the decoder stopped on this data".into())))
    }
}

// Define a function called media_reading_modality with a content type - Purpose: The kind of media before a file has been read
pub fn media_reading_modality(content_type: &str) -> Modality {
    // Match on the type - Purpose: Containers count as video until their tracks say otherwise
    match content_type { "png" | "jpeg" | "gif" | "bmp" | "tiff" | "webp" | "heic" | "avif" => Modality::Image, "wav" | "flac" | "mp3" | "ogg" | "aiff" | "aac" => Modality::Audio, _ => Modality::Video }
}

// Define a function called media_reading_failure with a kind and an outcome - Purpose: A probe with no values
fn media_reading_failure(modality: Modality, outcome: ProbeOutcome) -> Probe { Probe { modality, measured: Measured::default(), outcome } }

// Define a function called media_reading_dispatch - Purpose: Send each content type to its reader
fn media_reading_dispatch(path: &Path, content_type: &str, full_decode: bool) -> Probe {
    // Match on the type - Purpose: Types without a reader are never passed
    match content_type {
        // Pictures - Purpose: Picture decoder
        "png" => media_reading_picture(path, ImageFormat::Png, full_decode), "jpeg" => media_reading_picture(path, ImageFormat::Jpeg, full_decode), "gif" => media_reading_picture(path, ImageFormat::Gif, full_decode),
        // More pictures - Purpose: Same reader
        "bmp" => media_reading_picture(path, ImageFormat::Bmp, full_decode), "tiff" => media_reading_picture(path, ImageFormat::Tiff, full_decode), "webp" => media_reading_picture(path, ImageFormat::WebP, full_decode),
        // Sound - Purpose: Sound library
        "wav" | "flac" | "mp3" | "ogg" | "aiff" => media_reading_sound(path, content_type, full_decode),
        // Containers - Purpose: Own readers
        "mp4" | "quicktime" | "matroska" | "webm" => media_reading_container(path, content_type, full_decode),
        // Everything else - Purpose: Honest about missing readers
        _ => media_reading_failure(media_reading_modality(content_type), ProbeOutcome::Unsupported(format!("there is no reader for {content_type}"))),
    }
}

// Define a function called media_reading_picture - Purpose: Read size and color channels, and every pixel when asked
fn media_reading_picture(path: &Path, format: ImageFormat, full_decode: bool) -> Probe {
    // Define a closure called fail - Purpose: Turn a decoder error into the honest outcome
    let fail = |error: ImageError| media_reading_failure(Modality::Image, match error { ImageError::Unsupported(_) | ImageError::Limits(_) => ProbeOutcome::Unsupported(format!("the picture cannot be judged: {error}")), _ => ProbeOutcome::Damaged(error.to_string()) });
    // Open the file - Purpose: The format was already identified
    let mut reader = match ImageReader::open(path) { Ok(reader) => reader, Err(error) => return fail(ImageError::IoError(error)) };
    // Fix the format - Purpose: The name ending is not trusted
    reader.set_format(format);
    // Set the memory limit - Purpose: Bound hostile files
    let mut limits = Limits::default();
    // Apply the number - Purpose: Bound hostile files
    limits.max_alloc = Some(DECODE_MEMORY_LIMIT);
    // Attach the limits - Purpose: Used by the decoder
    reader.limits(limits);
    // Read the header - Purpose: Size and color type
    let decoder = match reader.into_decoder() { Ok(decoder) => decoder, Err(error) => return fail(error) };
    // Gather the values - Purpose: From the header
    let ((width, height), channels) = (decoder.dimensions(), decoder.color_type().channel_count());
    // Build the probe - Purpose: Values are kept even when the pixels are damaged
    let mut probe = Probe { modality: Modality::Image, measured: Measured { width_pixels: Some(width), height_pixels: Some(height), channel_count: Some(u32::from(channels)), ..Measured::default() }, outcome: ProbeOutcome::Read };
    // Conditional block: full decode - Purpose: Find damage behind a valid header
    if full_decode {
        // Refuse huge pictures - Purpose: The pixel buffer must fit the limit
        if decoder.total_bytes() > DECODE_MEMORY_LIMIT { probe.outcome = ProbeOutcome::Unsupported("the picture is too large to decode fully".into()); }
        // Decode every pixel - Purpose: The first frame of an animation
        else if let Err(error) = DynamicImage::from_decoder(decoder) { probe.outcome = fail(error).outcome; }
        // Check the closing marker of JPEG - Purpose: The decoder fills in missing data without complaint
        else if !media_reading_has_end_marker(path, format) { probe.outcome = ProbeOutcome::Damaged("the closing marker of the picture is missing".into()); }
    }
    // Return the probe - Purpose: Done
    probe
}

// Define a function called media_reading_tail with a path and a count - Purpose: Read the last bytes of a file
fn media_reading_tail(path: &Path, count: u64) -> Vec<u8> {
    // Prepare the buffer - Purpose: Holds the tail
    let mut tail = Vec::new();
    // Read the last part - Purpose: A failed read leaves the buffer short and the check fails
    let _ = File::open(path).and_then(|mut file| { let length = file.metadata()?.len(); file.seek(SeekFrom::Start(length.saturating_sub(count)))?; file.take(count).read_to_end(&mut tail) });
    // Return it - Purpose: Searched by the caller
    tail
}

// Define a function called media_reading_has_end_marker with a path and a format - Purpose: Decoders may fill in a missing end without complaint
fn media_reading_has_end_marker(path: &Path, format: ImageFormat) -> bool {
    // Read the tail - Purpose: Some writers add a few bytes after the marker
    let tail = media_reading_tail(path, 4096);
    // Match on the format - Purpose: Three formats close with a fixed marker
    match format { ImageFormat::Jpeg => tail.windows(2).any(|pair| pair == [0xff, 0xd9]), ImageFormat::Png => tail.windows(8).any(|part| part == b"IEND\xae\x42\x60\x82"), ImageFormat::Gif => tail.iter().rev().find(|byte| **byte != 0) == Some(&0x3b), _ => true }
}

// Define a function called media_reading_ogg_complete with a path - Purpose: The last page must be whole and marked as the end of its stream
fn media_reading_ogg_complete(path: &Path) -> bool {
    // Read the tail - Purpose: A page is at most 65,307 bytes
    let tail = media_reading_tail(path, 70_000);
    // Loop block: candidate page starts from the end - Purpose: The marker text may also occur inside data
    (0..tail.len().saturating_sub(26)).rev().filter(|start| &tail[*start..*start + 4] == b"OggS").any(|start| {
        // Read the segment count - Purpose: The page header lists its segment lengths
        let count = usize::from(tail[start + 26]);
        // Check the end flag and that the page ends exactly at the file end - Purpose: A cut page fails one of these
        tail.get(start + 27..start + 27 + count).is_some_and(|table| tail[start + 5] & 0x04 != 0 && start + 27 + count + table.iter().map(|length| usize::from(*length)).sum::<usize>() == tail.len())
    })
}

// Define a function called media_reading_mp3_complete with a path - Purpose: Compare the length that an MP3 information tag declares with the file
fn media_reading_mp3_complete(path: &Path) -> bool {
    // Open the file and read its first ten bytes - Purpose: A leading identification tag is skipped
    let mut start = [0u8; 10];
    // Read them with the length - Purpose: An unreadable file is left to the decoder to report
    let Ok((mut file, length)) = File::open(path).and_then(|mut file| { let length = file.metadata()?.len(); file.read_exact(&mut start)?; Ok((file, length)) }) else { return true };
    // Compute where the first frame begins - Purpose: The tag size uses seven bits per byte
    let frame = if start.starts_with(b"ID3") { 10 + start[6..10].iter().fold(0u64, |total, byte| (total << 7) | u64::from(byte & 0x7f)) + if start[5] & 0x10 != 0 { 10 } else { 0 } } else { 0 };
    // Read the start of that frame - Purpose: The information tag sits within it
    let mut head = Vec::new();
    // Take a small piece - Purpose: Bounded
    if file.seek(SeekFrom::Start(frame)).and_then(|_| file.take(64).read_to_end(&mut head)).is_err() { return true; }
    // Find the tag - Purpose: Without one the length cannot be known
    let Some(tag) = head.windows(4).position(|part| part == b"Xing" || part == b"Info") else { return true };
    // Read the flags - Purpose: They say which fields follow
    let Some(flags) = head.get(tag + 7).copied() else { return true };
    // Locate the byte count - Purpose: It follows the frame count when that is present
    let offset = tag + 8 + if flags & 1 != 0 { 4 } else { 0 };
    // Compare when a byte count is present - Purpose: A file shorter than declared was cut
    match head.get(offset..offset + 4) { Some(bytes) if flags & 2 != 0 => frame + u64::from(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])) <= length, _ => true }
}

// Define a function called media_reading_sound - Purpose: Read rate, channels and length, and every packet when asked
fn media_reading_sound(path: &Path, content_type: &str, full_decode: bool) -> Probe {
    // Define a closure called damaged - Purpose: Shared failure shape
    let damaged = |reason: String| media_reading_failure(Modality::Audio, ProbeOutcome::Damaged(reason));
    // Check declared chunk sizes of the chunked forms - Purpose: A file cut short is caught from its headers
    if matches!(content_type, "wav" | "aiff") && !media_reading_chunks_fit(path, content_type == "wav") { return damaged("a declared chunk runs past the end of the file".into()); }
    // Check the declared length of MP3 - Purpose: A file cut short is caught from its information tag
    if content_type == "mp3" && !media_reading_mp3_complete(path) { return damaged("the file is shorter than its information tag declares".into()); }
    // Open the file - Purpose: Stream it
    let file = match File::open(path) { Ok(file) => file, Err(error) => return damaged(error.to_string()) };
    // Wrap it - Purpose: The library reads from a stream
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    // Read the header - Purpose: Find the container and tracks
    let mut format = match symphonia::default::get_probe().format(&Hint::new(), stream, &FormatOptions::default(), &MetadataOptions::default()) { Ok(probed) => probed.format, Err(error) => return damaged(error.to_string()) };
    // Take the first track - Purpose: Its parameters describe the sound
    let Some(track) = format.default_track() else { return damaged("no sound track".into()) };
    // Copy what is needed - Purpose: The reader is used again below
    let (identifier, parameters) = (track.id, track.codec_params.clone());
    // Gather rate and frame count - Purpose: A frame is one measurement for every channel
    let (rate, frames) = (parameters.sample_rate, parameters.n_frames);
    // Compute the duration - Purpose: Frames divided by rate
    let duration = rate.zip(frames).filter(|(rate, _)| *rate > 0).map(|(rate, frames)| frames as f64 / f64::from(rate));
    // Build the probe - Purpose: Values from the header
    let mut probe = Probe { modality: Modality::Audio, measured: Measured { sample_rate_hertz: rate, channel_count: parameters.channels.map(|channels| channels.count() as u32), duration_seconds: duration, ..Measured::default() }, outcome: ProbeOutcome::Read };
    // Return early without full decode - Purpose: Headers only by default
    if !full_decode { return probe; }
    // Make a decoder - Purpose: Not every codec has one
    let mut decoder = match symphonia::default::get_codecs().make(&parameters, &DecoderOptions::default()) { Ok(decoder) => decoder, Err(_) => { probe.outcome = ProbeOutcome::Unsupported("there is no decoder for this sound coding".into()); return probe; } };
    // Count decoded frames - Purpose: Compare with the declared number
    let mut decoded = 0u64;
    // Loop block: every packet - Purpose: Until the stream ends
    loop {
        // Read the next packet - Purpose: An end of file finishes the loop
        let packet = match format.next_packet() { Ok(packet) => packet, Err(SoundError::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => break, Err(error) => { probe.outcome = ProbeOutcome::Damaged(error.to_string()); return probe; } };
        // Skip other tracks - Purpose: Only the first is judged
        if packet.track_id() != identifier { continue; }
        // Decode the packet - Purpose: Bad data is damage
        match decoder.decode(&packet) { Ok(buffer) => decoded += buffer.frames() as u64, Err(error) => { probe.outcome = ProbeOutcome::Damaged(error.to_string()); return probe; } }
    }
    // Check the count for formats that declare it exactly - Purpose: Catch files cut short
    if let Some(declared) = frames.filter(|declared| content_type == "flac" && decoded < *declared) { probe.outcome = ProbeOutcome::Damaged(format!("only {decoded} of {declared} declared frames could be decoded")); }
    // Check the closing page of Ogg - Purpose: A stream cut between packets decodes without complaint
    if content_type == "ogg" && !media_reading_ogg_complete(path) { probe.outcome = ProbeOutcome::Damaged("the last page of the stream is missing or cut".into()); }
    // Return the probe - Purpose: Done
    probe
}

// Define a function called media_reading_container - Purpose: Read MP4, QuickTime, Matroska and WebM headers
fn media_reading_container(path: &Path, content_type: &str, full_decode: bool) -> Probe {
    // Read the facts - Purpose: Choose the walker by family
    let facts = File::open(path).map_err(|error| error.to_string()).and_then(|file| {
        // Find the length - Purpose: Sizes are checked against it
        let length = file.metadata().map_err(|error| error.to_string())?.len();
        // Buffer the reads - Purpose: Many small pieces
        let mut reader = BufReader::new(file);
        // Walk the file - Purpose: Family decides
        if content_type == "mp4" || content_type == "quicktime" { container_reading_mp4(&mut reader, length) } else { container_reading_matroska(&mut reader, length) }
    });
    // Unwrap or report damage - Purpose: A walk that fails is damage
    let facts = match facts { Ok(facts) => facts, Err(reason) => return media_reading_failure(Modality::Video, ProbeOutcome::Damaged(reason)) };
    // Decide the kind - Purpose: No picture track means sound
    let modality = if facts.has_video { Modality::Video } else { Modality::Audio };
    // Gather the values - Purpose: Sound values belong to sound files only
    let measured = if facts.has_video { Measured { width_pixels: facts.width, height_pixels: facts.height, duration_seconds: facts.duration, ..Measured::default() } } else { Measured { sample_rate_hertz: facts.sample_rate, channel_count: facts.channels, duration_seconds: facts.duration, ..Measured::default() } };
    // Return without full decode - Purpose: Headers only by default
    if !full_decode { return Probe { modality, measured, outcome: ProbeOutcome::Read }; }
    // Use the sound decoder for MP4 sound - Purpose: It can decode this family
    if modality == Modality::Audio && content_type == "mp4" { let sound = media_reading_sound(path, content_type, true); return Probe { modality, measured, outcome: sound.outcome }; }
    // Otherwise say so - Purpose: Never pass an undone decode
    Probe { modality, measured, outcome: ProbeOutcome::Unsupported("a full decode of this file is not available".into()) }
}

// Define a function called media_reading_chunks_fit with a path and a byte order - Purpose: Check that every WAV or AIFF chunk lies inside the file
fn media_reading_chunks_fit(path: &Path, little_endian: bool) -> bool {
    // Open the file and find its length - Purpose: An unreadable file is left to the decoder to report
    let Ok((mut file, length)) = File::open(path).and_then(|file| file.metadata().map(|data| (file, data.len()))) else { return true };
    // Start after the twelve byte file header - Purpose: First chunk
    let (mut position, mut header) = (12u64, [0u8; 8]);
    // Loop block: each chunk - Purpose: Bounded by the file length and a count
    for _ in 0..100_000 {
        // Stop at the end - Purpose: Fewer than eight bytes left is padding
        if position + 8 > length { return true; }
        // Read the chunk header - Purpose: Name then size
        if file.seek(SeekFrom::Start(position)).and_then(|_| file.read_exact(&mut header)).is_err() { return false; }
        // Decode the size - Purpose: WAV and AIFF use opposite byte orders
        let bytes = [header[4], header[5], header[6], header[7]];
        // Pick the order - Purpose: By family
        let size = if little_endian { u32::from_le_bytes(bytes) } else { u32::from_be_bytes(bytes) };
        // Accept an open size - Purpose: Streaming writers use all ones for unknown
        if size == u32::MAX { return true; }
        // Refuse a chunk past the end - Purpose: Damage
        if position + 8 + u64::from(size) > length { return false; }
        // Advance with padding - Purpose: Chunks start on even positions
        position += 8 + u64::from(size) + u64::from(size % 2);
    }
    // Too many chunks - Purpose: Not a sensible file
    false
}
