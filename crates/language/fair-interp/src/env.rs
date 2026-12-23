//! The locals a reading of bodies has bound, each by its key `K`: one
//! frame for each body it reads through, each with the header its reader
//! gives it. The session opens a frame and closes it when what opened it
//! returns.

/// How a lookup goes on past a frame that does not bind the local.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Through {
    /// To the frame below.
    Below,
    /// Nowhere: the local is not bound.
    Stop,
}

/// What a frame's header says of the frames below it.
pub(crate) trait Header {
    /// How a lookup goes on past this frame.
    fn through(&self) -> Through;
}

/// What a lookup of a local finds.
#[derive(Debug)]
pub(crate) enum Lookup<'e, T, H> {
    /// What the local stands for.
    Bound(&'e T),
    /// The header of the frame that ended the search, and that frame,
    /// which owns what the local comes to stand for there.
    Stopped(&'e H, Owner),
    /// Nothing here: the search goes on in the environment around.
    Out,
}

/// A frame that ended a search for a local, which [`Env::own_at`] binds
/// the local in for as long as that frame is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Owner(usize);

/// Locals a try binds, bound in the frame on top only where it succeeds.
#[derive(Debug)]
pub(crate) struct Binds<K, T>(Vec<(K, T)>);

impl<K, T> Binds<K, T> {
    /// Binds `local` to `value` once the try succeeds.
    pub(crate) fn bind(&mut self, local: K, value: T) {
        self.0.push((local, value));
    }
}

#[derive(Clone, Debug)]
struct EnvFrame<K, T, H> {
    head: H,
    binds: Vec<(K, T)>,
    /// The locals a search ended at this frame unbound, as the frame owns them.
    owned: Vec<(K, T)>,
}

impl<K: Copy + PartialEq, T, H> EnvFrame<K, T, H> {
    fn new(head: H, binds: Vec<(K, T)>) -> EnvFrame<K, T, H> {
        EnvFrame {
            head,
            binds,
            owned: Vec::new(),
        }
    }

    /// What the frame binds `local` to, the last bind first.
    fn find(&self, local: K) -> Option<&T> {
        let mut all = self.binds.iter().rev().chain(self.owned.iter().rev());
        all.find(|(id, _)| *id == local).map(|(_, value)| value)
    }
}

/// The frames of locals bound, the root first, each headed by `H`.
#[derive(Clone, Debug)]
pub(crate) struct Env<K, T, H> {
    root: EnvFrame<K, T, H>,
    above: Vec<EnvFrame<K, T, H>>,
}

impl<K: Copy + PartialEq, T, H: Header> Env<K, T, H> {
    /// An environment whose root frame is headed `head` and binds nothing.
    #[must_use]
    pub(crate) fn new(head: H) -> Env<K, T, H> {
        Env {
            root: EnvFrame::new(head, Vec::new()),
            above: Vec::new(),
        }
    }

    /// What `local` stands for, from the frame on top down, as far as each
    /// header lets the search go.
    #[must_use]
    pub(crate) fn find(&self, local: K) -> Lookup<'_, T, H> {
        for (at, frame) in self.frames().enumerate() {
            if let Some(value) = frame.find(local) {
                return Lookup::Bound(value);
            }
            match frame.head.through() {
                Through::Below => {}
                Through::Stop => {
                    let owner = Owner(self.above.len().saturating_sub(at));
                    return Lookup::Stopped(&frame.head, owner);
                }
            }
        }
        Lookup::Out
    }

    /// The header of the frame on top.
    #[must_use]
    pub(crate) fn head(&self) -> &H {
        &self.top().head
    }

    /// The header of the root frame.
    #[must_use]
    pub(crate) const fn root(&self) -> &H {
        &self.root.head
    }

    /// The header of each frame, from the top down.
    pub(crate) fn heads(&self) -> impl Iterator<Item = &H> {
        self.frames().map(|frame| &frame.head)
    }

    /// What the frame on top binds and owns.
    pub(crate) fn here(&self) -> impl Iterator<Item = &(K, T)> {
        let top = self.top();
        top.owned.iter().chain(&top.binds)
    }

    /// How many frames are open, the root among them.
    #[must_use]
    pub(crate) fn depth(&self) -> usize {
        self.above.len().saturating_add(1)
    }

    fn frames(&self) -> impl Iterator<Item = &EnvFrame<K, T, H>> {
        self.above.iter().rev().chain(std::iter::once(&self.root))
    }

    fn top(&self) -> &EnvFrame<K, T, H> {
        self.above.last().unwrap_or(&self.root)
    }

    fn top_mut(&mut self) -> &mut EnvFrame<K, T, H> {
        self.above.last_mut().unwrap_or(&mut self.root)
    }

    /// How many locals the frame on top binds, to go back to.
    fn mark(&self) -> usize {
        self.top().binds.len()
    }

    /// What was bound in the frame on top since `mark`, no longer bound.
    fn back(&mut self, mark: usize) {
        self.top_mut().binds.truncate(mark);
    }

    /// Opens a frame headed `head` that binds `binds`, for a reader whose
    /// header is its own crate's.
    pub(crate) fn push(&mut self, head: H, binds: Vec<(K, T)>) {
        self.above.push(EnvFrame::new(head, binds));
    }

    /// Closes the frame on top.
    pub(crate) fn pop(&mut self) {
        self.above.pop();
    }

    /// How many locals the frame on top binds, to go back to.
    pub(crate) fn mark_top(&self) -> usize {
        self.mark()
    }

    /// What was bound in the frame on top since `mark`, no longer bound.
    pub(crate) fn back_to(&mut self, mark: usize) {
        self.back(mark);
    }

    /// Binds `binds` in the frame on top.
    pub(crate) fn bind_top(&mut self, binds: impl IntoIterator<Item = (K, T)>) {
        self.top_mut().binds.extend(binds);
    }

    /// Heads the frame on top `head`, giving back its own head.
    pub(crate) fn swap_head(&mut self, head: H) -> H {
        std::mem::replace(&mut self.top_mut().head, head)
    }

    /// Binds `local`, which a search ended unbound at the frame `owner`,
    /// to `value` there, for as long as that frame is open.
    pub(crate) fn own_at(&mut self, owner: Owner, local: K, value: T) {
        let Owner(at) = owner;
        let frame = match at.checked_sub(1) {
            None => Some(&mut self.root),
            Some(above) => self.above.get_mut(above),
        };
        if let Some(frame) = frame {
            frame.owned.push((local, value));
        }
    }
}

impl<K, T> Binds<K, T> {
    /// Binds nothing yet.
    pub(crate) const fn none() -> Binds<K, T> {
        Binds(Vec::new())
    }

    /// What it binds.
    pub(crate) fn into_binds(self) -> Vec<(K, T)> {
        self.0
    }
}
