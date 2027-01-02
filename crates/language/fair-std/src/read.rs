//! Std as fair-lang reads it: every module's text, the core types' and the
//! library's, laid out here once, read through the core's entries with
//! std's natives.

use std::fmt;
use std::sync::Arc;

use fair_base::{DeclaredCode, Name};
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::library::claims_of;
use fair_names::language::OwnEnum as _;
use fair_names::standard::{ImportedProject, StdError, StdFiles};
use fair_sema::model::StdModel;
use fair_syntax::{Language, Parsed};

use crate::deliver::{DeliverModule, MODULE};
use crate::natives::{NativeFn, StdNatives};
use crate::wire::WireCase;

/// The core module, by its name and its text.
const CORE: (Name, &str) = (
    fair_base::fixed!(Name, "core"),
    include_str!("../std/core.fair"),
);

/// The core types' other modules, each by its name and its text, in name
/// order.
const CORE_TYPES: [(Name, &str); 4] = [
    (
        fair_base::fixed!(Name, "num"),
        include_str!("../std/num.fair"),
    ),
    (
        fair_base::fixed!(Name, "paths"),
        include_str!("../std/paths.fair"),
    ),
    (
        fair_base::fixed!(Name, "sets"),
        include_str!("../std/sets.fair"),
    ),
    (
        fair_base::fixed!(Name, "strings"),
        include_str!("../std/strings.fair"),
    ),
];

/// The library's modules, each by its name and its text, in name order.
const LIBRARY: [(Name, &str); 26] = [
    (
        fair_base::fixed!(Name, "cli"),
        include_str!("../std/cli.fair"),
    ),
    (
        fair_base::fixed!(Name, "clock"),
        include_str!("../std/clock.fair"),
    ),
    (
        fair_base::fixed!(Name, "copies"),
        include_str!("../std/copies.fair"),
    ),
    (
        fair_base::fixed!(Name, "cost"),
        include_str!("../std/cost.fair"),
    ),
    (
        fair_base::fixed!(Name, "digest"),
        include_str!("../std/digest.fair"),
    ),
    (
        fair_base::fixed!(Name, "formats"),
        include_str!("../std/formats.fair"),
    ),
    (
        fair_base::fixed!(Name, "git"),
        include_str!("../std/git.fair"),
    ),
    (
        fair_base::fixed!(Name, "graph"),
        include_str!("../std/graph.fair"),
    ),
    (
        fair_base::fixed!(Name, "http"),
        include_str!("../std/http.fair"),
    ),
    (
        fair_base::fixed!(Name, "infra"),
        include_str!("../std/infra.fair"),
    ),
    (
        fair_base::fixed!(Name, "latch"),
        include_str!("../std/latch.fair"),
    ),
    (
        fair_base::fixed!(Name, "load"),
        include_str!("../std/load.fair"),
    ),
    (
        fair_base::fixed!(Name, "lock"),
        include_str!("../std/lock.fair"),
    ),
    (
        fair_base::fixed!(Name, "markdown"),
        include_str!("../std/markdown.fair"),
    ),
    (
        fair_base::fixed!(Name, "model"),
        include_str!("../std/model.fair"),
    ),
    (
        fair_base::fixed!(Name, "observed"),
        include_str!("../std/observed.fair"),
    ),
    (
        fair_base::fixed!(Name, "process"),
        include_str!("../std/process.fair"),
    ),
    (
        fair_base::fixed!(Name, "proto"),
        include_str!("../std/proto.fair"),
    ),
    (
        fair_base::fixed!(Name, "secret"),
        include_str!("../std/secret.fair"),
    ),
    (
        fair_base::fixed!(Name, "slot"),
        include_str!("../std/slot.fair"),
    ),
    (
        fair_base::fixed!(Name, "store"),
        include_str!("../std/store.fair"),
    ),
    (
        fair_base::fixed!(Name, "tables"),
        include_str!("../std/tables.fair"),
    ),
    (
        fair_base::fixed!(Name, "uris"),
        include_str!("../std/uris.fair"),
    ),
    (
        fair_base::fixed!(Name, "view"),
        include_str!("../std/view.fair"),
    ),
    (
        fair_base::fixed!(Name, "wire"),
        include_str!("../std/wire.fair"),
    ),
    (
        fair_base::fixed!(Name, "world"),
        include_str!("../std/world.fair"),
    ),
];

/// The core types' modules as std lays them out.
pub(crate) fn core() -> impl Iterator<Item = (Name, String)> {
    let (name, text) = &CORE;
    let core = (name.clone(), (*text).to_owned());
    let others = CORE_TYPES
        .into_iter()
        .map(|(name, text)| (name, text.to_owned()));
    std::iter::once(core).chain(others)
}

