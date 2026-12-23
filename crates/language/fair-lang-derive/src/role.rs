//! The expansion of the derive of `fair_names::marks::Role`: a closed list
//! of roles, each a word, read from the declarations of std that carry
//! `given <word>`.

use proc_macro2::{Ident, Span, TokenStream as Tokens};
use quote::{format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Error, Fields};

use crate::own::{is_name, snake};

/// Known declaration kinds accepted in `#[role(<kind>, ...)]`, matching
/// `fair_names::symbols::SymbolKind`.
const ROLE_KINDS: &[(&str, &str)] = &[
    ("module", "Module"),
    ("section", "Section"),
    ("record", "Record"),
    ("enum", "Enum"),
    ("variant", "Variant"),
    ("subset", "Subset"),
    ("field", "Field"),
    ("alias", "Alias"),
    ("unit", "Unit"),
    ("const", "Const"),
    ("var", "Var"),
    ("fn", "Fn"),
    ("effect", "Effect"),
    ("machine", "Machine"),
    ("rule", "Rule"),
    ("interface", "Interface"),
    ("op", "Op"),
    ("provision", "Provision"),
    ("answer", "Answer"),
    ("component", "Component"),
    ("value", "Value"),
    ("type_param", "TypeParam"),
    ("param", "Param"),
    ("each", "Each"),
    ("ranged", "Ranged"),
    ("bind", "Bind"),
    ("form_name", "FormName"),
];

/// A validated declaration kind from `#[role(<kind>, ...)]`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct RoleKind {
    pascal: &'static str,
}

impl RoleKind {
    fn from_ident(ident: &Ident) -> Option<RoleKind> {
        let name = ident.to_string();
        ROLE_KINDS
            .iter()
            .find(|(word, _)| *word == name)
            .map(|(_, pascal)| RoleKind { pascal })
    }

    fn id_ty(self, span: Span) -> Ident {
        format_ident!("{}Id", self.pascal, span = span)
    }
}

/// Role options shared between enum defaults and variant overrides.
#[derive(Clone, Copy)]
struct RoleSpec {
    kind: Option<(RoleKind, Span)>,
    many: bool,
    optional: bool,
}

/// Enum-level `#[role(...)]` options, including whether to generate the
/// `<Ident>s<'m>` lookup struct.
struct EnumSpec {
    defaults: RoleSpec,
    find: bool,
}

/// Finds the single `#[role(..)]` attribute on `attrs`, if any.
fn role_attr(attrs: &[Attribute]) -> Result<Option<&Attribute>, Error> {
    let mut found = attrs.iter().filter(|a| a.path().is_ident("role"));
    let Some(attr) = found.next() else {
        return Ok(None);
    };
    if let Some(second) = found.next() {
        return Err(Error::new_spanned(
            second,
            "one `#[role(..)]` to a variant or an enum",
        ));
    }
    Ok(Some(attr))
}

/// Parses enum-level `#[role(..)]` options.
fn parse_enum_spec(attrs: &[Attribute]) -> Result<EnumSpec, Error> {
    let mut out = EnumSpec {
        defaults: RoleSpec {
            kind: None,
            many: false,
            optional: false,
        },
        find: false,
    };
    let Some(attr) = role_attr(attrs)? else {
        return Ok(out);
    };
    let mut seen_kind = false;
    attr.parse_nested_meta(|meta| {
        if !meta.input.is_empty() && !meta.input.peek(syn::Token![,]) {
            return Err(meta.error("`#[role(..)]` flags take no arguments"));
        }
        let Some(ident) = meta.path.get_ident() else {
            return Err(meta.error("expected a role kind or flag identifier"));
        };
        if ident == "many" {
            if out.defaults.many {
                return Err(meta.error("duplicate `many` in `#[role(..)]`"));
            }
            out.defaults.many = true;
        } else if ident == "optional" {
            if out.defaults.optional {
                return Err(meta.error("duplicate `optional` in `#[role(..)]`"));
            }
            out.defaults.optional = true;
        } else if ident == "find" {
            if out.find {
                return Err(meta.error("duplicate `find` in `#[role(..)]`"));
            }
            out.find = true;
        } else if let Some(kind) = RoleKind::from_ident(ident) {
            if seen_kind {
                return Err(meta.error("duplicate role kind in `#[role(..)]`"));
            }
            seen_kind = true;
            out.defaults.kind = Some((kind, ident.span()));
        } else {
            return Err(meta.error(format!(
                "unknown `#[role(..)]` option `{ident}`; expected a declaration kind, `many`, `optional`, or `find`"
            )));
        }
        Ok(())
    })?;
    Ok(out)
}

