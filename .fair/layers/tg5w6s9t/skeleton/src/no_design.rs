//! Whether a folder given as a design folder holds a design to read.

use std::path::{Path, PathBuf};

use fair_base::{DesignPath, FolderPath, RepoDir};

/// Why a folder given as a design folder holds no design to read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NoDesign {
    folder: PathBuf,
    lack: Lack,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Lack {
    /// The folder is not there.
    Folder,
    /// It holds no `.fair` file.
    Files,
    /// It is a project's folder, whose design folder is this one.
    Project(PathBuf),
}

impl NoDesign {
    /// `folder` is not there.
    #[must_use]
    pub fn missing(folder: &Path) -> NoDesign {
        todo!()
    }

    /// Why `folder`, whose `.fair` files are `files`, holds no design; `None` when it holds one. A folder with no `.fair` file of its own beside a design folder that has one is that design's project.
    #[must_use]
    pub fn of<'f>(
        folder: &Path,
        files: impl IntoIterator<Item = &'f DesignPath>,
    ) -> Option<NoDesign> {
        todo!()
    }

    /// Whether a design can be started in the folder, which a project's folder refuses.
    #[must_use]
    pub fn takes_a_design(&self) -> bool {
        todo!()
    }
}

impl fair_base::Fails for NoDesign {
    fn failure(&self) -> fair_base::Failure {
        todo!()
    }
}

fair_base::error!(NoDesign: fair_base::Uncited {
    NoDesign { folder, lack: Lack::Folder } => ["no design in ", text(folder.display()), ": the folder is not there"],
    NoDesign { folder, lack: Lack::Files } => ["no design in ", text(folder.display()), ": it holds no .fair file"],
    NoDesign { folder, lack: Lack::Project(design) } => [
        "no design in ",
        text(folder.display()),
        ": it holds no .fair file of its own, and its design folder is ",
        text(design.display()),
    ],
});

#[cfg(test)]
mod tests {
    use super::*;

    fn said(files: &[&str]) -> Option<String> {
        todo!()
    }

    #[test]
    fn a_folder_holds_a_design_unless_its_own_design_folder_does() {
        todo!()
    }
}
