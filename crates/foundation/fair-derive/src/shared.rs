//! What every derive here shares: the run of an expansion, a type's
//! shapes, what a type names, and the bounds its fields take.

use darling::FromAttributes;
use darling::util::Flag;
use heck::ToSnakeCase;
use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::{format_ident, quote};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Data, DeriveInput, Error, Fields, GenericParam, Generics, Ident, Type, WherePredicate,
    parse_macro_input, parse_quote_spanned,
};

/// Inserts a synthetic type parameter before any const generic parameters so generated `impl` headers stay valid Rust syntax.
pub(crate) fn push_type_param(generics: &mut Generics, param: GenericParam) {
    let at = generics
        .params
        .iter()
        .position(|existing| matches!(existing, GenericParam::Const(_)))
        .unwrap_or(generics.params.len());
    generics.params.insert(at, param);
}

pub(crate) fn run(
    input: TokenStream,
    expand: fn(&DeriveInput) -> Result<Tokens, Error>,
) -> TokenStream {
    expand(&parse_macro_input!(input as DeriveInput))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// A struct as one shape at `T`, or each variant of an enum at `T::V`. The
/// path names the type and not `Self`, so it builds the type at another
/// version too, and no associated type of a trait can shadow a variant.
pub(crate) struct Shape<'d> {
    pub(crate) path: Tokens,
    pub(crate) fields: &'d Fields,
}

pub(crate) fn shapes<'d>(input: &'d DeriveInput, derive: &str) -> Result<Vec<Shape<'d>>, Error> {
    let ident = &input.ident;
    match &input.data {
        Data::Struct(data) => Ok(vec![Shape {
            path: quote!(#ident),
            fields: &data.fields,
        }]),
        Data::Enum(_) => Ok(variants(input, derive)?
            .into_iter()
            .map(|(path, variant)| Shape {
                path,
                fields: &variant.fields,
            })
            .collect()),
        Data::Union(data) => Err(Error::new(
            data.union_token.span(),
            format!(
                "`{derive}` cannot be derived for a union, because which field it holds is not known"
            ),
        )),
    }
}

/// Each variant of an enum, with its path `T::V`, or the error that `derive`
/// is derived for an enum alone.
pub(crate) fn variants<'d>(
    input: &'d DeriveInput,
    derive: &str,
) -> Result<Vec<(Tokens, &'d syn::Variant)>, Error> {
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(
            &input.ident,
            format!("`{derive}` is derived for an enum"),
        ));
    };
    let ident = &input.ident;
    Ok((data.variants.iter())
        .map(|variant| {
            let name = &variant.ident;
            (quote!(#ident::#name), variant)
        })
        .collect())
}

/// What a variant read one by one holds: nothing, or one payload.
pub(crate) enum Held<'d> {
    Unit,
    One(&'d Type),
}

/// A variant of an enum read one by one by a walk.
pub(crate) struct Case<'d> {
    /// The variant's path, `T::V`.
    pub(crate) path: Tokens,
    pub(crate) variant: &'d syn::Variant,
    pub(crate) held: Held<'d>,
}

/// The table of an enum's variants and what each holds for `Visit`,
/// or the error that a variant holds more than one payload.
pub(crate) fn cases<'d>(input: &'d DeriveInput, derive: &str) -> Result<Vec<Case<'d>>, Error> {
    variants(input, derive)?
        .into_iter()
        .map(|(path, variant)| {
            let held = match &variant.fields {
                Fields::Unit => Held::Unit,
                Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                    Held::One(&fields.unnamed[0].ty)
                }
                fields => {
                    return Err(Error::new_spanned(
                        fields,
                        format!(
                            "`{derive}` reads a variant that holds one payload or none; a variant of several fields holds a struct of them"
                        ),
                    ));
                }
            };
            Ok(Case {
                path,
                variant,
                held,
            })
        })
        .collect()
}

/// The names `__part0`, `__part1`, ... for the fields of a shape.
pub(crate) fn bindings(fields: &Fields) -> Vec<Ident> {
    (0..fields.len())
        .map(|i| format_ident!("__part{i}"))
        .collect()
}

