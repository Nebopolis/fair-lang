//! The `Diagnosed`, `MapParts`, and language `Leaf` derives.

use proc_macro2::{Span, TokenStream as Tokens};
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::visit_mut::{self, VisitMut};
use syn::{
    Data, DeriveInput, Error, Fields, Generics, Ident, Type, WherePredicate, parse_quote,
    parse_quote_spanned,
};

/// A struct as one shape at `T`, or each variant of an enum at `T::V`.
struct Shape<'d> {
    path: Tokens,
    fields: &'d Fields,
}

fn shapes<'d>(input: &'d DeriveInput, derive: &str) -> Result<Vec<Shape<'d>>, Error> {
    let ident = &input.ident;
    match &input.data {
        Data::Struct(data) => Ok(vec![Shape {
            path: quote!(#ident),
            fields: &data.fields,
        }]),
        Data::Enum(data) => Ok((data.variants.iter())
            .map(|variant| {
                let name = &variant.ident;
                Shape {
                    path: quote!(#ident::#name),
                    fields: &variant.fields,
                }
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

/// The names `__part0`, `__part1`, ... for the fields of a shape.
fn bindings(fields: &Fields) -> Vec<Ident> {
    (0..fields.len())
        .map(|i| format_ident!("__part{i}"))
        .collect()
}

/// Whether `ty` is the type `ident` names, as `ident` or `Self`.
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
fn is_param(ty: &Type, param: &Ident) -> bool {
    let Type::Path(path) = ty else { return false };
    path.qself.is_none() && path.path.is_ident(param)
}

/// Whether `ty` is `Box` of the type parameter `param`.
fn boxes_param(ty: &Type, param: &Ident) -> bool {
    let Type::Path(path) = ty else { return false };
    let Some(last) = path.path.segments.last() else {
        return false;
    };
    let syn::PathArguments::AngleBracketed(args) = &last.arguments else {
        return false;
    };
    last.ident == "Box"
        && matches!(args.args.iter().collect::<Vec<_>>()[..],
            [syn::GenericArgument::Type(held)] if is_param(held, param))
}

/// `ty` with each type parameter of `by` made the type beside it,
/// including qualified projections `V::Assoc` where the replacement is an
/// identifier `__W`.
fn renamed(ty: &Type, by: &[(Ident, Type)]) -> Type {
    struct Renames<'b>(&'b [(Ident, Type)]);
    impl VisitMut for Renames<'_> {
        fn visit_type_mut(&mut self, ty: &mut Type) {
            if let Some((_, to)) = self.0.iter().find(|(from, _)| is_param(ty, from)) {
                *ty = to.clone();
                return;
            }
            if let Type::Path(path) = ty
                && path.qself.is_none()
                && path.path.leading_colon.is_none()
                && path.path.segments.len() > 1
                && let Some(first) = path.path.segments.first()
                && first.arguments.is_empty()
                && let Some((_, Type::Path(to_path))) =
                    self.0.iter().find(|(from, _)| *from == first.ident)
                && to_path.qself.is_none()
                && let Some(to_ident) = to_path.path.get_ident()
            {
                path.path.segments[0].ident = to_ident.clone();
            }
            visit_mut::visit_type_mut(self, ty);
        }
    }
    let mut ty = ty.clone();
    Renames(by).visit_type_mut(&mut ty);
    ty
}

/// Bounds each field type once, skipping recursive occurrences of the type
/// being derived and bare occurrences of its version parameter.
struct Bounds<'d> {
    of: &'d Ident,
    version: Option<&'d Ident>,
    generics: Generics,
}

impl<'d> Bounds<'d> {
    fn new(input: &'d DeriveInput, version: Option<&'d Ident>) -> Bounds<'d> {
        Bounds {
            of: &input.ident,
            version,
            generics: input.generics.clone(),
        }
    }

    fn field(&mut self, ty: &Type, bound: &dyn Fn(&Type) -> Tokens) {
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

    fn bound(&mut self, ty: &Type, bound: &Tokens) {
        let at = Span::call_site().located_at(ty.span());
        let predicate: WherePredicate = parse_quote_spanned!(at=> #ty: #bound);
        let predicates = &mut self.generics.make_where_clause().predicates;
        if !predicates.iter().any(|held| *held == predicate) {
            predicates.push(predicate);
        }
    }
}

/// Whether `#[parts(text)]` marks `field` as text.
fn is_text(field: &syn::Field) -> Result<bool, Error> {
    let mut text = false;
    for attr in &field.attrs {
        if !attr.path().is_ident("parts") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("text") {
                text = true;
                Ok(())
            } else {
                Err(meta.error("unknown `parts` flag; expected `text`"))
            }
        })?;
    }
    Ok(text)
}

pub(crate) fn expand_diagnosed(input: &DeriveInput) -> Result<Tokens, Error> {
    let arms: Vec<Tokens> = shapes(input, "Diagnosed")?
        .iter()
        .map(|shape| diagnosed_arm(&shape.path, shape.fields))
        .collect();
    let ident = &input.ident;
    let mut generics = input.generics.clone();
    let bounded: Vec<Ident> = input
        .generics
        .type_params()
        .map(|p| p.ident.clone())
        .collect();
    let bounds = &mut generics.make_where_clause().predicates;
    for param in bounded {
        bounds.push(parse_quote!(#param: ::fair_lang_base::Diagnosed));
    }
    let (params, args, bounds) = generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #params ::fair_lang_base::Diagnosed for #ident #args #bounds {
            fn diags<'__diags>(&'__diags self, into: &mut ::fair_lang_base::Diags<'__diags>) {
                match *self {
                    #(#arms)*
                }
            }
        }
    })
}

