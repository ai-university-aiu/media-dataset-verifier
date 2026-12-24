# Media Dataset Verifier

Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)

**Checks every image, audio and video file of a dataset folder against a contract you declare per kind of media and class folder, and reports bytes per class.**

It finds files that cannot be decoded, wrong sample rates, channel counts, sizes or durations, and name endings that do not match the content. It does not judge quality, find duplicates, or change files.

## Use

```sh
cargo build --release                      # local folders
cargo build --release --features cloud_storage   # adds gs://, s3://, abfss://

media_dataset_verifier init   --dataset ./clips --output contract.toml
media_dataset_verifier check  --dataset ./clips --contract contract.toml [--format json] [--full-decode]
media_dataset_verifier report --dataset ./clips --output summary.json
```

```toml
schema_version = "1"
unchecked_files = "fail"   # or "report"

[[rules]]
name = "speech"
modality = "audio"
folder = "speech"
sample_rates_hertz = [16000]
channel_counts = [1]
maximum_duration_seconds = 30

[[rules]]
name = "pictures"
modality = "image"
resolutions = ["224x224"]
```

The rule for a file is the one of its kind with the deepest folder that contains it.

| Exit code | Meaning |
| --- | --- |
| 0 | success |
| 1 | violations, or unchecked files |
| 2 | configuration or schema error |
| 3 | unreadable input |
| 4 | internal error |

Schemas are in `schemas/`, conformance cases in `conformance/cases/`.

## Formats

| Kind | Read | Full decode |
| --- | --- | --- |
| PNG, JPEG, GIF, BMP, TIFF, WebP | yes | yes (first frame) |
| WAV, FLAC, MP3, Ogg Vorbis, AIFF, M4A | yes | yes |
| Ogg Opus | yes | unchecked |
| MP4, MOV, MKV, WebM video | header only | unchecked |
| AVI, HEIC, AVIF, raw AAC | unchecked | unchecked |

A file that cannot be judged is reported as unchecked, never as passed.

## Limits

* An MP3 without an information tag can be cut short without being noticed.
* Damage inside video picture data is not found.
* Cloud objects are downloaded whole, one at a time, to a temporary file.

See `docs/5_Refinement_v2.txt` for the full list.

## Status and testing

Version 0.1.0. `cargo test`: 20 of 20 pass. `EMULATOR_TESTS=1 cargo test --all-features`: 22 of 22 pass. Tested on Linux only. Cloud paths were run against local emulators only, never a real cloud; Google Cloud writing is untested.

## Related tools

SemanticDog and check-media-integrity check that files open; MediaConch checks media against policies. This tool adds per class folder contracts across image, audio and video, the name ending check, and bytes per class. See `docs/1_Definition_v1.txt`.

## License

Apache-2.0. The sound decoder library Symphonia is under the Mozilla Public License 2.0.
