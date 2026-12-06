//! Says whether the repository's README and guides are next to the crate. Their code blocks run
//! as doctests when they are; a packaged crate ships without them, as Cargo can't include a file
//! from outside the crate.

use std::path::Path;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(user_docs)");

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let guides = [
        "README.md",
        "docs/index.md",
        "docs/getting-started.md",
        "docs/migrating-from-php.md",
    ];
    for guide in guides {
        println!("cargo::rerun-if-changed={}", root.join(guide).display());
    }
    if guides.iter().all(|guide| root.join(guide).is_file()) {
        println!("cargo::rustc-cfg=user_docs");
    }
}
