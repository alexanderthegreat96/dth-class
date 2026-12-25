//! Generates the struct and its constructor.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Error, Result};

use crate::ast::{cfgs, Class, Classes, Field};

pub fn classes(classes: &Classes) -> Result<TokenStream> {
    let mut out = TokenStream::new();
    for class in &classes.0 {
        out.extend(one_class(class)?);
    }
    Ok(out)
}

fn one_class(class: &Class) -> Result<TokenStream> {
    match &class.extends {
        // A derived class cannot be built here, because the base's fields are
        // not visible yet. Defer to the base's bridge macro, which splices them
        // in and forwards everything to `__class_resolve!`.
        Some(base) => Ok(bridge_call(class, base)),
        None => {
            if let Some(member) = class.items.iter().find(|member| member.is_override) {
                return Err(Error::new_spanned(
                    &member.item,
                    "`override` is only allowed in a class that `extends` another",
                ));
            }
            Ok(emit_class(class))
        }
    }
}

/// Emits a fully resolved class: its struct, its inherent `impl` (constructor
/// plus the class's own items), an optional builder, and the bridge macro that
/// lets another class `extends` it.
pub(crate) fn emit_class(class: &Class) -> TokenStream {
    let definition = definition(class);
    let constructor = constructor(class);
    let items = class.items.iter().map(|member| &member.item);
    let name = &class.name;
    let cfgs = cfgs(&class.attrs);
    let (impl_generics, ty_generics, where_clause) = class.generics.split_for_impl();
    let builder = if class.builder {
        builder(class)
    } else {
        TokenStream::new()
    };
    let inherit = inherit_macro(class);

    quote! {
        #definition

        #(#cfgs)*
        impl #impl_generics #name #ty_generics #where_clause {
            #constructor
            #(#items)*
        }

        #builder

        #inherit
    }
}

fn definition(class: &Class) -> TokenStream {
    let Class {
        attrs,
        vis,
        name,
        generics,
        fields,
        ..
    } = class;
    let where_clause = &generics.where_clause;
    let fields = fields.iter().map(|field| {
        let Field {
            attrs,
            vis,
            name,
            ty,
            ..
        } = field;
        quote!(#(#attrs)* #vis #name: #ty)
    });

    quote! {
        #(#attrs)*
        #vis struct #name #generics #where_clause {
            #(#fields,)*
        }
    }
}

