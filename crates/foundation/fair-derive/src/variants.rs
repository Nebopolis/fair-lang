//! The `Variants` derive: each variant's tag, and the projection of a
//! variant that asks for one.

use darling::ast::NestedMeta;
use darling::util::{Flag, Override, PathList};
use darling::{FromAttributes, FromDeriveInput, FromMeta};
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{DeriveInput, Error, Ident, LitStr, Type};

use crate::is::SealedIn;
use crate::shared::{bindings, snake, variants};
use crate::spelled::{SpelledEnum, SpelledVariant, spelled_enum};

/// What `#[variants(...)]` says on the enum.
#[derive(FromDeriveInput)]
#[darling(attributes(variants), supports(enum_any))]
struct VariantsEnum {
    /// The tag, `ETag` or the name given.
    tag: Option<Override<Ident>>,
    /// More derives of the tag.
    #[darling(default)]
    derive: PathList,
    /// The tag and `tag()` are the crate's alone, whatever the enum's visibility.
    crate_tag: Flag,
    /// The tag's word as a `const fn into_str`, which a constant can read.
    const_str: Flag,
    /// The enum's word, `FromStr` and serde form, from its variants' words.
    spelled: Option<SpelledEnum>,
}

/// What `#[variants(...)]` says on a variant.
#[derive(FromAttributes)]
#[darling(attributes(variants))]
struct VariantsVariant {
    /// The tag's name, in place of the variant's in snake case.
    name: Option<LitStr>,
    /// The variant has a projection, `as_v` or `is_v`, by reference or copied.
    project: Option<Project>,
}

/// How `as_v` gives the payload, by reference or copied with
/// `project(copied)`, and its reach, narrower with `project(vis = "...")`.
struct Project {
    given: Given,
    reach: Option<syn::Visibility>,
}

/// How `as_v` gives the payload.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Given {
    ByRef,
    Copied,
}

impl FromMeta for Project {
    fn from_word() -> darling::Result<Project> {
        Ok(Project {
            given: Given::ByRef,
            reach: None,
        })
    }

    fn from_list(items: &[NestedMeta]) -> darling::Result<Project> {
        let mut project = Project::from_word()?;
        for item in items {
            match item {
                NestedMeta::Meta(syn::Meta::Path(path)) if path.is_ident("copied") => {
                    if project.given == Given::Copied {
                        return Err(darling::Error::duplicate_field("copied").with_span(path));
                    }
                    project.given = Given::Copied;
                }
                NestedMeta::Meta(meta @ syn::Meta::NameValue(pair))
                    if pair.path.is_ident("vis") =>
                {
                    if project.reach.is_some() {
                        return Err(darling::Error::duplicate_field("vis").with_span(pair));
                    }
                    project.reach = Some(syn::Visibility::from_meta(meta)?);
                }
                _ => {
                    return Err(darling::Error::custom(
                        "`project` takes `copied`, `vis = \"...\"`, both or nothing",
                    ));
                }
            }
        }
        Ok(project)
    }
}

impl VariantsEnum {
    /// Whether the enum has a tag: only where it asks for one, by `tag` or
    /// `const_str`, or for a spelling that reads its tag's word. `crate_tag`
    /// and `derive` on an enum with none are refused.
    fn tagged(&self, ident: &Ident) -> Result<bool, Error> {
        let tagged = self.tag.is_some()
            || self.const_str.is_present()
            || self.spelled.as_ref().is_some_and(SpelledEnum::reads_tag);
        if self.crate_tag.is_present() && !tagged {
            return Err(Error::new_spanned(
                ident,
                "`crate_tag` narrows a tag, and this enum has none",
            ));
        }
        if !self.derive.is_empty() && !tagged {
            return Err(Error::new_spanned(
                ident,
                "`derive` adds derives to a tag, and this enum has none",
            ));
        }
        Ok(tagged)
    }
}

