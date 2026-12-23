//! The `Is` derive: each variant of an enum made a type of its own, and
//! with `on` the whole surface of the newtype the enum is sealed in.

use darling::ast::NestedMeta;
use darling::util::Flag;
use darling::{FromAttributes, FromDeriveInput, FromMeta};
use heck::ToShoutySnakeCase;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{Attribute, DeriveInput, Error, Fields, Ident};

use crate::saved::{Shown, saved_form};
use crate::shared::{method_of, snake, variants};

/// The module that holds the types of the variants of `ident`'s enum.
pub(crate) fn variants_module(ident: &Ident) -> Ident {
    method_of(ident)
}

/// The module, visible to the crate alone, that holds an enum's reading by
/// a trait of facts.
pub(crate) fn reading_module(ident: &Ident) -> Ident {
    format_ident!("__{}_reading", snake(ident))
}

/// The path of the reading `facts` names from the module beside it: as
/// written where it is absolute, else from the module's parent.
pub(crate) fn from_beside(facts: &syn::Path) -> Tokens {
    let absolute = facts.leading_colon.is_some()
        || (facts.segments.first()).is_some_and(|first| first.ident == "crate");
    if absolute {
        quote!(#facts)
    } else {
        quote!(super::#facts)
    }
}

/// The type an enum's items are written for: the newtype `on` names, whose
/// one field the private enum is, or the enum itself. Either takes the
/// enum's parameters in order.
pub(crate) struct Owner<'d> {
    /// The type every item is written for.
    pub(crate) ty: &'d Ident,
    /// Whether the enum sits in the newtype `ty`.
    on: bool,
    /// The enum's parameters, which the newtype takes too.
    generics: &'d syn::Generics,
}

impl<'d> Owner<'d> {
    pub(crate) fn of(input: &'d DeriveInput, on: Option<&'d Ident>) -> Owner<'d> {
        match on {
            Some(ty) => Owner {
                ty,
                on: true,
                generics: &input.generics,
            },
            None => Owner {
                ty: &input.ident,
                on: false,
                generics: &input.generics,
            },
        }
    }

    /// The type with its parameters, `N<T>`.
    pub(crate) fn full(&self) -> Tokens {
        let ty = self.ty;
        let (_, args, _) = self.generics.split_for_impl();
        quote!(#ty #args)
    }

    /// The enum's value of `self.ty`, from the expression `value`.
    pub(crate) fn wrap(&self, value: &Tokens) -> Tokens {
        let ty = self.ty;
        if self.on {
            quote!(#ty(#value))
        } else {
            value.clone()
        }
    }

    /// The enum within `self`, as a match reads it.
    pub(crate) fn inner(&self) -> Tokens {
        if self.on {
            quote!(self.0)
        } else {
            quote!(self)
        }
    }
}

/// The newtype `#[is(on = N)]` seals the enum in, which the other derives
/// write their items on, and its reach where narrower than `pub`.
#[derive(FromDeriveInput)]
#[darling(attributes(is), allow_unknown_fields)]
pub(crate) struct SealedIn {
    pub(crate) on: Option<Ident>,
    #[darling(rename = "vis")]
    pub(crate) reach: Option<syn::Visibility>,
}

/// What `#[is(...)]` says on the enum.
#[derive(FromDeriveInput)]
#[darling(attributes(is), supports(enum_any))]
struct IsEnum {
    /// The newtype the enum is the one field of, for which every item is written.
    on: Option<Ident>,
    /// The trait of facts each variant's type states.
    facts: Option<syn::Path>,
    /// The reading also lists every value, which a trait of facts with a name searches to read a name back.
    named: Flag,
    /// The type also gives `facts<T>`, each variant type's `Has<T>`, and its variants' types reach as far as it does.
    has: Flag,
    /// The unit variants' types reach as far as the type does, for a visitor read outside the crate.
    markers: Flag,
    /// The newtype's reach where narrower than `pub`: with `has` or `markers`, of the variants' types and of `facts<T>`, for rows its own crate alone states.
    #[darling(rename = "vis")]
    reach: Option<syn::Visibility>,
    /// The traits the newtype passes through to the enum.
    #[darling(default)]
    forward: Forward,
    /// With `forward(Word)`, the newtype writes its own `Display`, the phrase a person reads, in place of its word.
    phrased: Flag,
    /// The newtype gets no equality, and the enum need have none.
    no_eq: Flag,
}

/// The traits `#[is(forward(..))]` passes through from the newtype to the enum.
#[derive(Default, FromMeta)]
struct Forward {
    #[darling(rename = "Word")]
    word: Flag,
    #[darling(rename = "Display")]
    display: Flag,
    #[darling(rename = "FromStr")]
    from_str: Option<Parsed>,
    #[darling(rename = "JsonSchema")]
    json_schema: Flag,
}

/// `FromStr(err = E)`: the error the newtype's read names, since the
/// enum's own would name the private enum in a public impl.
#[derive(FromMeta)]
struct Parsed {
    err: syn::Path,
}

/// What `#[is(...)]` says on a variant.
#[derive(FromAttributes)]
#[darling(attributes(is))]
struct IsVariant {
    /// The type that stands for the variant, in place of one made for it.
    ty: Option<syn::Type>,
    /// Another crate builds the variant.
    built: Option<Built>,
}

/// How another crate builds a variant: a constant or constructor at a
/// reach, the newtype's where none is given, or `From` its one field.
enum Built {
    At(Option<syn::Visibility>),
    From,
}

impl FromMeta for Built {
    fn from_word() -> darling::Result<Built> {
        Ok(Built::At(None))
    }

    fn from_string(value: &str) -> darling::Result<Built> {
        syn::parse_str(value)
            .map(|vis| Built::At(Some(vis)))
            .map_err(|_| darling::Error::unknown_value(value))
    }

    fn from_list(items: &[NestedMeta]) -> darling::Result<Built> {
        match items {
            [NestedMeta::Meta(syn::Meta::Path(path))] if path.is_ident("from") => Ok(Built::From),
            _ => Err(darling::Error::custom(
                "`built` takes `from`, or the reach as a string",
            )),
        }
    }
}

/// What the derive writes, gathered variant by variant.
#[derive(Default)]
struct Written {
    types: Vec<Tokens>,
    kinds: Vec<Tokens>,
    tys: Vec<Tokens>,
    patterns: Vec<Tokens>,
    /// The values another crate may build of each unit variant, for the list of every value.
    listed: Vec<Tokens>,
    /// The constants and constructors on the type.
    built: Vec<Tokens>,
    /// The `From` impls of variants built from their one field.
    froms: Vec<Tokens>,
}

impl IsEnum {
    /// Refuses generic enums without `on`, and `vis` with nothing to narrow.
    fn validate(&self, input: &DeriveInput) -> Result<(), Error> {
        if !input.generics.params.is_empty() && self.on.is_none() {
            return Err(Error::new_spanned(
                &input.generics,
                "an enum whose variants are types takes a parameter only in a newtype, by `on`",
            ));
        }
        if self.reach.is_some() && !self.has.is_present() && !self.markers.is_present() {
            return Err(Error::new_spanned(
                &self.reach,
                "`vis` narrows `has` or `markers`, and this enum asks for none",
            ));
        }
        Ok(())
    }
}

pub(crate) fn expand_is(input: &DeriveInput) -> Result<Tokens, Error> {
    let stated = IsEnum::from_derive_input(input)?;
    stated.validate(input)?;
    let IsEnum {
        on,
        facts,
        named,
        has,
        markers,
        reach,
        forward,
        phrased,
        no_eq,
    } = stated;
    let generic = !input.generics.params.is_empty();
    let owner = Owner::of(input, on.as_ref());
    let ty = owner.ty;
    let (params, _, bounds) = input.generics.split_for_impl();
    let module = variants_module(ty);
    let has = has.is_present();
    // Another crate names the variants' types to state facts of them, or to read a visitor.
    let vis = match (has || markers.is_present(), &reach, on.is_some()) {
        (true, Some(reach), _) => quote!(#reach),
        (true, None, true) => quote!(pub),
        (true, None, false) => {
            let vis = &input.vis;
            quote!(#vis)
        }
        (false, _, _) => quote!(pub(crate)),
    };
    let all = variants(input, "Is")?;
    let mut written = Written::default();
    for (path, variant) in &all {
        variant_items(&owner, has, (path, variant), &mut written)?;
    }
    let full = owner.full();
    let Written {
        types,
        kinds,
        tys,
        patterns,
        listed,
        built,
        froms,
    } = written;
    let doc = format!("The types made for each `{ty}`.");
    let types = (!types.is_empty()).then(|| {
        quote! {
            #[doc = #doc]
            #vis mod #module {
                #(#types)*
            }
        }
    });
    // Every value is one another crate may build, so the type lists them.
    let listed = (listed.len() == all.len() && !generic).then(|| {
        quote! {
            #[automatically_derived]
            impl ::fair_base::All for #ty {
                const ALL: &'static [#ty] = &[#(#listed,)*];
            }
        }
    });
    let built = (!built.is_empty()).then(|| {
        quote! {
            #[automatically_derived]
            impl #params #full #bounds {
                #(#built)*
            }
        }
    });
    let reading = reading(&owner, (facts.as_ref(), named), (&patterns, &tys), &all)?;
    let rows = has.then(|| rows(&owner, &vis, &patterns, &tys));
    let (equality, forwarding) = sealed(&owner, input, no_eq, (&forward, phrased))?;
    Ok(quote! {
        #types

        #(#kinds)*

        #listed

        #built

        #(#froms)*

        #reading

        #rows

        #equality

        #forwarding
    })
}

/// The newtype's equality, unless `no_eq`, and the traits it forwards,
/// which only an enum sealed in a newtype asks for.
fn sealed(
    owner: &Owner<'_>,
    input: &DeriveInput,
    no_eq: Flag,
    (forward, phrased): (&Forward, Flag),
) -> Result<(Option<Tokens>, Option<Tokens>), Error> {
    if phrased.is_present() && !forward.word.is_present() {
        return Err(Error::new(
            phrased.span(),
            "`phrased` is for a newtype that forwards `Word`",
        ));
    }
    if forward.word.is_present() && forward.display.is_present() && !phrased.is_present() {
        return Err(Error::new(
            forward.display.span(),
            "`forward(Word)` already writes `Display`; add `phrased` to forward `Display` from the enum instead",
        ));
    }
    if owner.on {
        let equality = (!no_eq.is_present()).then(|| equality(owner, input));
        return Ok((equality, Some(forwarding(owner, input, forward, phrased)?)));
    }
    if no_eq.is_present() {
        return Err(Error::new(
            no_eq.span(),
            "`no_eq` is for an enum sealed in a newtype by `on`",
        ));
    }
    if forward.word.is_present()
        || forward.display.is_present()
        || forward.from_str.is_some()
        || forward.json_schema.is_present()
    {
        return Err(Error::new_spanned(
            &input.ident,
            "`forward` passes traits through a newtype, by `on`",
        ));
    }
    Ok((None, None))
}

/// What the derive writes for one variant: its type, its seal, its
/// `IsUnit` where another crate may build it, and how it is built.
fn variant_items(
    owner: &Owner<'_>,
    has: bool,
    (path, variant): (&Tokens, &syn::Variant),
    written: &mut Written,
) -> Result<(), Error> {
    let attrs = IsVariant::from_attributes(&variant.attrs)?;
    if attrs.built.is_some() && !owner.on {
        return Err(Error::new_spanned(
            variant,
            "`built` is for an enum sealed in a newtype by `on`",
        ));
    }
    let (name, full, module) = (&variant.ident, owner.full(), variants_module(owner.ty));
    let (params, _, bounds) = owner.generics.split_for_impl();
    let docs: Vec<&Attribute> = (variant.attrs.iter())
        .filter(|a| a.path().is_ident("doc"))
        .collect();
    let unit = matches!(variant.fields, Fields::Unit);
    let marker = if let Some(given) = attrs.ty {
        quote!(#given)
    } else {
        // A payload's type reaches outside the crate only for a row, which states every variant.
        let reach = if has || unit {
            quote!(pub)
        } else {
            quote!(pub(crate))
        };
        written.types.push(quote! {
            #(#docs)*
            #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
            #reach struct #name;
        });
        quote!(#module::#name)
    };
    written.kinds.push(quote! {
        #[automatically_derived]
        impl #params ::fair_base::__derived::Sealed<#full> for #marker #bounds {}

        #[automatically_derived]
        impl #params ::fair_base::Is<#full> for #marker #bounds {}
    });
    // Another crate builds a unit variant through `IsUnit` alone where it may build it at all.
    let given = match &attrs.built {
        Some(Built::At(None)) => true,
        Some(Built::At(Some(_)) | Built::From) => false,
        None => !owner.on,
    };
    if unit && given {
        let value = owner.wrap(path);
        written.kinds.push(quote! {
            #[automatically_derived]
            impl #params ::fair_base::IsUnit<#full> for #marker #bounds {
                const VALUE: #full = #value;
            }
        });
        written.listed.push(value);
    }
    if let Some(built) = &attrs.built {
        build(owner, (path, variant), built, &docs, written)?;
    }
    written.patterns.push(quote!(#path { .. }));
    written.tys.push(marker);
    Ok(())
}

/// The constant, constructor or `From` impl through which another crate
/// builds the variant at `path`.
fn build(
    owner: &Owner<'_>,
    (path, variant): (&Tokens, &syn::Variant),
    built: &Built,
    docs: &[&Attribute],
    written: &mut Written,
) -> Result<(), Error> {
    let name = &variant.ident;
    let (ty, full) = (owner.ty, owner.full());
    let (params, _, bounds) = owner.generics.split_for_impl();
    let fields = &variant.fields;
    let args: Vec<Ident> = match fields {
        Fields::Named(named) => named.named.iter().filter_map(|f| f.ident.clone()).collect(),
        Fields::Unnamed(unnamed) if unnamed.unnamed.len() == 1 => vec![format_ident!("field")],
        Fields::Unnamed(unnamed) => (0..unnamed.unnamed.len())
            .map(|at| format_ident!("field{at}"))
            .collect(),
        Fields::Unit => Vec::new(),
    };
    let value = match fields {
        Fields::Named(_) => quote!(#ty(#path { #(#args),* })),
        Fields::Unnamed(_) | Fields::Unit => {
            let members = fields.members();
            quote!(#ty(#path { #(#members: #args),* }))
        }
    };
    // A variant built with no reach given reaches as far as the newtype does.
    let reach = |reach: &Option<syn::Visibility>| {
        reach
            .as_ref()
            .map_or_else(|| quote!(pub), |reach| quote!(#reach))
    };
    match (built, fields) {
        (Built::At(given), Fields::Unit) => {
            let at = reach(given);
            let constant = format_ident!("{}", name.to_string().to_shouty_snake_case());
            written.built.push(quote! {
                #(#docs)*
                #at const #constant: #full = #value;
            });
        }
        (Built::At(given), _) => {
            let at = reach(given);
            let made = method_of(name);
            let types = fields.iter().map(|field| &field.ty);
            written.built.push(quote! {
                #(#docs)*
                #[must_use]
                #at const fn #made(#(#args: #types),*) -> #full {
                    #value
                }
            });
        }
        (Built::From, _) if fields.len() == 1 => {
            let field: Vec<&syn::Type> = fields.iter().map(|field| &field.ty).collect();
            written.froms.push(quote! {
                #[automatically_derived]
                impl #params ::core::convert::From<#(#field)*> for #full #bounds {
                    fn from(#(#args)*: #(#field)*) -> #full {
                        #value
                    }
                }
            });
        }
        (Built::From, _) => {
            return Err(Error::new_spanned(
                variant,
                "`built(from)` builds a variant of one field",
            ));
        }
    }
    Ok(())
}

/// The generics of the impl of `bound` for the newtype: the enum's own,
/// bounded where the enum takes parameters, since its own impl answers.
fn bounded(owner: &Owner<'_>, input: &DeriveInput, bound: &Tokens) -> syn::Generics {
    let mut generics = owner.generics.clone();
    if !generics.params.is_empty() {
        let inner = &input.ident;
        let (_, args, _) = owner.generics.split_for_impl();
        generics
            .make_where_clause()
            .predicates
            .push(syn::parse_quote!(#inner #args: #bound));
    }
    generics
}

/// `PartialEq` and `Eq` on the newtype, written by hand: a derived
/// equality makes each constant of it a pattern another crate could
/// match, and a hand-written one makes none.
fn equality(owner: &Owner<'_>, input: &DeriveInput) -> Tokens {
    let full = owner.full();
    let partial = bounded(owner, input, &quote!(::core::cmp::PartialEq));
    let (partial_params, _, partial_bounds) = partial.split_for_impl();
    let total = bounded(owner, input, &quote!(::core::cmp::Eq));
    let (total_params, _, total_bounds) = total.split_for_impl();
    let inner = &input.ident;
    // A parameterless enum's impl has no bound to ask, so a constant asks that its equality is total.
    let total_asked = owner.generics.params.is_empty().then(|| {
        quote! {
            const _: fn() = || {
                fn equal<T: ::core::cmp::Eq>() {}
                equal::<#inner>();
            };
        }
    });
    quote! {
        #[automatically_derived]
        impl #partial_params ::core::cmp::PartialEq for #full #partial_bounds {
            #[inline]
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }

        #[automatically_derived]
        impl #total_params ::core::cmp::Eq for #full #total_bounds {}

        #total_asked
    }
}

/// The traits `forward` names, each passed through to the enum's own impl;
/// with `Word`, the newtype's saved form and, unless `phrased`, its `Display`
/// as that word.
fn forwarding(
    owner: &Owner<'_>,
    input: &DeriveInput,
    forward: &Forward,
    phrased: Flag,
) -> Result<Tokens, Error> {
    let (ty, full, inner) = (owner.ty, owner.full(), &input.ident);
    let (_, args, _) = owner.generics.split_for_impl();
    let word = forward.word.is_present().then(|| {
        let generics = bounded(owner, input, &quote!(::fair_base::Word));
        let (params, _, bounds) = generics.split_for_impl();
        let saved = saved_form(&full, owner.generics, Shown::of(phrased));
        quote! {
            #[automatically_derived]
            impl #params ::fair_base::Word for #full #bounds {
                fn word(&self) -> impl ::core::fmt::Display + '_ {
                    ::fair_base::Word::word(&self.0)
                }
            }

            #saved
        }
    });
    let display = forward.display.is_present().then(|| {
        let generics = bounded(owner, input, &quote!(::core::fmt::Display));
        let (params, _, bounds) = generics.split_for_impl();
        quote! {
            #[automatically_derived]
            impl #params ::core::fmt::Display for #full #bounds {
                fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    ::core::fmt::Display::fmt(&self.0, f)
                }
            }
        }
    });
    let from_str = forward.from_str.as_ref().map(|Parsed { err }| {
        let generics = bounded(owner, input, &quote!(::core::str::FromStr<Err = #err>));
        let (params, _, bounds) = generics.split_for_impl();
        quote! {
            #[automatically_derived]
            impl #params ::core::str::FromStr for #full #bounds {
                type Err = #err;

                fn from_str(text: &str) -> ::core::result::Result<Self, #err> {
                    <#inner #args as ::core::str::FromStr>::from_str(text).map(#ty)
                }
            }
        }
    });
    let schema = if forward.json_schema.is_present() {
        if !owner.generics.params.is_empty() {
            return Err(Error::new_spanned(
                &input.generics,
                "a schema is forwarded for a type that takes no parameter",
            ));
        }
        let name = ty.to_string();
        Some(quote! {
            #[automatically_derived]
            impl ::schemars::JsonSchema for #ty {
                fn inline_schema() -> bool {
                    <#inner as ::schemars::JsonSchema>::inline_schema()
                }

                fn schema_name() -> ::std::borrow::Cow<'static, str> {
                    ::std::borrow::Cow::Borrowed(#name)
                }

                fn schema_id() -> ::std::borrow::Cow<'static, str> {
                    <#inner as ::schemars::JsonSchema>::schema_id()
                }

                fn json_schema(generator: &mut ::schemars::SchemaGenerator) -> ::schemars::Schema {
                    <#inner as ::schemars::JsonSchema>::json_schema(generator)
                }
            }
        })
    } else {
        None
    };
    Ok(quote! {
        #word
        #display
        #from_str
        #schema
    })
}

/// `facts<T>`, the row of type `T` each variant's type states, which a
/// constant can ask.
fn rows(owner: &Owner<'_>, vis: &Tokens, patterns: &[Tokens], tys: &[Tokens]) -> Tokens {
    let (full, inner) = (owner.full(), owner.inner());
    let (params, _, bounds) = owner.generics.split_for_impl();
    let arms = (patterns.iter().zip(tys))
        .map(|(pattern, marker)| quote!(#pattern => <#marker as ::fair_base::Has<__T>>::FACTS,));
    quote! {
        #[automatically_derived]
        impl #params #full #bounds {
            /// The facts of type `T` the variant's own type states, which a constant can ask.
            #[must_use]
            #vis const fn facts<__T>(&self) -> __T
            where
                #(#tys: ::fair_base::Has<__T>,)*
            {
                match &#inner {
                    #(#arms)*
                }
            }
        }
    }
}

/// The list of every value, which the read of a name searches, of an enum
/// whose every variant is a unit.
fn every(owner: &Owner<'_>, all: &[(Tokens, &syn::Variant)]) -> Result<Tokens, Error> {
    let ty = owner.ty;
    let units = all.iter().all(|(_, v)| matches!(v.fields, Fields::Unit));
    if !units || !owner.generics.params.is_empty() {
        return Err(Error::new_spanned(
            ty,
            "`named` lists every value of an enum of unit variants with no parameter",
        ));
    }
    let every = (all.iter()).map(|(path, _)| owner.wrap(path));
    Ok(quote! {
        #[automatically_derived]
        impl #ty {
            /// Every value, which the read of a name searches.
            pub(crate) const EVERY: &'static [#ty] = &[#(#every,)*];
        }
    })
}