fn constructor(class: &Class) -> TokenStream {
    let vis = &class.vis;
    let doc = format!("Creates a new `{}`.", class.name);

    let mut params = Vec::new();
    let mut defaults = Vec::new();
    let mut names = Vec::new();
    for field in &class.fields {
        let Field { name, ty, .. } = field;
        let cfgs: Vec<_> = cfgs(&field.attrs).collect();
        match &field.default {
            None => params.push(quote!(#(#cfgs)* #name: #ty)),
            Some(value) => defaults.push(quote!(#(#cfgs)* let #name: #ty = #value;)),
        }
        names.push(quote!(#(#cfgs)* #name));
    }

    quote! {
        #[doc = #doc]
        #[must_use]
        #[allow(clippy::too_many_arguments, clippy::new_without_default)]
        #vis fn new(#(#params),*) -> Self {
            #(#defaults)*
            Self { #(#names),* }
        }
    }
}

/// Generates a named builder: a `#NameBuilder` struct whose fields are all
/// optional, a `Name::builder()` that starts it empty, a setter per field, and a
/// `build` that fills in defaults and constructs the class.
fn builder(class: &Class) -> TokenStream {
    let vis = &class.vis;
    let name = &class.name;
    let builder_name = format_ident!("{}Builder", name);
    let generics = &class.generics;
    let where_clause = &class.generics.where_clause;
    let (impl_generics, ty_generics, _) = class.generics.split_for_impl();
    let class_cfgs: Vec<_> = cfgs(&class.attrs).collect();

    // Every field is stored as an `Option`: `None` means "not set", so a default
    // applies at `build` time and a required field is still missing.
    let slots = class.fields.iter().map(|field| {
        let cfgs = cfgs(&field.attrs);
        let Field { name, ty, .. } = field;
        quote!(#(#cfgs)* #name: ::core::option::Option<#ty>)
    });
    let empty = class.fields.iter().map(|field| {
        let cfgs = cfgs(&field.attrs);
        let name = &field.name;
        quote!(#(#cfgs)* #name: ::core::option::Option::None)
    });

    let setters = class.fields.iter().map(|field| {
        let cfgs = cfgs(&field.attrs);
        let Field { name, ty, .. } = field;
        let doc = format!("Sets `{name}`.");
        quote! {
            #(#cfgs)*
            #[doc = #doc]
            #[must_use]
            #vis fn #name(mut self, #name: #ty) -> Self {
                self.#name = ::core::option::Option::Some(#name);
                self
            }
        }
    });

    // Bindings run in declaration order, so a default still reads the parameters
    // and earlier fields above it, exactly as in `new`. An override, when set,
    // takes the place of the default and is visible to later ones.
    let bindings = class.fields.iter().map(|field| {
        let cfgs = cfgs(&field.attrs);
        let Field { name, ty, .. } = field;
        match &field.default {
            None => {
                let message =
                    format!("`{name}` was not set; call `.{name}(..)` before `.build()`");
                quote!(#(#cfgs)* let #name: #ty = self.#name.expect(#message);)
            }
            Some(value) => quote! {
                #(#cfgs)*
                let #name: #ty = match self.#name {
                    ::core::option::Option::Some(#name) => #name,
                    ::core::option::Option::None => #value,
                };
            },
        }
    });
    let names = class.fields.iter().map(|field| {
        let cfgs = cfgs(&field.attrs);
        let name = &field.name;
        quote!(#(#cfgs)* #name)
    });

    let builder_doc = format!("A builder for [`{name}`], from [`{name}::builder`].");
    let builder_fn_doc = format!("Starts building a `{name}`, with every field unset.");
    let build_doc = format!(
        "Builds the `{name}`, applying each field's default where it was not set.\n\n\
         # Panics\n\nPanics if a field that has no default was never set."
    );

    quote! {
        #(#class_cfgs)*
        #[doc = #builder_doc]
        #[must_use]
        #vis struct #builder_name #generics #where_clause {
            #(#slots,)*
        }

        #(#class_cfgs)*
        impl #impl_generics #name #ty_generics #where_clause {
            #[doc = #builder_fn_doc]
            #[must_use]
            #vis fn builder() -> #builder_name #ty_generics {
                #builder_name { #(#empty,)* }
            }
        }

        #(#class_cfgs)*
        impl #impl_generics #builder_name #ty_generics #where_clause {
            #(#setters)*

            #[doc = #build_doc]
            #[must_use]
            #vis fn build(self) -> #name #ty_generics {
                #(#bindings)*
                #name { #(#names),* }
            }
        }
    }
}

/// Emits the hidden `macro_rules!` that lets another class `extends` this one.
/// It carries this class's final fields and items as tokens and, when invoked by
/// a subclass, forwards them together with the subclass's own tokens to the
/// resolver. Named after the class and left unqualified, so a subclass in the
/// same scope can reach it.
fn inherit_macro(class: &Class) -> TokenStream {
    let macro_name = format_ident!("__dth_inherit_{}", class.name);
    let name = &class.name;
    let fields = &class.fields;
    let items = class.items.iter().map(|member| &member.item);

    quote! {
        #[allow(unused_macros)]
        macro_rules! #macro_name {
            ($($subclass:tt)*) => {
                ::dth_class::__class_resolve! {
                    base_name { #name }
                    base_fields { #(#fields),* }
                    base_items { #(#items)* }
                    $($subclass)*
                }
            };
        }
    }
}

/// Emits a call to the base's bridge macro, packaging the derived class's own
/// pieces for the resolver. An overriding item is tagged with a marker
/// attribute, which the resolver reads and strips.
fn bridge_call(class: &Class, base: &syn::Ident) -> TokenStream {
    let macro_name = format_ident!("__dth_inherit_{}", base);
    let attrs = &class.attrs;
    let vis = &class.vis;
    let builder = class.builder;
    let name = &class.name;
    let generics = &class.generics;
    let where_clause = &class.generics.where_clause;
    let fields = &class.fields;
    let own_items = class.items.iter().map(|member| {
        let item = &member.item;
        if member.is_override {
            quote!(#[__dth_override] #item)
        } else {
            quote!(#item)
        }
    });

    quote! {
        #macro_name! {
            attrs { #(#attrs)* }
            vis { #vis }
            builder { #builder }
            name { #name }
            generics { #generics #where_clause }
            own_fields { #(#fields),* }
            own_items { #(#own_items)* }
        }
    }
}