/// Parses variant-level `#[role(..)]` options over `defaults`, returning the
/// resolved spec and any explicit `word = "..."` override.
fn parse_variant_spec(
    attrs: &[Attribute],
    defaults: RoleSpec,
) -> Result<(RoleSpec, Option<(String, Span)>), Error> {
    let mut out = defaults;
    let mut word: Option<(String, Span)> = None;
    let Some(attr) = role_attr(attrs)? else {
        return Ok((out, word));
    };
    let mut seen_kind = false;
    let mut seen_many = false;
    let mut seen_optional = false;
    attr.parse_nested_meta(|meta| {
        let Some(ident) = meta.path.get_ident() else {
            return Err(meta.error("expected a role kind or flag identifier"));
        };
        if ident == "word" {
            if word.is_some() {
                return Err(meta.error("duplicate `word` in `#[role(..)]`"));
            }
            let value = meta.value()?;
            let lit: syn::LitStr = value.parse()?;
            word = Some((lit.value(), lit.span()));
            return Ok(());
        }
        if !meta.input.is_empty() && !meta.input.peek(syn::Token![,]) {
            return Err(meta.error("`#[role(..)]` flags take no arguments"));
        }
        if ident == "many" {
            if seen_many {
                return Err(meta.error("duplicate `many` in `#[role(..)]`"));
            }
            seen_many = true;
            out.many = true;
        } else if ident == "optional" {
            if seen_optional {
                return Err(meta.error("duplicate `optional` in `#[role(..)]`"));
            }
            seen_optional = true;
            out.optional = true;
        } else if ident == "find" {
            return Err(meta.error("`find` is only allowed on the enum `#[role(..)]`, not on a variant"));
        } else if let Some(kind) = RoleKind::from_ident(ident) {
            if seen_kind {
                return Err(meta.error("duplicate role kind in `#[role(..)]`"));
            }
            seen_kind = true;
            out.kind = Some((kind, ident.span()));
        } else {
            return Err(meta.error(format!(
                "unknown `#[role(..)]` option `{ident}`; expected a declaration kind, `many`, `optional`, or `word = \"...\"`"
            )));
        }
        Ok(())
    })?;
    Ok((out, word))
}

/// One role of a vocabulary, for generated typed readers and `#[role(find)]`:
/// its field/method ident and parsed variant metadata.
struct RoleField<'a> {
    field: Ident,
    variant: ParsedVariant<'a>,
}