/// Whether `ty` is the type `ident` names, as `ident` or `Self`. A path of
/// more than one segment, such as `std::io::Error`, names another type,
/// whatever its last segment is.
fn is_self(ty: &Type, ident: &Ident) -> bool {
    let Type::Path(path) = ty else { return false };
    let segments = &path.path.segments;
    path.qself.is_none()
        && path.path.leading_colon.is_none()
        && segments.len() == 1
        && segments
            .first()
            .is_some_and(|only| only.ident == *ident || only.ident == "Self")
}

/// Whether `ty` holds the type `ident` names at any depth.
fn holds_self(ty: &Type, ident: &Ident) -> bool {
    struct Holds<'i> {
        ident: &'i Ident,
        found: bool,
    }
    impl<'ast> Visit<'ast> for Holds<'_> {
        fn visit_type(&mut self, ty: &'ast Type) {
            if is_self(ty, self.ident) {
                self.found = true;
            } else {
                visit::visit_type(self, ty);
            }
        }
    }
    let mut holds = Holds {
        ident,
        found: false,
    };
    holds.visit_type(ty);
    holds.found
}

/// Whether `ty` is the type parameter `param` itself.
pub(crate) fn is_param(ty: &Type, param: &Ident) -> bool {
    let Type::Path(path) = ty else { return false };
    path.qself.is_none() && path.path.is_ident(param)
}

/// Bounds each field type once. A field whose type names the type being
/// derived holds it, so the impl being written is its bound already, and
/// bounding it would ask the solver the question it is answering.
pub(crate) struct Bounds<'d> {
    of: &'d Ident,
    /// The type parameter that is the derived type's version, where it has one.
    version: Option<&'d Ident>,
    pub(crate) generics: Generics,
}

impl<'d> Bounds<'d> {
    pub(crate) fn new(input: &'d DeriveInput, version: Option<&'d Ident>) -> Bounds<'d> {
        Bounds {
            of: &input.ident,
            version,
            generics: input.generics.clone(),
        }
    }

    /// Bounds `ty` by the bound `bound` gives it. A type that holds the
    /// type derived for is not bounded itself, which would ask the impl
    /// being written, but each type beside it is: `T` of `Box<[(T, Self)]>`.
    /// The version bare holds nothing to bound.
    pub(crate) fn field(&mut self, ty: &Type, bound: &dyn Fn(&Type) -> Tokens) {
        struct Beside<'b, 'd> {
            bounds: &'b mut Bounds<'d>,
            bound: &'b dyn Fn(&Type) -> Tokens,
        }
        impl<'ast> Visit<'ast> for Beside<'_, '_> {
            fn visit_type(&mut self, ty: &'ast Type) {
                let of = self.bounds.of;
                if is_self(ty, of) || self.bounds.version.is_some_and(|v| is_param(ty, v)) {
                    return;
                }
                if holds_self(ty, of) {
                    visit::visit_type(self, ty);
                } else {
                    self.bounds.bound(ty, &(self.bound)(ty));
                }
            }
        }
        Beside {
            bounds: self,
            bound,
        }
        .visit_type(ty);
    }

    /// Puts `ty: bound` in the where clause, once.
    fn bound(&mut self, ty: &Type, bound: &Tokens) {
        // Placed at the field's type, so a type with no impl is the one the error names.
        let at = Span::call_site().located_at(ty.span());
        let predicate: WherePredicate = parse_quote_spanned!(at=> #ty: #bound);
        let predicates = &mut self.generics.make_where_clause().predicates;
        if !predicates.iter().any(|held| *held == predicate) {
            predicates.push(predicate);
        }
    }
}

/// What `#[parts(...)]` says on a field.
#[derive(FromAttributes)]
#[darling(attributes(parts))]
struct FieldParts {
    /// The field is text, which holds no part though it may spell an id.
    text: Flag,
}

/// Whether `#[parts(text)]` marks `field` as text.
pub(crate) fn is_text(field: &syn::Field) -> Result<bool, Error> {
    Ok(FieldParts::from_attributes(&field.attrs)?.text.is_present())
}

/// The name in snake case, as strum names a tag.
pub(crate) fn snake(name: &Ident) -> String {
    name.to_string().to_snake_case()
}

/// The method named for the variant or fact `name`, by the rule the code
/// reader reads it back by.
pub(crate) fn method_of(name: &Ident) -> Ident {
    format_ident!("{}", fair_derive_names::derived_method(&name.to_string()))
}
