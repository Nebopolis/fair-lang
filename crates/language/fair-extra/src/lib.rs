//! Built-in third-party world models (`extra.claude_code`, `extra.anthropic`,
//! `extra.linux`, `extra.systemd`), provided as-is and versioned independently
//! of `fair-std` and the `.fair` language version.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

use fair_base::Name;

/// Independent version of the built-in `fair-extra` world-model package.
///
/// Evolves faster than `fair-std`; third-party system models are provided as-is
/// and grounded against real systems via probe targets.
pub const EXTRA_VERSION: &str = "0.1";

/// Every built-in `extra.*` world-model module, by its module name and `.fair` source.
pub const MODULES: [(Name, &str); 4] = [
    (
        fair_base::fixed!(Name, "anthropic"),
        include_str!("../extra/anthropic.fair"),
    ),
    (
        fair_base::fixed!(Name, "claude_code"),
        include_str!("../extra/claude_code.fair"),
    ),
    (
        fair_base::fixed!(Name, "linux"),
        include_str!("../extra/linux.fair"),
    ),
    (
        fair_base::fixed!(Name, "systemd"),
        include_str!("../extra/systemd.fair"),
    ),
];
