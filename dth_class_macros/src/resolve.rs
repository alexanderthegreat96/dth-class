//! The other half of inheritance. A derived class cannot see its base, so
//! `class!` defers it to the base's bridge macro, which calls `__class_resolve!`
//! with the base's fields and items spliced in next to the derived class's own.
//! This module parses that call, merges the two, and hands the result to the
//! same code generation every class uses.

use proc_macro2::TokenStream;
use syn::parse::{Parse, ParseStream};
use syn::{braced, Attribute, Error, Generics, Ident, ImplItem, LitBool, Result, Visibility};

use crate::ast::{cfgs, item_name, Class, Field, Member};
use crate::expand::emit_class;
use crate::parse::{check_duplicates, parse_field_list, parse_impl_item_list};

/// The payload of a `__class_resolve!` call: the base's contribution followed by
/// the derived class's own pieces.
pub struct ResolveInput {
    base_name: Ident,
    base_fields: Vec<Field>,
    base_items: Vec<ImplItem>,
    attrs: Vec<Attribute>,
    vis: Visibility,
    builder: bool,
    name: Ident,
    generics: Generics,
    own_fields: Vec<Field>,
    own_items: Vec<ImplItem>,
}

impl Parse for ResolveInput {
    fn parse(input: ParseStream) -> Result<Self> {
        Ok(ResolveInput {
            base_name: section(input, "base_name", |body| body.parse())?,
            base_fields: section(input, "base_fields", parse_field_list)?,
            base_items: section(input, "base_items", parse_impl_item_list)?,
            attrs: section(input, "attrs", Attribute::parse_outer)?,
            vis: section(input, "vis", |body| body.parse())?,
            builder: section(input, "builder", |body| Ok(body.parse::<LitBool>()?.value))?,
            name: section(input, "name", |body| body.parse())?,
            generics: section(input, "generics", parse_generics)?,
            own_fields: section(input, "own_fields", parse_field_list)?,
            own_items: section(input, "own_items", parse_impl_item_list)?,
        })
    }
}

/// Parses `key { .. }` and runs `parse` on the braced contents.
fn section<T>(
    input: ParseStream,
    key: &str,
    parse: impl FnOnce(ParseStream) -> Result<T>,
) -> Result<T> {
    let found: Ident = input.parse()?;
    if found != key {
        return Err(Error::new(found.span(), format!("expected section `{key}`")));
    }
    let body;
    braced!(body in input);
    parse(&body)
}

fn parse_generics(input: ParseStream) -> Result<Generics> {
    let mut generics: Generics = input.parse()?;
    generics.where_clause = input.parse()?;
    Ok(generics)
}

pub fn resolve(input: ResolveInput) -> Result<TokenStream> {
    let ResolveInput {
        base_name,
        base_fields,
        base_items,
        attrs,
        vis,
        builder,
        name,
        generics,
        own_fields,
        own_items,
    } = input;

    reject_field_overlap(&base_fields, &own_fields, &base_name)?;
    let mut fields = base_fields;
    fields.extend(own_fields);
    check_duplicates(&fields)?;

    let own_items = own_items
        .into_iter()
        .map(|mut item| {
            let is_override = take_override_marker(&mut item);
            (item, is_override)
        })
        .collect();
    let items = merge_items(base_items, own_items, &base_name)?;

    let class = Class {
        attrs,
        vis,
        name,
        generics,
        extends: None,
        fields,
        items: items
            .into_iter()
            .map(|item| Member {
                item,
                is_override: false,
            })
            .collect(),
        builder,
    };
    Ok(emit_class(&class))
}

/// A derived class may not redeclare a field it already inherits.
fn reject_field_overlap(base: &[Field], own: &[Field], base_name: &Ident) -> Result<()> {
    for field in own {
        let inherited = base.iter().any(|base_field| {
            base_field.name == field.name
                && cfgs(&base_field.attrs).next().is_none()
                && cfgs(&field.attrs).next().is_none()
        });
        if inherited {
            return Err(Error::new(
                field.name.span(),
                format!("field `{}` is already inherited from `{base_name}`", field.name),
            ));
        }
    }
    Ok(())
}

/// Starts from the base's items and layers the derived class's on top: an
/// `override` replaces the inherited item of the same name; a plain item may not
/// silently shadow one.
fn merge_items(
    base_items: Vec<ImplItem>,
    own_items: Vec<(ImplItem, bool)>,
    base_name: &Ident,
) -> Result<Vec<ImplItem>> {
    let mut merged = base_items;
    for (item, is_override) in own_items {
        let name = item_name(&item).cloned();
        let inherited = name
            .as_ref()
            .and_then(|name| merged.iter().position(|item| item_name(item) == Some(name)));
        match (is_override, inherited) {
            (true, Some(position)) => merged[position] = item,
            (true, None) => {
                let what = name.map_or_else(|| "this item".to_owned(), |name| format!("`{name}`"));
                return Err(Error::new_spanned(
                    &item,
                    format!("{what} does not override anything inherited from `{base_name}`"),
                ));
            }
            (false, Some(_)) => {
                let name = name.expect("a match means the item is named");
                return Err(Error::new_spanned(
                    &item,
                    format!(
                        "`{name}` is inherited from `{base_name}`; mark it `override` to replace it"
                    ),
                ));
            }
            (false, None) => merged.push(item),
        }
    }
    Ok(merged)
}

/// Removes the `#[__dth_override]` marker added by the bridge and reports whether
/// it was there.
fn take_override_marker(item: &mut ImplItem) -> bool {
    let Some(attrs) = item_attrs_mut(item) else {
        return false;
    };
    let before = attrs.len();
    attrs.retain(|attr| !attr.path().is_ident("__dth_override"));
    attrs.len() != before
}

fn item_attrs_mut(item: &mut ImplItem) -> Option<&mut Vec<Attribute>> {
    match item {
        ImplItem::Fn(item) => Some(&mut item.attrs),
        ImplItem::Const(item) => Some(&mut item.attrs),
        ImplItem::Type(item) => Some(&mut item.attrs),
        ImplItem::Macro(item) => Some(&mut item.attrs),
        _ => None,
    }
}