/// Std's finished model paired with its interpreted natives: the one ground
/// every design is read over.
struct StdRead {
    ground: Arc<StdModel<NativeFn>>,
    interpreted: Interpreted,
}

/// A design read and interpreted over std.
#[derive(Debug)]
pub struct Designed {
    /// The design interpreted over std with its natives.
    pub interpreted: Interpreted,
}

/// Std: every module's text, read once through the core's entries, with
/// its natives.
#[derive(Clone)]
pub struct Std {
    /// Std's model and interpretation, which every design is read over, shared
    /// by each clone of std.
    read: Arc<StdRead>,
    files: StdFiles,
}

impl fmt::Debug for Std {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Std")
    }
}

impl Std {
    /// Lays out std's modules under `std/`, with `WireCase::declaration()`
    /// added to the text of `wire`, and `deliver`'s text as the bare module,
    /// and reads them with std's natives.
    ///
    /// # Errors
    /// Std does not read and declare clean, or lacks a declaration the core
    /// or the natives read by role.
    pub fn read(language: &Arc<Language>, deliver: DeliverModule) -> Result<Std, StdError> {
        Self::read_with_imports(language, deliver, &[])
    }

    /// Lays out std's modules plus each project of `imports`, mounted under `extra.<name>`.
    ///
    /// # Errors
    /// Std or an imported project does not read and declare clean, a project takes a mounted name, or std lacks a required role.
    pub fn read_with_imports(
        language: &Arc<Language>,
        deliver: DeliverModule,
        imports: &[ImportedProject],
    ) -> Result<Std, StdError> {
        let mut files = Self::build_files(Some(deliver), |_, text| text)?;
        for project in imports {
            files.import(project.clone())?;
        }
        Self::read_files(language, files)
    }

    /// Lays out std's default modules under `std/`, with `deliver` as the bare
    /// module (or an empty bare module where `None`), transforming each
    /// module's text through `edit`.
    pub(crate) fn build_files(
        deliver: Option<DeliverModule>,
        edit: impl Fn(&Name, String) -> String,
    ) -> Result<StdFiles, StdError> {
        let mut files = StdFiles::new(MODULE);
        for (name, text) in core() {
            let text = edit(&name, text);
            files.module(name, text)?;
        }
        for (name, text) in &LIBRARY {
            let text = if name.as_str() == "wire" {
                format!("{text}{}", WireCase::declaration())
            } else {
                (*text).to_owned()
            };
            let text = edit(name, text);
            files.module(name.clone(), text)?;
        }
        for (name, text) in &fair_extra::MODULES {
            let text = edit(name, (*text).to_owned());
            files.extra_module(name.clone(), text)?;
        }
        let bare = deliver.map_or_else(|| "# fair\n".to_owned(), DeliverModule::text);
        let deliver_text = edit(&MODULE, bare);
        files.module(MODULE, deliver_text)?;
        Ok(files)
    }

    /// Reads std from an explicit `files` layout with std's natives.
    pub(crate) fn read_files(language: &Arc<Language>, files: StdFiles) -> Result<Std, StdError> {
        let ground = Arc::new(fair_elab::std(language, &files, claims_of::<StdNatives>())?);
        let interpreted = Interpreted::std(&ground, StdNatives)?;
        let read = Arc::new(StdRead {
            ground,
            interpreted,
        });
        Ok(Std { read, files })
    }

    /// Std's model interpreted with its natives, which std's own text is
    /// checked in.
    #[must_use]
    pub fn interpreted(&self) -> &Interpreted {
        &self.read.interpreted
    }

    /// A design's files, `parsed`, modelled over this std and interpreted
    /// with its natives. `codes` are the finding codes an `accept` line may name.
    #[must_use]
    pub fn design(&self, codes: &[&'static DeclaredCode], parsed: Parsed) -> Designed {
        let built = fair_elab::design(&self.read.ground, codes, parsed);
        Designed {
            interpreted: Interpreted::bare(built.model, &self.read.interpreted),
        }
    }

    /// Each module of std by its name and text: every module but the bare
    /// one in name order, the language's own among them, then the bare one.
    pub fn modules(&self) -> impl Iterator<Item = (&Name, &str)> {
        self.files.in_name_order()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn std_does_not_read_over_a_deliver_module_without_deliver_reach() {
        let language = Arc::new(Language::new());
        let deliver = DeliverModule::build::<WireCase>(|_| {});
        let error = Std::read(&language, deliver).expect_err("std does not read");
        let StdError::Faults(faults) = &error else {
            panic!("std fails as faults of its text: {error:?}");
        };
        assert!(
            faults
                .iter()
                .any(|(_, fault)| fault.what().to_string()
                    == "`deliver_reach` names nothing in scope"),
            "missing deliver_reach fault: {faults:?}"
        );
    }
}
