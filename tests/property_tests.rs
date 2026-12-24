// Import the parts that read untrusted bytes - Purpose: They must never stop unexpectedly
use media_dataset_verifier::{content_sniffing::content_sniffing_identify, container_reading::*, contract::contract_load};
// Import the property testing tools - Purpose: Many generated inputs
use proptest::prelude::*;
// Import a cursor - Purpose: Read from memory
use std::io::Cursor;

// Declare the properties - Purpose: Each runs on generated inputs
proptest! {
    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[test]
    // Test arbitrary bytes - Purpose: No reader panics
    fn readers_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..600)) {
        // Sniff - Purpose: Any input
        content_sniffing_identify(&bytes);
        // Walk as MP4 - Purpose: Any input
        let _ = container_reading_mp4(&mut Cursor::new(&bytes), bytes.len() as u64);
        // Walk as Matroska - Purpose: Any input
        let _ = container_reading_matroska(&mut Cursor::new(&bytes), bytes.len() as u64);
        // Load as a contract - Purpose: Any input
        let _ = contract_load("c.toml", &bytes);
    }

    // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
    #[test]
    // Test damaged real containers - Purpose: Deeper paths are reached
    fn damaged_containers_never_panic(changes in proptest::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..12), which in 0usize..2) {
        // Choose a real file - Purpose: One of each family
        let mut bytes = if which == 0 { include_bytes!("media/clip.mp4").to_vec() } else { include_bytes!("media/sound.mkv").to_vec() };
        // Change some bytes - Purpose: Random damage
        for (place, value) in changes { let at = place.index(bytes.len()); bytes[at] = value; }
        // Walk both ways - Purpose: No panic
        let _ = container_reading_mp4(&mut Cursor::new(&bytes), bytes.len() as u64);
        // Walk the other - Purpose: No panic
        let _ = container_reading_matroska(&mut Cursor::new(&bytes), bytes.len() as u64);
    }
}