fn diagnosed_arm(path: &Tokens, fields: &Fields) -> Tokens {
    let members = fields.members();
    let parts = bindings(fields);
    let folds = fields.iter().zip(&parts).map(|(field, part)| {
        let at = Span::call_site().located_at(field.ty.span());
        quote_spanned!(at=> ::fair_lang_base::Diagnosed::diags(#part, into);)
    });
    quote! {
        #path { #(#members: ref #parts),* } => { #(#folds)* }
    }
}

fn map_out_args(generics: &Generics, to: &[(Ident, Type)]) -> Vec<Tokens> {
    generics
        .params
        .iter()
        .map(|gp| match gp {
            syn::GenericParam::Lifetime(lt) => {
                let l = &lt.lifetime;
                quote!(#l)
            }
            syn::GenericParam::Const(c) => {
                let c_ident = &c.ident;
                quote!(#c_ident)
            }
            syn::GenericParam::Type(tp) => {
                to.iter().find(|(from, _)| *from == tp.ident).map_or_else(
                    || {
                        let t = &tp.ident;
                        quote!(#t)
                    },
                    |(_, out)| quote!(#out),
                )
            }
        })
        .collect()
}

pub(crate) fn expand_map_parts(input: &DeriveInput) -> Result<Tokens, Error> {
    let Some(param_def) = input.generics.type_params().last() else {
        return Err(Error::new_spanned(
            &input.ident,
            "`MapParts` is derived for a type whose last type parameter is its version",
        ));
    };
    let param = &param_def.ident;
    let ident = &input.ident;
    let others: Vec<&Ident> = (input.generics.type_params())
        .map(|p| &p.ident)
        .filter(|other| *other != param)
        .collect();
    let mut to: Vec<(Ident, Type)> = others
        .iter()
        .map(|other| {
            let out = parse_quote!(<#other as ::fair_lang_base::MapParts<__W, __M, __E>>::Out);
            ((*other).clone(), out)
        })
        .collect();
    to.push((param.clone(), parse_quote!(__W)));
    let out_args = map_out_args(&input.generics, &to);
    let out = quote!(#ident<#(#out_args),*>);
    let mut bounds = Bounds::new(input, Some(param));
    let mut carries_var = false;
    let mut arms = Vec::new();
    for shape in shapes(input, "MapParts")? {
        let members: Vec<_> = shape.fields.members().collect();
        let parts = bindings(shape.fields);
        let mut carried = Vec::new();
        for (field, part) in shape.fields.iter().zip(&parts) {
            is_text(field)?;
            carried.push(if is_param(&field.ty, param) {
                carries_var = true;
                quote! {
                    ::fair_lang_base::MapVar::<#param, __W>::var(by, #part).map_err(__E::from)?
                }
            } else if boxes_param(&field.ty, param) {
                carries_var = true;
                quote! {
                    ::std::boxed::Box::new(
                        ::fair_lang_base::MapVar::<#param, __W>::var(by, &**#part).map_err(__E::from)?
                    )
                }
            } else {
                bounds.field(&field.ty, &|ty: &Type| {
                    if others.iter().any(|other| is_param(ty, other)) {
                        quote!(::fair_lang_base::MapParts<__W, __M, __E>)
                    } else {
                        let at_to = renamed(ty, &to);
                        quote!(::fair_lang_base::MapParts<__W, __M, __E, Out = #at_to>)
                    }
                });
                quote!(::fair_lang_base::MapParts::<__W, __M, __E>::try_map_parts(#part, by)?)
            });
        }
        let path = &shape.path;
        arms.push(quote! {
            #path { #(#members: ref #parts),* } => #path { #(#members: #carried),* },
        });
    }
    let mut generics = bounds.generics;
    let mut w_param: syn::TypeParam = parse_quote!(__W);
    w_param.bounds.clone_from(&param_def.bounds);
    generics.params.push(syn::GenericParam::Type(w_param));
    generics.params.push(parse_quote!(__M: ?Sized));
    generics.params.push(parse_quote!(__E));
    if carries_var {
        let predicates = &mut generics.make_where_clause().predicates;
        predicates.push(parse_quote!(__M: ::fair_lang_base::MapVar<#param, __W>));
        predicates.push(parse_quote!(
            __E: ::core::convert::From<<__M as ::fair_lang_base::MapVar<#param, __W>>::Err>
        ));
    }
    let (impl_params, _, where_clause) = generics.split_for_impl();
    let (_, args, _) = input.generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #impl_params ::fair_lang_base::MapParts<__W, __M, __E> for #ident #args #where_clause {
            type Out = #out;

            fn try_map_parts(&self, by: &mut __M) -> ::core::result::Result<#out, __E> {
                ::core::result::Result::Ok(match *self {
                    #(#arms)*
                })
            }
        }
    })
}

pub(crate) fn expand_leaf(input: &DeriveInput) -> Result<Tokens, Error> {
    let ident = &input.ident;
    let mut bounds = Bounds::new(input, None);
    for shape in shapes(input, "Leaf")? {
        for field in shape.fields {
            if is_text(field)? {
                bounds.field(&field.ty, &|_| quote!(::fair_base::Text));
            } else {
                bounds.field(&field.ty, &|_| quote!(::fair_base::Leaf));
            }
        }
    }
    let leaf = bounds.generics;
    let (leaf_params, args, leaf_bounds) = leaf.split_for_impl();
    let mut walk = leaf.clone();
    walk.params.push(parse_quote!(__P));
    let (walk_params, _, walk_bounds) = walk.split_for_impl();
    let mut map = leaf.clone();
    map.params.push(parse_quote!(__W));
    map.params.push(parse_quote!(__M: ?Sized));
    map.params.push(parse_quote!(__E));
    map.make_where_clause()
        .predicates
        .push(parse_quote!(Self: ::core::clone::Clone));
    let (map_params, _, map_bounds) = map.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #leaf_params ::fair_base::Text for #ident #args #leaf_bounds {}

        #[automatically_derived]
        impl #leaf_params ::fair_base::Leaf for #ident #args #leaf_bounds {}

        #[automatically_derived]
        impl #walk_params ::fair_base::Parts<__P> for #ident #args #walk_bounds {
            fn parts(&self, _: &mut dyn FnMut(__P)) {}
        }

        #[automatically_derived]
        impl #map_params ::fair_lang_base::MapParts<__W, __M, __E> for #ident #args #map_bounds {
            type Out = Self;

            fn try_map_parts(&self, _: &mut __M) -> ::core::result::Result<Self, __E> {
                ::core::result::Result::Ok(::core::clone::Clone::clone(self))
            }
        }
    })
}
