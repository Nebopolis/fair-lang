//! The finding codes the types and the stages above them state.

use fair_base::{Codes, DeclaredCode};

/// Every kind of finding this crate declares, in the order the reference
/// lists them.
pub const KINDS: &[&[&DeclaredCode]] = &[TypesCode::DECLARED];

/// The codes of the `types` kind: types, values, refinements and attributes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "types")]
pub enum TypesCode {
    /// A value of another type than the one asked.
    #[codes(code = "mismatch", severity = Error)]
    Mismatch,
    /// A call or type with the wrong number of arguments.
    #[codes(code = "arity", severity = Error)]
    Arity,
    /// A field that is not there, missing, or given twice.
    #[codes(code = "field", severity = Error)]
    Field,
    /// A name used as another form than it is, such as a const as a type.
    #[codes(code = "form", severity = Error)]
    Form,
    /// A form the checker does not read yet: no fault of the design
    /// and no fault of the checker.
    #[codes(code = "unbuilt", severity = Error)]
    Unbuilt,
    /// A unit that is not one.
    #[codes(code = "unit", severity = Error)]
    Unit,
    /// A value that breaks its type's refinement.
    #[codes(code = "refinement", severity = Error)]
    Refinement,
    /// A refinement the checker cannot decide of a value.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
    /// A pattern that cannot match its value.
    #[codes(code = "pattern", severity = Error)]
    Pattern,
    /// A template hole that is no field.
    #[codes(code = "template", severity = Error)]
    Template,
    /// An effect that writes what no step changes, or whose `reads` or `writes` omits what it touches or lists what it does not read.
    #[codes(code = "writes", severity = Error)]
    Writes,
    /// A rule that says a call happened which the `do` it stands under does not make.
    #[codes(code = "calls", severity = Error)]
    Calls,
    /// A rule stated in prose and shown by check.
    #[codes(code = "discharge", severity = Error)]
    Discharge,
    /// A function, an effect or the condition of a type that comes back to itself with no
    /// parameter less, a const, a declared value or a default that comes back to itself, or a
    /// record or an enum whose every value needs another one first.
    #[codes(code = "recursion", severity = Error)]
    Recursion,
    /// An op that several machines of one home could serve.
    #[codes(code = "servers", severity = Error)]
    Servers,
    /// A provision a type cannot state: in a folder of neither its type nor
    /// its interface, one that overlaps another, or one of an interface
    /// whose included interface the type does not provide.
    #[codes(code = "provides", severity = Error)]
    Provides,
    /// A form a value of an interface does not take: equality, membership,
    /// a set of them, a test of its provider, or fields of its own.
    #[codes(code = "interface", severity = Error)]
    Interface,
    /// A law whose body makes a call a step makes: an effect, or an op no value answers.
    #[codes(code = "law", severity = Error)]
    Law,
}
