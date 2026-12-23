//! The `facts` attribute: a trait of facts asked of each variant through
//! the dispatch `Is` or `Visit` writes.

use darling::FromMeta;
use darling::ast::NestedMeta;
use darling::util::Flag;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::visit_mut::{self, VisitMut};
use syn::{Error, Ident, Type};

use crate::is::reading_module;
use crate::saved::{Shown, saved_form};
use crate::shared::{method_of, snake};

/// Whose facts the trait states.
#[derive(FromMeta)]
pub(crate) enum FactsOf {
    /// Each variant's own type states them, of an enum that derives `Is`.
    Of(syn::Path),
    /// Each variant's payload states them, of an enum that derives `Visit`.
    PayloadOf(syn::Path),
}

/// What `#[facts(...)]` says: whose facts the trait states, and, for a
/// trait with a name, whether the enum writes its own phrase.
pub(crate) struct Facts {
    of: FactsOf,
    phrased: Flag,
}

pub(crate) fn facts_of(attr: Tokens) -> Result<Facts, Error> {
    let mut items = NestedMeta::parse_meta_list(attr)?;
    let phrased = (items.iter()).position(
        |item| matches!(item, NestedMeta::Meta(syn::Meta::Path(path)) if path.is_ident("phrased")),
    );
    let phrased = Flag::from(phrased.map(|at| items.remove(at)).is_some());
    Ok(Facts {
        of: FactsOf::from_list(&items)?,
        phrased,
    })
}

