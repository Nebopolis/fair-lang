//! A design's check in pieces: a caller that has threads decides several goals
//! at once, and the check is the one [`Design::check`] gives.

use fair_check::{Asking, Decider};

use crate::{Checked, Design, ProverLimits};

/// The goals of a design's check, to be decided in any order and side by side.
pub struct Checking<'d> {
    design: &'d Design,
    limits: ProverLimits,
    /// None where the check is made already, or std lacks a declaration it reads.
    asking: Option<(Asking<'d, Design>, Decider<'d>)>,
}

/// What became of one goal of a [`Checking`].
pub struct Answer<'d>(fair_check::Answered<'d>);

impl Design {
    /// The design's check under `limits`, with no goal decided yet.
    #[must_use]
    pub fn checking(&self, limits: ProverLimits) -> Checking<'_> {
        let is_made = limits.is_default() && self.has_found();
        let asking = (!is_made).then(|| Asking::of(self).ok()).flatten();
        Checking {
            design: self,
            limits,
            asking: asking.map(|asking| {
                let by = asking.decider(limits);
                (asking, by)
            }),
        }
    }
}

impl<'d> Checking<'d> {
    /// How many goals there are to answer.
    #[must_use]
    pub fn count(&self) -> usize {
        (self.asking.as_ref()).map_or(0, |(asking, _)| asking.count())
    }

    /// Decides the goal `nth`, none past the last.
    #[must_use]
    pub fn answer(&self, nth: usize) -> Option<Answer<'d>> {
        let (asking, by) = self.asking.as_ref()?;
        asking.answer(by, nth).map(Answer)
    }

    /// The check that `answers` complete. A goal they leave out is decided here.
    #[must_use]
    pub fn checked(self, answers: Vec<Answer<'d>>) -> Checked {
        let Checking {
            design,
            limits,
            asking,
        } = self;
        if let Some((asking, by)) = asking {
            let answers = answers.into_iter().map(|Answer(one)| one).collect();
            let made = design.found_of(&asking.checked(&by, answers));
            if !limits.is_default() {
                return made.0.joined(design, Vec::new());
            }
            design.keep_found(made);
        }
        design.check_with_limits(None, Vec::new(), limits)
    }
}