pub(crate) fn expand_variants(input: &DeriveInput) -> Result<Tokens, Error> {
    let stated = VariantsEnum::from_derive_input(input)?;
    let tagged = stated.tagged(&input.ident)?;
    let VariantsEnum {
        tag,
        derive,
        crate_tag,
        const_str,
        spelled,
    } = stated;
    let SealedIn { on, reach, .. } = SealedIn::from_derive_input(input)?;
    let ident = &input.ident;
    let vis = &input.vis;
    let tag_vis = if crate_tag.is_present() {
        quote!(pub(crate))
    } else {
        quote!(#vis)
    };
    let tag = match tag {
        Some(Override::Explicit(tag)) => tag,
        Some(Override::Inherit) | None => format_ident!("{ident}Tag"),
    };
    let (params, args, bounds) = input.generics.split_for_impl();
    let sealed = Sealed {
        on: on.as_ref(),
        vis: match (&on, reach) {
            (Some(_), Some(reach)) => quote!(#reach),
            (Some(_), None) => quote!(pub),
            (None, _) => quote!(#vis),
        },
    };
    let owner = sealed.on.unwrap_or(ident);
    let variants = variants(input, "Variants")?;
    let mut methods = Vec::new();
    let mut names = Vec::new();
    let mut spelling = Vec::new();
    for (path, variant) in &variants {
        let attrs = VariantsVariant::from_attributes(&variant.attrs)?;
        if !tagged
            && spelled.is_none()
            && let Some(ref name) = attrs.name
        {
            return Err(Error::new_spanned(
                name,
                "`name` names a tag or spelled variant, and this enum has neither",
            ));
        }
        if spelled.is_some() {
            spelling.push(spelled_variant(path, variant, attrs.name.as_ref())?);
        }
        names.push((&variant.ident, attrs.name));
        if let Some(project) = &attrs.project {
            methods.push(projection(&sealed, (path, variant), project)?);
        }
    }
    let tag_derives = (&derive[..], const_str.is_present());
    let spelled = match &spelled {
        Some(spelled) => spelled_enum(input, &tag, spelled, &spelling)?,
        None => Tokens::new(),
    };
    let tagging = tagged.then(|| tagging(input, (&tag, &tag_vis), tag_derives, &names));
    let projections = (!methods.is_empty()).then(|| {
        quote! {
            #[automatically_derived]
            impl #params #owner #args #bounds {
                #(#methods)*
            }
        }
    });
    Ok(quote! {
        #tagging

        #projections
        #spelled
    })
}

/// The variant at `path` as its enum's spelling shows it: its word, `name`
/// or its own in snake case, and its one payload where it holds one.
fn spelled_variant<'d>(
    path: &Tokens,
    variant: &'d syn::Variant,
    name: Option<&LitStr>,
) -> Result<SpelledVariant<'d>, Error> {
    let payload = match variant.fields.iter().collect::<Vec<_>>().as_slice() {
        [] => None,
        [field] => Some((variant.fields.members().next(), &field.ty)),
        _ => {
            return Err(Error::new_spanned(
                variant,
                "a spelled variant holds one payload or none",
            ));
        }
    };
    let (word, word_span) = match name {
        Some(lit) => (lit.value(), lit.span()),
        None => (snake(&variant.ident), variant.ident.span()),
    };
    Ok(SpelledVariant {
        path: path.clone(),
        word,
        word_span,
        name: &variant.ident,
        payload: payload.and_then(|(member, ty)| Some((member?, ty))),
    })
}

/// Where the projections are written: on the newtype the enum is
/// sealed in, at its reach, or on the enum itself.
struct Sealed<'d> {
    on: Option<&'d Ident>,
    vis: Tokens,
}

impl Sealed<'_> {
    /// The enum within `self`, by reference.
    fn inner(&self) -> Tokens {
        if self.on.is_some() {
            quote!(&self.0)
        } else {
            quote!(self)
        }
    }
}

/// The tag enum and `tag()`, which gives a value's tag.
fn tagging(
    input: &DeriveInput,
    (tag, tag_vis): (&Ident, &Tokens),
    tag_derives: (&[syn::Path], bool),
    names: &[(&Ident, Option<LitStr>)],
) -> Tokens {
    let ident = &input.ident;
    let (params, args, bounds) = input.generics.split_for_impl();
    let tag_enum = tag_enum(input, (tag, tag_vis), tag_derives, names);
    let tag_arms = names
        .iter()
        .map(|(name, _)| quote!(#ident::#name { .. } => #tag::#name));
    quote! {
        #tag_enum

        #[automatically_derived]
        impl #params #ident #args #bounds {
            /// Which variant the value is.
            #[must_use]
            #tag_vis const fn tag(&self) -> #tag {
                match self {
                    #(#tag_arms,)*
                }
            }
        }
    }
}