/// The one dispatch from a value to its variant's type, which a trait of
/// facts asks each fact through, where the enum names one, with the list
/// of every value where the enum is `named`.
fn reading(
    owner: &Owner<'_>,
    (facts, named): (Option<&syn::Path>, Flag),
    (patterns, tys): (&[Tokens], &[Tokens]),
    all: &[(Tokens, &syn::Variant)],
) -> Result<Option<Tokens>, Error> {
    let Some(facts) = facts else {
        return if named.is_present() {
            Err(Error::new(
                named.span(),
                "`named` lists every value for a trait of facts, by `facts`",
            ))
        } else {
            Ok(None)
        };
    };
    let every = named.is_present().then(|| every(owner, all)).transpose()?;
    let (ty, full, inner) = (owner.ty, owner.full(), owner.inner());
    let (params, _, bounds) = owner.generics.split_for_impl();
    let module = reading_module(ty);
    let facts_in = from_beside(facts);
    let doc = format!("The reading of each `{ty}` by its own type.");
    let arms = (patterns.iter().zip(tys))
        .map(|(pattern, marker)| quote!(#pattern => reading.read::<#marker>(),));
    Ok(Some(quote! {
        #every

        #[doc = #doc]
        pub(crate) mod #module {
            /// A question asked of each variant's own type.
            #[allow(private_bounds, reason = "the reading is the crate's, whatever its trait of facts reaches")]
            pub(crate) trait VariantFacts {
                /// The answer.
                type Out;

                /// The answer of the variant whose type is `K`.
                fn read<K: #facts_in>(self) -> Self::Out;
            }
        }

        #[automatically_derived]
        impl #params #full #bounds {
            /// What `reading` answers of the variant's own type.
            pub(crate) fn read_facts<R: #module::VariantFacts>(&self, reading: R) -> R::Out {
                match &#inner {
                    #(#arms)*
                }
            }
        }
    }))
}
