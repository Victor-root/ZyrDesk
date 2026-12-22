//! Types and constants shared by the ZyrDesk components.

pub mod clipboard;
pub mod fact;
pub mod fields;
pub mod files;
pub mod fingerprint;
pub mod journal;
pub mod log;
pub mod machine;
pub mod net;
pub mod paths;
pub mod random;
pub mod rights;
pub mod session;
pub mod sifting;

/// Product version, the same for every binary in the workspace: the
/// package's, whose last part is the release's number in a published
/// build.
pub const PRODUCT_VERSION: &str = env!("ZYR_VERSION");

/// Whether this build was published, rather than made by hand from the
/// sources: only a published one can be told from a newer one.
pub const PUBLISHED: bool = matches!(env!("ZYR_PUBLISHED").as_bytes(), b"yes");

/// The code this binary was built from: commit and date.
///
/// Stamped in at build time. Every component opens its log with it, so a
/// fault is always read against the build that produced it rather than
/// against what anyone believes is installed.
pub const BUILD: &str = env!("ZYR_BUILD");

/// One line naming the product and the build behind it.
pub fn version_line() -> String {
    format!("ZyrDesk {PRODUCT_VERSION} ({BUILD})")
}