/// The enum `tag` of a variant for each of the enum's. Its names, the
/// variant's in snake case unless `#[variants(name = "...")]` gives one,
/// its read back from them, its list in the order of the variants and,
/// where `const_str` asks, its `const fn into_str` are strum's.
fn tag_enum(
    input: &DeriveInput,
    (tag, vis): (&Ident, &Tokens),
    (derives, const_str): (&[syn::Path], bool),
    names: &[(&Ident, Option<LitStr>)],
) -> Tokens {
    let ident = &input.ident;
    let const_str = const_str.then(|| quote!(const_into_str,));
    let words = format!("{} tag", snake(ident).replace('_', " "));
    let variants = names.iter().map(|(name, shown)| {
        let doc = format!("`{ident}::{name}`.");
        let shown = shown.as_ref().map(|shown| {
            let text = shown.value();
            quote!(#[strum(serialize = #text)])
        });
        quote!(#[doc = #doc] #shown #name)
    });
    let doc = format!("Which variant of `{ident}` a value is.");
    quote! {
        #[doc = #doc]
        #[derive(
            Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug,
            ::fair_base::__derived::strum::Display, ::fair_base::__derived::strum::EnumString,
            ::fair_base::__derived::strum::IntoStaticStr, ::fair_base::__derived::strum::VariantArray
            #(, #derives)*
        )]
        #[strum(
            crate = "::fair_base::__derived::strum",
            serialize_all = "snake_case",
            #const_str
            parse_err_ty = ::fair_base::Unparsed,
            parse_err_fn = #tag::unparsed
        )]
        #vis enum #tag {
            #(#variants,)*
        }

        #[automatically_derived]
        impl #tag {
            /// That `text` names no tag.
            fn unparsed(text: &str) -> ::fair_base::Unparsed {
                ::fair_base::Unparsed::new(#words, text)
            }
        }
    }
}

/// `as_v` for a single-field variant at `path`, or `is_v` for a unit variant.
/// Copied, `as_v` gives the one payload by value.
fn projection(
    sealed: &Sealed<'_>,
    (path, variant): (&Tokens, &syn::Variant),
    project: &Project,
) -> Result<Tokens, Error> {
    let vis = match &project.reach {
        Some(reach) => quote!(#reach),
        None => sealed.vis.clone(),
    };
    let (vis, name, inner) = (&vis, &variant.ident, sealed.inner());
    let fields = &variant.fields;
    if fields.is_empty() {
        if project.given == Given::Copied {
            return Err(Error::new_spanned(
                variant,
                "`project(copied)` is for a single-field variant",
            ));
        }
        let is_ = format_ident!("is_{}", snake(name));
        let doc = format!("Whether the value is `{name}`.");
        let pat = match fields {
            syn::Fields::Unit => quote!(#path),
            syn::Fields::Unnamed(_) => quote!(#path()),
            syn::Fields::Named(_) => quote!(#path {}),
        };
        return Ok(quote! {
            #[doc = #doc]
            #[must_use]
            #vis const fn #is_(&self) -> bool {
                ::core::matches!(#inner, #pat)
            }
        });
    }
    let types: Vec<&Type> = fields.iter().map(|f| &f.ty).collect();
    let [ty] = types.as_slice() else {
        return Err(Error::new_spanned(
            variant,
            "`project` is for a unit or single-field variant",
        ));
    };
    let members: Vec<_> = fields.members().collect();
    let parts = bindings(fields);
    let (out, given) = match project.given {
        Given::Copied => (quote!(#ty), quote!(*#(#parts)*)),
        Given::ByRef => (quote!(&#ty), quote!(#(#parts)*)),
    };
    let as_ = format_ident!("as_{}", snake(name));
    let doc = format!("What the value holds, where it is `{name}`.");
    Ok(quote! {
        #[doc = #doc]
        #[must_use]
        #vis const fn #as_(&self) -> ::core::option::Option<#out> {
            if let #path { #(#members: #parts),* } = #inner {
                ::core::option::Option::Some(#given)
            } else {
                ::core::option::Option::None
            }
        }
    })
}
