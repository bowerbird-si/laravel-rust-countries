//! Says whether the repository's README and guides are next to the crate. Their code blocks run
//! as doctests when they are; a packaged crate ships without them, as Cargo can't include a file
//! from outside the crate.

use std::path::Path;

/// The guides, relative to the crate.
const GUIDES: [&str; 4] = [
    "../../README.md",
    "../../docs/index.md",
    "../../docs/getting-started.md",
    "../../docs/migrating-from-php.md",
];

fn main() {
    println!("cargo::rustc-check-cfg=cfg(user_docs)");

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    if GUIDES.iter().all(|guide| root.join(guide).is_file()) {
        // Watched only where they are: a path that doesn't exist would rerun the script always.
        for guide in GUIDES {
            println!("cargo::rerun-if-changed={guide}");
        }
        println!("cargo::rustc-cfg=user_docs");
    }
}