/// `ty` with each elided lifetime of a reference, and each `'_`, made `'__a`.
fn lifetimed(ty: &Type) -> Type {
    struct Lifetimes;
    impl VisitMut for Lifetimes {
        fn visit_type_reference_mut(&mut self, reference: &mut syn::TypeReference) {
            if reference.lifetime.is_none() {
                reference.lifetime = Some(syn::parse_quote!('__a));
            }
            visit_mut::visit_type_reference_mut(self, reference);
        }

        fn visit_lifetime_mut(&mut self, lifetime: &mut syn::Lifetime) {
            if lifetime.ident == "_" {
                *lifetime = syn::parse_quote!('__a);
            }
        }
    }
    let mut ty = ty.clone();
    Lifetimes.visit_type_mut(&mut ty);
    ty
}

/// The path of the enum's reading `trait_name` in the module beside it:
/// `VariantFacts` where `Is` writes it, `PayloadFacts` where `Visit` does.
fn reading_of(of: &syn::Path, trait_name: &str) -> Result<Tokens, Error> {
    let mut reading = of.clone();
    let Some(last) = reading.segments.last_mut() else {
        return Err(Error::new_spanned(of, "`of` names the enum"));
    };
    last.ident = reading_module(&last.ident);
    last.arguments = syn::PathArguments::None;
    let trait_name = format_ident!("{trait_name}");
    Ok(quote!(#reading::#trait_name))
}

pub(crate) fn expand_facts(facts: &Facts, item: &syn::ItemTrait) -> Result<Tokens, Error> {
    let of = match &facts.of {
        FactsOf::Of(of) => of,
        FactsOf::PayloadOf(of) if !facts.phrased.is_present() => {
            return expand_value_facts(of, item, &reading_of(of, "PayloadFacts")?);
        }
        FactsOf::PayloadOf(of) => {
            return Err(Error::new_spanned(
                of,
                "`phrased` is for a trait of facts with a name, by `of`",
            ));
        }
    };
    let phrased = facts.phrased;
    let reading = reading_of(of, "VariantFacts")?;
    let facts = &item.ident;
    let mut methods = Vec::new();
    for fact in &item.items {
        methods.push(match fact {
            syn::TraitItem::Const(fact) => {
                let (name, ty) = (&fact.ident, &fact.ty);
                let docs = fact.attrs.iter().filter(|a| a.path().is_ident("doc"));
                let method = method_of(name);
                quote! {
                    #(#docs)*
                    #[must_use]
                    pub fn #method(self) -> #ty {
                        struct ConstFact;
                        impl #reading for ConstFact {
                            type Out = #ty;
                            fn read<K: #facts>(self) -> #ty {
                                K::#name
                            }
                        }
                        self.read_facts(ConstFact)
                    }
                }
            }
            syn::TraitItem::Fn(fact) => fact_fn(fact, facts, &reading)?,
            syn::TraitItem::Type(_) => continue,
            _ => {
                return Err(Error::new_spanned(
                    fact,
                    "a trait of facts holds consts, fns and types",
                ));
            }
        });
    }
    // The accessor `name` is the name, from `const NAME` or a `fn name()` of the trait.
    let has_name = item.items.iter().any(|fact| match fact {
        syn::TraitItem::Const(fact) => fact.ident == "NAME",
        syn::TraitItem::Fn(fact) => fact.sig.ident == "name" && fact.sig.inputs.is_empty(),
        _ => false,
    });
    if phrased.is_present() && !has_name {
        return Err(Error::new(
            phrased.span(),
            "`phrased` is for a trait of facts with `const NAME` or `fn name()`",
        ));
    }
    let named = has_name.then(|| named(of, phrased));
    Ok(quote! {
        #item

        // Each accessor reaches as far as the enum does, whatever the trait's own reach.
        #[automatically_derived]
        #[allow(unreachable_pub)]
        impl #of {
            #(#methods)*
        }

        #named
    })
}

/// What the fact `NAME` gives an enum of facts: its word is its name, which
/// it is saved as and which reads back as its variant, through `E::EVERY`,
/// the list of every value `Is` writes where the enum is `named`. It shows
/// as its name, unless `phrased`.
fn named(of: &syn::Path, phrased: Flag) -> Tokens {
    let words =
        (of.segments.last()).map_or_else(String::new, |last| snake(&last.ident).replace('_', " "));
    let saved = saved_form(&quote!(#of), &syn::Generics::default(), Shown::of(phrased));
    quote! {
        /// Its name.
        #[automatically_derived]
        impl ::fair_base::Word for #of {
            fn word(&self) -> impl ::core::fmt::Display + '_ {
                self.name()
            }
        }

        #saved

        #[automatically_derived]
        impl ::core::str::FromStr for #of {
            type Err = ::fair_base::Unparsed;

            fn from_str(name: &str) -> ::core::result::Result<#of, ::fair_base::Unparsed> {
                (<#of>::EVERY.iter().copied())
                    .find(|value| value.name() == name)
                    .ok_or_else(|| ::fair_base::Unparsed::new(#words, name))
            }
        }
    }
}

/// The facts of an enum whose variants hold payloads: the enum implements
/// the trait, each fact asked of the variant's payload. Every fact is a fn
/// of `&self`, since an enum states no fact apart from its value.
fn expand_value_facts(
    of: &syn::Path,
    item: &syn::ItemTrait,
    reading: &Tokens,
) -> Result<Tokens, Error> {
    let facts = &item.ident;
    let mut methods = Vec::new();
    for fact in &item.items {
        let syn::TraitItem::Fn(fact) = fact else {
            return Err(Error::new_spanned(
                fact,
                "a fact asked of a payload is a fn of `&self`",
            ));
        };
        let sig = &fact.sig;
        let by_ref = matches!(
            sig.receiver(),
            Some(syn::Receiver {
                kind: syn::ReceiverKind::Reference(_, _, None),
                ..
            })
        );
        if !by_ref {
            return Err(Error::new_spanned(
                sig,
                "a fact asked of a payload is a fn of `&self`",
            ));
        }
        let carried = Carried::of(sig)?;
        let name = &sig.ident;
        let (args, types, index) = (&carried.args, &carried.types, carried.index());
        let (holder, out, out_held) = (&carried.holder, &carried.out, &carried.out_held);
        let lifetimes = &carried.lifetimes;
        methods.push(quote! {
            fn #name<#(#lifetimes),*>(&self, #(#args: #types),*) -> #out {
                #holder
                impl<'__a, #(#lifetimes),*> #reading for Fact<'__a, #(#lifetimes),*> {
                    type Out = #out_held;
                    fn read<K: #facts>(self, value: &K) -> #out_held {
                        #facts::#name(value, #(self.#index),*)
                    }
                }
                self.visit(Fact(#(#args,)* ::core::marker::PhantomData))
            }
        });
    }
    Ok(quote! {
        #item

        #[automatically_derived]
        impl #facts for #of {
            #(#methods)*
        }
    })
}

