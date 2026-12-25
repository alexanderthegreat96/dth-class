//! The syntax tree for `class!`. `parse` builds it and `expand` reads it.

use proc_macro2::TokenStream;
use quote::{quote, ToTokens};
use syn::{Attribute, Expr, Generics, Ident, ImplItem, Type, Visibility};

/// Everything inside one `class! { .. }` call.
pub struct Classes(pub Vec<Class>);

pub struct Class {
    pub attrs: Vec<Attribute>,
    pub vis: Visibility,
    pub name: Ident,
    /// Includes the `where` clause.
    pub generics: Generics,
    /// The class this one `extends`, if any. The base must be another class
    /// declared earlier in the same scope.
    pub extends: Option<Ident>,
    pub fields: Vec<Field>,
    /// Associated items (methods, `const`s, `type`s) written inside the class
    /// body. They are emitted into the generated inherent `impl`.
    pub items: Vec<Member>,
    /// Set by `#[builder]`. Asks for a named builder alongside `new`.
    pub builder: bool,
}

pub struct Field {
    pub attrs: Vec<Attribute>,
    pub vis: Visibility,
    pub name: Ident,
    pub ty: Type,
    /// `None` makes the field a constructor parameter.
    pub default: Option<Expr>,
}

/// An associated item in the class body, plus whether it was marked `override`.
pub struct Member {
    pub item: ImplItem,
    pub is_override: bool,
}

/// A field prints back as it was written, so it can travel through the
/// inheritance bridge macro and be parsed again on the other side.
impl ToTokens for Field {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Field {
            attrs,
            vis,
            name,
            ty,
            default,
        } = self;
        tokens.extend(quote!(#(#attrs)* #vis #name: #ty));
        if let Some(default) = default {
            tokens.extend(quote!(= #default));
        }
    }
}

/// The `#[cfg(..)]` attributes, which must be repeated wherever the item is mentioned.
pub fn cfgs(attrs: &[Attribute]) -> impl Iterator<Item = &Attribute> {
    attrs.iter().filter(|attr| attr.path().is_ident("cfg"))
}

/// The name an associated item is known by, for matching an `override` against
/// the method it replaces. Items without a name (such as a macro call) yield
/// `None` and never match.
pub fn item_name(item: &ImplItem) -> Option<&Ident> {
    match item {
        ImplItem::Fn(item) => Some(&item.sig.ident),
        ImplItem::Const(item) => Some(&item.ident),
        ImplItem::Type(item) => Some(&item.ident),
        _ => None,
    }
}
