//! Format registry wiring: app is the only product crate that knows the
//! concrete format factories and injects the codec provider into them.

use tuckvyn_core::FormatCapabilities;
use tuckvyn_core::FormatId;

pub use tuckvyn_format::FormatRegistry;

/// Placeholder; filled in by the application engine implementation.
pub fn format_summary() -> Vec<(FormatId, FormatCapabilities)> {
    FormatRegistry::new().formats()
}
