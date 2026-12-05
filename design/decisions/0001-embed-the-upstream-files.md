# 0001: Embed the upstream files and decode them like PHP

Date: 2026-12-05. Status: accepted.

## Context

PHP reads the country records, translations, divisions, flags and outlines from
`resources/` on every call. A Rust package can't rely on files next to the binary, and the
package has no configuration of its own to point at a data directory.

The package keeps three separate country lists that disagree for five countries (`aq`, `lb`, `mv`,
`nl`, `sg`): the short list, the long list and each country's own file. `where()` reads the long
list, `country()` reads the country's file.

## Decision

Every upstream file is embedded at compile time as raw text, byte for byte, in one gzip bundle per
resource folder, keyed by the ISO 3166-1 alpha-2 code. The port decodes the JSON itself, with
serde, the way PHP's `json_decode` does. The three lists stay three lists.

`scripts/embed-data` rebuilds the bundles from the pinned release, so nothing is transformed by
hand. A test compares the digest of every embedded file with a digest PHP recorded.

## Consequences

- No file-system access at run time, and no path for a caller's input to reach: a code is looked
  up, never concatenated into a path (PHP reads other files for a code with `..`).
- Flags and outlines are returned exactly as PHP returns them.
- serde_json's default recursion limit of 128 is below PHP's 512: a future upstream file nested
  deeper than 128 levels would fail to decode here. The current data nests at most about ten.
- The bundles add about 4.4 MB compressed to the crate; each resource folder except the country
  records is a Cargo feature.