/// A fact's arguments carried to the type that states it, in a struct
/// `Fact` over one lifetime, `'__a`, with what the fact gives there.
struct Carried<'s> {
    lifetimes: Vec<&'s syn::Lifetime>,
    args: Vec<&'s Ident>,
    types: Vec<&'s Type>,
    out: Tokens,
    out_held: Tokens,
    holder: Tokens,
}

impl<'s> Carried<'s> {
    fn of(sig: &'s syn::Signature) -> Result<Carried<'s>, Error> {
        if sig.generics.type_params().next().is_some() {
            return Err(Error::new_spanned(
                sig,
                "a fact's fn takes no type parameter",
            ));
        }
        let lifetimes: Vec<_> = sig.generics.lifetimes().map(|l| &l.lifetime).collect();
        let mut args = Vec::new();
        let mut types = Vec::new();
        for input in &sig.inputs {
            let syn::FnArg::Typed(given) = input else {
                continue;
            };
            let syn::Pat::Ident(arg) = &*given.pat else {
                return Err(Error::new_spanned(
                    &given.pat,
                    "a fact's argument is a name",
                ));
            };
            args.push(&arg.ident);
            types.push(&*given.ty);
        }
        let (out, out_held) = match &sig.output {
            syn::ReturnType::Default => (quote!(()), quote!(())),
            syn::ReturnType::Type(_, ty) => {
                let held = lifetimed(ty);
                (quote!(#ty), quote!(#held))
            }
        };
        let held = types.iter().map(|ty| lifetimed(ty));
        let holder = quote! {
            struct Fact<'__a, #(#lifetimes),*>(#(#held,)* ::core::marker::PhantomData<&'__a ()>);
        };
        Ok(Carried {
            lifetimes,
            args,
            types,
            out,
            out_held,
            holder,
        })
    }

    /// The fields that hold the arguments.
    fn index(&self) -> impl Iterator<Item = syn::Index> + use<> {
        (0..self.args.len()).map(syn::Index::from)
    }
}

/// The accessor of a fact asked through a fn: its arguments are carried to
/// the variant's type.
fn fact_fn(fact: &syn::TraitItemFn, facts: &Ident, reading: &Tokens) -> Result<Tokens, Error> {
    let sig = &fact.sig;
    if sig.receiver().is_some() {
        return Err(Error::new_spanned(sig, "a fact's fn takes no `self`"));
    }
    let carried = Carried::of(sig)?;
    let name = &sig.ident;
    let (args, types, index) = (&carried.args, &carried.types, carried.index());
    let (holder, out, out_held) = (&carried.holder, &carried.out, &carried.out_held);
    let lifetimes = &carried.lifetimes;
    let docs = fact.attrs.iter().filter(|a| a.path().is_ident("doc"));
    Ok(quote! {
        #(#docs)*
        pub fn #name<#(#lifetimes),*>(self, #(#args: #types),*) -> #out {
            #holder
            impl<'__a, #(#lifetimes),*> #reading for Fact<'__a, #(#lifetimes),*> {
                type Out = #out_held;
                fn read<K: #facts>(self) -> #out_held {
                    K::#name(#(self.#index),*)
                }
            }
            self.read_facts(Fact(#(#args,)* ::core::marker::PhantomData))
        }
    })
}
