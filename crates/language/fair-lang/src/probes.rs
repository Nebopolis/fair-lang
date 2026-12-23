//! Concrete `.fair` expressions elaborated in a folder's scope: each written as a probe fn into a
//! copy of the design, which loads once for every expression.

use std::fmt::Write as _;

use fair_base::{DesignPath, FolderPath, Name, NodePath, Parts as _};
use fair_form::Format as _;
use fair_sema::model::declared::{Declared, kind};
use fair_terms::TermRef;

use crate::{Design, Modelled};

/// Expressions to elaborate in one folder under one set of `use` lines.
pub(crate) struct ProbeGroup<'a> {
    pub(crate) folder: &'a FolderPath,
    pub(crate) uses: &'a [String],
    pub(crate) exprs: Vec<Probe<'a>>,
}

/// One expression to elaborate.
#[derive(Clone, Copy)]
pub(crate) struct Probe<'a> {
    pub(crate) expr: &'a str,
    /// The type it is read against, as a call's argument is read against its parameter's; none
    /// to read it alone.
    pub(crate) ty: Option<&'a str>,
}

/// A copy of a design holding each expression of its groups as a probe fn, numbered across the
/// groups in order.
pub(crate) struct Probed {
    pub(crate) design: Design,
    /// Each expression's probe fn and whether it is read against a type, or why its text does
    /// not read.
    probes: Vec<Result<(NodePath, bool), String>>,
}

impl Design {
    /// A copy of this design with each expression of `groups` written as a probe fn, one file for
    /// each group: `fn fair_eval_probe_<n>(fair_eval_unit: bool) = ((<expr>) = (<expr>))`, or
    /// `fn fair_eval_probe_<n>(fair_eval_unit: bool) → <type> = (<expr>)` for one read against a
    /// type.
    pub(crate) fn probed(&self, groups: &[ProbeGroup<'_>]) -> Probed {
        let mut files = self.files().clone();
        let mut probes = Vec::new();
        for (group_index, group) in groups.iter().enumerate() {
            let mut header = String::from("# fair\n");
            for line in group.uses {
                header.push_str(line);
                header.push('\n');
            }
            let first = probes.len();
            let line = |index: usize, probe: &Probe<'_>| match probe.ty {
                None => format!(
                    "fn fair_eval_probe_{index}(fair_eval_unit: bool) = (({expr}) = ({expr}))\n",
                    expr = probe.expr
                ),
                Some(ty) => format!(
                    "fn fair_eval_probe_{index}(fair_eval_unit: bool) → {ty} = ({expr})\n",
                    expr = probe.expr
                ),
            };
            let source = |kept: &[usize]| {
                let mut source = header.clone();
                for &at in kept {
                    let _ = write!(source, "{}", line(first + at, &group.exprs[at]));
                }
                source
            };
            let mut read: Vec<Result<(), String>> = vec![Ok(()); group.exprs.len()];
            let all: Vec<usize> = (0..group.exprs.len()).collect();
            let text = fair_edit::DesignText::read_bytes(source(&all).as_bytes()).or_else(|_| {
                // Leave out each expression that does not read on its own.
                for (at, probe) in group.exprs.iter().enumerate() {
                    let single = format!("{header}{}", line(first + at, probe));
                    if let Err(err) = fair_edit::DesignText::read_bytes(single.as_bytes()) {
                        let expr = probe.expr;
                        read[at] = Err(format!("invalid eval source for `{expr}`: {err}"));
                    }
                }
                let kept: Vec<usize> = (0..group.exprs.len())
                    .filter(|&at| read[at].is_ok())
                    .collect();
                fair_edit::DesignText::read_bytes(source(&kept).as_bytes()).map_err(|err| {
                    for at in kept {
                        read[at] = Err(format!(
                            "invalid eval source for `{}`: {err}",
                            group.exprs[at].expr
                        ));
                    }
                })
            });
            // A probe whose file is not written fails to resolve, keeping every later index.
            if let Ok(text) = text
                && let Ok(stem) = format!("fair_eval_probe_g{group_index}").parse::<Name>()
            {
                files.put(
                    &fair_base::TextFile::Fair(DesignPath::of(group.folder, &stem)),
                    text,
                );
            }
            for (at, read) in read.into_iter().enumerate() {
                probes.push(read.and_then(|()| {
                    let name = format!("fair_eval_probe_{}", first + at)
                        .parse::<Name>()
                        .map_err(|_| {
                            format!("invalid eval probe name for `{}`", group.exprs[at].expr)
                        })?;
                    let path = NodePath::under(group.folder.names().iter().cloned(), name);
                    Ok((path, group.exprs[at].ty.is_some()))
                }));
            }
        }
        Probed {
            design: Design::load(self.std(), files),
            probes,
        }
    }
}

impl Probed {
    /// The fn of probe `index` in `model`, a model of the copy.
    pub(crate) fn probe<'m>(
        &self,
        model: &'m Modelled,
        index: usize,
    ) -> Result<Declared<'m, kind::Fn>, String> {
        let (path, _) = self
            .probes
            .get(index)
            .ok_or_else(|| format!("no eval probe {index}"))?
            .as_ref()
            .map_err(Clone::clone)?;
        let (at, _) = model
            .selected(path)
            .ok_or_else(|| format!("failed to resolve eval probe `{path}`"))?;
        model
            .declared_at(at)
            .and_then(Declared::as_kind::<kind::Fn>)
            .ok_or_else(|| format!("eval probe `{path}` did not elaborate as a fn"))
    }

    /// `then` of probe `index`'s elaborated expression in `model`, a model of the copy: read
    /// against its type where it has one.
    pub(crate) fn with_expr<'m, R>(
        &self,
        model: &'m Modelled,
        index: usize,
        then: impl FnOnce(TermRef<'m>) -> R,
    ) -> Result<R, String> {
        let decl = self.probe(model, index)?;
        let Some(sound) = model.bodies().open(decl.id()).ok().flatten() else {
            return Err(format!("eval probe `{}` failed to typecheck", decl.path()));
        };
        let typed = matches!(self.probes.get(index), Some(Ok((_, true))));
        let expr = if typed {
            sound.root()
        } else {
            (sound.root().form().all_parts().into_iter().next()).ok_or_else(|| {
                format!("eval probe `{}` did not elaborate an equality", decl.path())
            })?
        };
        Ok(then(expr))
    }
}
