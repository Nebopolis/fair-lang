//! Integration tests for `fair-extra` bundled third-party world models.

use std::collections::BTreeSet;

use fair_extra::{EXTRA_VERSION, MODULES};

#[test]
fn extra_version_and_modules_invariants() {
    assert_eq!(EXTRA_VERSION, "0.1");
    assert_eq!(MODULES.len(), 4);

    let modules = MODULES;
    let names: Vec<&str> = modules.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, vec!["anthropic", "claude_code", "linux", "systemd"]);
    let unique: BTreeSet<&str> = names.iter().copied().collect();
    assert_eq!(unique.len(), MODULES.len());

    for (name, source) in MODULES {
        assert!(
            source.starts_with("# fair"),
            "module `{name}` must start with `# fair` header"
        );
        assert!(
            source.len() > 20,
            "module `{name}` must carry non-trivial world declarations"
        );
    }
}