/// The struct of the declarations of a model that fill each role of
/// `ident`, one handle a field, and the one `find` that builds it: a
/// required role is a handle, an optional one an `Option`, and one many fill
/// a `Vec`.
fn found(ident: &Ident, vis: &syn::Visibility, held: &[RoleField<'_>]) -> Result<Tokens, Error> {
    if held.is_empty() {
        return Err(Error::new_spanned(
            ident,
            "`#[role(find)]` requires an enum with at least one variant",
        ));
    }
    let structs = format_ident!("{}s", ident);
    let declared = quote!(::fair_sema::model::declared::Declared);
    let kinds = quote!(::fair_sema::model::declared::kind);
    let mut fields = Vec::new();
    let mut reads = Vec::new();
    for item in held {
        let field = &item.field;
        let kind = &item.variant.kind;
        let kind = quote!(#kinds::#kind);
        if item.variant.many {
            fields.push(quote!(pub(crate) #field: ::std::vec::Vec<#declared<'m, #kind>>));
            reads.push(
                quote!(#field: #ident::#field(roles.given()).map(|id| roles.handle(id)).collect()),
            );
        } else if item.variant.optional {
            fields.push(quote!(pub(crate) #field: ::core::option::Option<#declared<'m, #kind>>));
            reads.push(quote!(#field: #ident::#field(roles.given()).map(|id| roles.handle(id))));
        } else {
            fields.push(quote!(pub(crate) #field: #declared<'m, #kind>));
            reads.push(quote!(#field: roles.handle(#ident::#field(roles.given()))));
        }
    }
    let doc = format!("The declarations of a model that fill each role of `{ident}`.");
    Ok(quote! {
        #[doc = #doc]
        #[derive(Clone, Debug)]
        #vis struct #structs<'m> {
            #(#fields,)*
        }

        impl<'m> #structs<'m> {
            /// The declarations of `model` that fill each role.
            ///
            /// # Errors
            /// A required role no declaration fills.
            #vis fn find(
                model: &'m ::fair_sema::model::Modelled,
            ) -> ::core::result::Result<Self, ::fair_names::standard::StdError> {
                let roles = model.roles::<#ident>()?;
                ::core::result::Result::Ok(Self {
                    #(#reads,)*
                })
            }
        }
    })
}

/// Typed per-variant readers on `ident`, generated from each variant's kind,
/// `many`, and `optional` flags so callers never state a role's kind twice.
fn readers(ident: &Ident, vis: &syn::Visibility, held: &[RoleField<'_>]) -> Tokens {
    if held.is_empty() {
        return Tokens::new();
    }
    let mut methods = Vec::new();
    for item in held {
        let field = &item.field;
        let (name, id_ty, word) = (item.variant.name, &item.variant.id_ty, &item.variant.word);
        let id = quote!(::fair_names::symbols::#id_ty);
        if item.variant.many {
            let doc = format!("Each declaration that fills the role `{word}`.");
            methods.push(quote! {
                #[doc = #doc]
                #vis fn #field(
                    given: &::fair_names::marks::Given<Self>,
                ) -> impl ::core::iter::Iterator<Item = #id> + '_ {
                    given.read_each(Self::#name)
                }
            });
        } else if item.variant.optional {
            let doc =
                format!("The declaration that fills the optional role `{word}`, where one does.");
            methods.push(quote! {
                #[doc = #doc]
                #[must_use]
                #vis fn #field(
                    given: &::fair_names::marks::Given<Self>,
                ) -> ::core::option::Option<#id> {
                    given.read_opt(Self::#name)
                }
            });
        } else {
            let doc = format!("The declaration that fills the required role `{word}`.");
            methods.push(quote! {
                #[doc = #doc]
                #[must_use]
                #vis fn #field(
                    given: &::fair_names::marks::Given<Self>,
                ) -> #id {
                    given.read_one(Self::#name)
                }
            });
        }
    }
    quote! {
        #[automatically_derived]
        impl #ident {
            #(#methods)*
        }
    }
}

/// Parsed metadata for one variant of a `Role` enum.
struct ParsedVariant<'a> {
    name: &'a Ident,
    word: String,
    role_kind: RoleKind,
    kind: Ident,
    id_ty: Ident,
    many: bool,
    optional: bool,
}

/// Parses every variant of `data` against the enum-level `defaults`.
fn parse_variants(
    data: &syn::DataEnum,
    defaults: RoleSpec,
) -> Result<Vec<ParsedVariant<'_>>, Error> {
    let mut parsed = Vec::with_capacity(data.variants.len());
    for variant in &data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(Error::new_spanned(
                variant,
                "each variant of a `Role` holds nothing",
            ));
        }
        let name = &variant.ident;
        let (own, word_override) = parse_variant_spec(&variant.attrs, defaults)?;
        let (word, word_span) = match word_override {
            Some((word, span)) => (word, span),
            None => (snake(&name.to_string()), name.span()),
        };
        if !is_name(&word) {
            return Err(Error::new(
                word_span,
                format!("role `{name}` spells `{word}`, which is not a valid `.fair` identifier"),
            ));
        }
        if parsed
            .iter()
            .any(|seen: &ParsedVariant<'_>| seen.word == word)
        {
            return Err(Error::new(
                word_span,
                format!("duplicate role word `{word}` on `{name}`"),
            ));
        }
        let Some((role_kind, kind_span)) = own.kind else {
            return Err(Error::new_spanned(
                variant,
                "this role needs a kind: `#[role(record)]`",
            ));
        };
        let kind = Ident::new(role_kind.pascal, kind_span);
        let id_ty = role_kind.id_ty(kind_span);
        parsed.push(ParsedVariant {
            name,
            word,
            role_kind,
            kind,
            id_ty,
            many: own.many,
            optional: own.optional,
        });
    }
    Ok(parsed)
}

/// Validates and converts each parsed variant into a `RoleField` entry whose field
/// and method ident is checked not to be a Rust keyword.
fn to_held(parsed: Vec<ParsedVariant<'_>>) -> Result<Vec<RoleField<'_>>, Error> {
    let mut held = Vec::with_capacity(parsed.len());
    for variant in parsed {
        let field: Ident = syn::parse_str(&variant.word).map_err(|_| {
            Error::new_spanned(
                variant.name,
                format!(
                    "role `{}` spells `{}`, which is a Rust keyword and cannot name a field or method",
                    variant.name, variant.word
                ),
            )
        })?;
        held.push(RoleField { field, variant });
    }
    Ok(held)
}

pub(crate) fn role(input: &DeriveInput) -> Result<Tokens, Error> {
    let ident = &input.ident;
    let vis = &input.vis;
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "`Role` cannot be derived for a generic enum",
        ));
    }
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(ident, "`Role` is derived for an enum"));
    };
    let all = parse_enum_spec(&input.attrs)?;
    let parsed = parse_variants(data, all.defaults)?;
    let names: Vec<_> = parsed.iter().map(|v| v.name).collect();
    let rows: Vec<_> = parsed
        .iter()
        .map(|v| {
            let (word, kind, many, optional) = (&v.word, &v.kind, v.many, v.optional);
            quote! {
                ::fair_names::marks::Word::new(
                    #word,
                    ::fair_names::symbols::SymbolKind::#kind,
                    #many,
                    #optional,
                )
            }
        })
        .collect();
    let words: Vec<_> = parsed
        .iter()
        .map(|v| {
            let (name, word) = (v.name, &v.word);
            quote!(#ident::#name => #word)
        })
        .collect();

    let uniform_id = parsed.first().and_then(|first| {
        let same_kind = parsed
            .iter()
            .all(|v| v.role_kind == first.role_kind && !v.many && !v.optional);
        same_kind.then(|| first.id_ty.clone())
    });

    let uniform_impl = uniform_id.as_ref().map_or_else(Tokens::new, |id_ty| {
        quote! {
            #[automatically_derived]
            impl ::fair_names::marks::UniformRole for #ident {
                type Id = ::fair_names::symbols::#id_ty;
            }
        }
    });

    let needs_readers = all.find || uniform_id.is_none();
    let held = if needs_readers {
        to_held(parsed)?
    } else {
        Vec::new()
    };
    let found = if all.find {
        found(ident, vis, &held)?
    } else {
        Tokens::new()
    };
    let readers = if needs_readers {
        readers(ident, vis, &held)
    } else {
        Tokens::new()
    };

    Ok(quote! {
        #found

        #readers

        #uniform_impl

        #[automatically_derived]
        impl ::fair_names::marks::Role for #ident {
            const WORDS: ::fair_names::marks::Words = ::fair_names::marks::Words::new(&[#(#rows),*]);

            const ALL: &'static [Self] = &[#(#ident::#names),*];

            fn word(self) -> &'static str {
                match self {
                    #(#words,)*
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use syn::DeriveInput;

    use super::role;

    #[test]
    fn keyword_role_word_is_refused_with_compile_error_naming_the_role() {
        let input: DeriveInput = syn::parse_quote! {
            #[role(record, find)]
            enum Bad {
                Fn,
            }
        };
        let err = role(&input).expect_err("keyword role word should fail");
        let text = err.to_string();
        assert!(text.contains("Fn"), "error should name role: {text}");
        assert!(text.contains("fn"), "error should name keyword: {text}");
    }

    #[test]
    fn keyword_role_word_on_optional_role_is_refused_with_compile_error() {
        let input: DeriveInput = syn::parse_quote! {
            #[role(fn, optional)]
            enum BadOpt {
                Fn,
            }
        };
        let err = role(&input).expect_err("keyword role word should fail");
        let text = err.to_string();
        assert!(text.contains("Fn"), "error should name role: {text}");
    }

    #[test]
    fn unknown_role_flag_is_refused() {
        let input: DeriveInput = syn::parse_quote! {
            #[role(record, optinal)]
            enum BadFlag {
                Item,
            }
        };
        let err = role(&input).expect_err("unknown flag should fail");
        assert!(err.to_string().contains("optinal"));
    }

    #[test]
    fn duplicate_role_kind_is_refused() {
        let input: DeriveInput = syn::parse_quote! {
            #[role(record, field)]
            enum DupKind {
                Item,
            }
        };
        let err = role(&input).expect_err("duplicate kind should fail");
        assert!(err.to_string().contains("duplicate role kind"));
    }

    #[test]
    fn find_on_variant_is_refused() {
        let input: DeriveInput = syn::parse_quote! {
            enum BadFind {
                #[role(record, find)]
                Item,
            }
        };
        let err = role(&input).expect_err("find on variant should fail");
        assert!(err.to_string().contains("find"));
    }

    #[test]
    fn duplicate_role_word_and_empty_find_are_refused_and_visibility_preserved() {
        let dup: DeriveInput = syn::parse_quote! {
            #[role(record)]
            enum DupWord {
                Alpha,
                #[role(word = "alpha")]
                Beta,
            }
        };
        assert!(
            role(&dup)
                .expect_err("dup word")
                .to_string()
                .contains("duplicate role word")
        );

        let empty_find: DeriveInput = syn::parse_quote! {
            #[role(record, find)]
            enum EmptyFind {}
        };
        assert!(
            role(&empty_find)
                .expect_err("empty find")
                .to_string()
                .contains("at least one variant")
        );

        let crate_vis: DeriveInput = syn::parse_quote! {
            #[role(record, find)]
            pub(crate) enum CrateRoles {
                Item,
            }
        };
        let expanded = role(&crate_vis).expect("valid crate vis").to_string();
        assert!(
            expanded.contains("pub (crate) struct CrateRoless"),
            "{expanded}"
        );

        // MapParts preserves lifetime and const generic arguments in `type Out`.
        let with_lt: DeriveInput = syn::parse_quote! {
            struct Wrap<'a, const N: usize, V> {
                v: V,
                _r: &'a [u8; N],
            }
        };
        let mapped = crate::base::expand_map_parts(&with_lt)
            .expect("map_parts")
            .to_string();
        assert!(
            mapped.contains("type Out = Wrap < 'a , N , __W >"),
            "{mapped}"
        );

        // Group, OwnEnum, and Choice reject generic enums; OwnEnum rejects duplicate words.
        let gen_group: DeriveInput = syn::parse_quote! { enum G<T> { A(T) } };
        assert!(crate::sema::group(&gen_group).is_err());
        let unit_group: DeriveInput = syn::parse_quote! { enum U { A } };
        assert!(crate::sema::group(&unit_group).is_err());

        let gen_own: DeriveInput = syn::parse_quote! { enum O<T> { A } };
        assert!(crate::own::own_enum(&gen_own).is_err());

        let gen_choice: DeriveInput = syn::parse_quote! {
            #[choice(Store, Shape)]
            enum C<T> { #[arm(a)] A(T) }
        };
        assert!(crate::syntax::choice(&gen_choice).is_err());
    }
}
