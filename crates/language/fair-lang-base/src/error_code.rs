//! Compile-time checked error codes for language diagnostics.
//!
//! ```
//! use fair_base::Codes;
//! use fair_lang_base::error_code;
//!
//! #[derive(Clone, Copy, Codes)]
//! #[codes(word = "ties")]
//! enum TiesCode {
//!     /// A tie to a node that is gone.
//!     #[codes(code = "gone", severity = Error)]
//!     Gone,
//! }
//!
//! let gone = error_code!(TiesCode::Gone);
//! assert_eq!(
//!     fair_lang_base::ErrorCode::of(TiesCode::Gone.declared()),
//!     Some(gone),
//! );
//! ```
//!
//! A code not declared `severity = Error` fails to compile:
//!
//! ```compile_fail
//! use fair_base::Codes;
//! use fair_lang_base::error_code;
//!
//! #[derive(Clone, Copy, Codes)]
//! #[codes(word = "ties")]
//! enum TiesCode {
//!     /// A tie whose node moved.
//!     #[codes(code = "moved", severity = Note)]
//!     Moved,
//! }
//!
//! let moved = error_code!(TiesCode::Moved);
//! ```

use fair_base::DeclaredCode;

/// A code declared an error, the one kind of code a node that could not
/// be read or typed fails under. [`ErrorCode::of`] alone builds one, and
/// only of a code declared `severity = Error`, so no other code can stand
/// for one; [`error_code!`](crate::error_code) asks it of a variant of a
/// declared kind as a constant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ErrorCode(&'static DeclaredCode);

impl ErrorCode {
    /// `code`, where its declaration weighs every finding of it an error.
    #[must_use]
    pub const fn of(code: &'static DeclaredCode) -> Option<ErrorCode> {
        if code.is_always_error() {
            Some(ErrorCode(code))
        } else {
            None
        }
    }

    /// The code.
    #[must_use]
    pub(crate) const fn code(self) -> &'static DeclaredCode {
        self.0
    }
}

/// The variant `$code` of a kind `#[derive(Codes)]` declares, as an
/// [`ErrorCode`], asked as a named constant, which `cargo check` evaluates
/// too: a code not declared `severity = Error` fails to compile.
#[macro_export]
macro_rules! error_code {
    ($code:expr) => {{
        const CODE: $crate::ErrorCode = match $crate::ErrorCode::of($code.declared()) {
            ::core::option::Option::Some(code) => code,
            ::core::option::Option::None => {
                ::core::panic!("a node fails only under a code declared `severity = Error`")
            }
        };
        CODE
    }};
}
