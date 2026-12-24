// Define the constant called KNOWN_CONTENT_TYPES - Purpose: Every content type a rule may name
pub const KNOWN_CONTENT_TYPES: [&str; 19] = ["png", "jpeg", "gif", "bmp", "tiff", "webp", "wav", "flac", "mp3", "ogg", "aiff", "mp4", "quicktime", "matroska", "webm", "avi", "heic", "avif", "aac"];

// Define a function called content_sniffing_identify with the first bytes - Purpose: Name the content without trusting the file name
pub fn content_sniffing_identify(head: &[u8]) -> Option<&'static str> {
    // Define a closure called at - Purpose: Test for a marker at a position without running off the end
    let at = |start: usize, marker: &[u8]| head.get(start..start + marker.len()) == Some(marker);
    // Conditional block: picture markers - Purpose: Fixed signatures
    if at(0, b"\x89PNG\r\n\x1a\n") { return Some("png"); }
    // Test for JPEG - Purpose: Start of image marker
    if at(0, b"\xff\xd8\xff") { return Some("jpeg"); }
    // Test for GIF - Purpose: Both versions share this start
    if at(0, b"GIF87a") || at(0, b"GIF89a") { return Some("gif"); }
    // Test for TIFF - Purpose: Both byte orders
    if at(0, b"II*\0") || at(0, b"MM\0*") { return Some("tiff"); }
    // Test for BMP - Purpose: Two letters followed by four reserved zero bytes
    if at(0, b"BM") && at(6, b"\0\0\0\0") { return Some("bmp"); }
    // Conditional block: RIFF family - Purpose: The form name decides
    if at(0, b"RIFF") { return if at(8, b"WEBP") { Some("webp") } else if at(8, b"WAVE") { Some("wav") } else if at(8, b"AVI ") { Some("avi") } else { None }; }
    // Test for FLAC - Purpose: Stream marker
    if at(0, b"fLaC") { return Some("flac"); }
    // Test for Ogg - Purpose: Page marker
    if at(0, b"OggS") { return Some("ogg"); }
    // Test for AIFF - Purpose: Both forms
    if at(0, b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")) { return Some("aiff"); }
    // Conditional block: Matroska family - Purpose: The document type text separates WebM
    if at(0, b"\x1a\x45\xdf\xa3") { return Some(if head.windows(4).any(|window| window == b"webm") { "webm" } else { "matroska" }); }
    // Conditional block: ISO base media family - Purpose: The brand separates pictures, QuickTime and MP4
    if at(4, b"ftyp") { return Some(if at(8, b"qt  ") { "quicktime" } else if at(8, b"avif") || at(8, b"avis") { "avif" } else if at(8, b"heic") || at(8, b"heix") || at(8, b"mif1") { "heic" } else { "mp4" }); }
    // Test for old QuickTime - Purpose: Files without a brand box start with one of these boxes
    if at(4, b"moov") || at(4, b"mdat") || at(4, b"wide") { return Some("quicktime"); }
    // Test for an MP3 tag - Purpose: Tag before the first frame
    if at(0, b"ID3") { return Some("mp3"); }
    // Conditional block: a bare frame start - Purpose: Raw AAC and MP3 share the synchronization bits and differ in the layer bits
    if head.len() > 2 && head[0] == 0xff && head[1] & 0xe0 == 0xe0 { return if head[1] & 0xf6 == 0xf0 { Some("aac") } else if head[1] & 0x06 != 0 && head[2] & 0xf0 != 0xf0 { Some("mp3") } else { None }; }
    // Nothing matched - Purpose: Unknown content
    None
}

// Define a function called content_sniffing_allowed_types with a lowercase name ending - Purpose: Say which contents a name ending honestly describes
pub fn content_sniffing_allowed_types(extension: &str) -> &'static [&'static str] {
    // Match on the ending - Purpose: An empty answer means it is not a media ending
    match extension {
        // Picture endings - Purpose: One content each
        "png" => &["png"], "jpg" | "jpeg" => &["jpeg"], "gif" => &["gif"], "bmp" => &["bmp"], "tif" | "tiff" => &["tiff"], "webp" => &["webp"], "heic" | "heif" => &["heic"], "avif" => &["avif"],
        // Sound endings - Purpose: MP4 audio uses the MP4 content type
        "wav" => &["wav"], "flac" => &["flac"], "mp3" => &["mp3"], "ogg" | "oga" | "opus" => &["ogg"], "aif" | "aiff" | "aifc" => &["aiff"], "aac" => &["aac"], "m4a" => &["mp4"],
        // Video endings - Purpose: QuickTime files may carry an MP4 brand
        "mp4" | "m4v" => &["mp4"], "mov" => &["quicktime", "mp4"], "mkv" | "mka" => &["matroska"], "webm" => &["webm"], "avi" => &["avi"],
        // Everything else - Purpose: Not media
        _ => &[],
    }
}
