//! Turns tokens into the tree in `ast`, with errors that point at the user's code.

use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::{
    braced, Attribute, Block, Error, Generics, Ident, ImplItem, ImplItemFn, Meta, Result,
    Signature, Token, Visibility,
};

use crate::ast::{cfgs, Class, Classes, Field, Member};

mod kw {
    syn::custom_keyword!(class);
    syn::custom_keyword!(extends);
    syn::custom_keyword!(implements);
}

impl Parse for Classes {
    fn parse(input: ParseStream) -> Result<Self> {
        let mut classes = Vec::new();
        while !input.is_empty() {
            classes.push(input.parse()?);
        }
        Ok(Classes(classes))
    }
}

impl Parse for Class {
    fn parse(input: ParseStream) -> Result<Self> {
        let mut attrs = input.call(Attribute::parse_outer)?;
        let builder = take_builder_attr(&mut attrs)?;
        let vis = parse_visibility(input)?;

        if input.peek(Token![struct]) {
            return Err(input.error("expected `class`, not `struct`"));
        }
        input.parse::<kw::class>()?;

        let name = input.parse()?;
        let mut generics: Generics = input.parse()?;
        let extends = parse_extends(input)?;
        reject_implements(input)?;
        generics.where_clause = input.parse()?;
        reject_implements(input)?;

        let body;
        braced!(body in input);
        let (fields, items) = parse_body(&body)?;
        check_duplicates(&fields)?;

        Ok(Class {
            attrs,
            vis,
            name,
            generics,
            extends,
            fields,
            items,
            builder,
        })
    }
}

impl Parse for Field {
    fn parse(input: ParseStream) -> Result<Self> {
        let attrs = input.call(Attribute::parse_outer)?;
        let vis = parse_visibility(input)?;
        reject_foreign_modifier(input)?;

        let name = input.parse()?;
        input.parse::<Token![:]>()?;
        let ty = input.parse()?;
        let default = if input.parse::<Option<Token![=]>>()?.is_some() {
            Some(input.parse()?)
        } else {
            None
        };

        Ok(Field {
            attrs,
            vis,
            name,
            ty,
            default,
        })
    }
}

/// Reads the class body: fields and associated items, in any order. Fields are
/// separated by `,`; items (methods, `const`s, `type`s) end with their own `}`
/// or `;`, like in a normal `impl`, so they need no separator.
fn parse_body(body: ParseStream) -> Result<(Vec<Field>, Vec<Member>)> {
    let mut fields = Vec::new();
    let mut items = Vec::new();
    while !body.is_empty() {
        if is_member(body)? {
            items.push(parse_member(body)?);
            // An item terminates itself; tolerate a stray separating comma.
            body.parse::<Option<Token![,]>>()?;
            continue;
        }
        fields.push(body.parse()?);
        if body.is_empty() {
            break;
        }
        if body.peek(Token![;]) {
            return Err(body.error("fields are separated by `,`, not `;`"));
        }
        body.parse::<Token![,]>()?;
    }
    Ok((fields, items))
}

/// Decides whether the next member is an associated item rather than a field, by
/// looking past its attributes and visibility for an item keyword (or
/// `override`). Raw identifiers such as `r#type` stay fields, since `peek`
/// matches only keywords.
fn is_member(body: ParseStream) -> Result<bool> {
    let ahead = body.fork();
    ahead.call(Attribute::parse_outer)?;
    // A field may start with `priv`, which `Visibility` leaves in place; an item
    // uses only `pub`/`pub(..)`, which this consumes.
    ahead.parse::<Visibility>()?;
    Ok(ahead.peek(Token![override])
        || ahead.peek(Token![fn])
        || ahead.peek(Token![const])
        || ahead.peek(Token![type])
        || ahead.peek(Token![async])
        || ahead.peek(Token![unsafe]))
}

/// Parses one associated item, recognising a leading `override` on a method. The
/// `override` keyword is consumed here; the resolver re-attaches the meaning.
fn parse_member(input: ParseStream) -> Result<Member> {
    let ahead = input.fork();
    ahead.call(Attribute::parse_outer)?;
    ahead.parse::<Visibility>()?;
    if ahead.peek(Token![override]) {
        let attrs = input.call(Attribute::parse_outer)?;
        let vis = input.parse::<Visibility>()?;
        input.parse::<Token![override]>()?;
        let sig: Signature = input.parse()?;
        let block: Block = input.parse()?;
        return Ok(Member {
            item: ImplItem::Fn(ImplItemFn {
                attrs,
                vis,
                defaultness: None,
                sig,
                block,
            }),
            is_override: true,
        });
    }
    Ok(Member {
        item: input.parse()?,
        is_override: false,
    })
}

/// Parses a comma-separated list of fields until the end of the stream. The
/// resolver uses this to read the field lists carried across the bridge macro.
pub(crate) fn parse_field_list(input: ParseStream) -> Result<Vec<Field>> {
    let mut fields = Vec::new();
    while !input.is_empty() {
        fields.push(input.parse()?);
        if input.is_empty() {
            break;
        }
        input.parse::<Token![,]>()?;
    }
    Ok(fields)
}

/// Parses a run of associated items until the end of the stream.
pub(crate) fn parse_impl_item_list(input: ParseStream) -> Result<Vec<ImplItem>> {
    let mut items = Vec::new();
    while !input.is_empty() {
        items.push(input.parse()?);
    }
    Ok(items)
}

/// Removes `#[builder]` from the class attributes and reports whether it was
/// present. It is our own marker, so it must not reach the generated struct.
fn take_builder_attr(attrs: &mut Vec<Attribute>) -> Result<bool> {
    let mut found = false;
    let mut error: Option<Error> = None;
    attrs.retain(|attr| {
        if !attr.path().is_ident("builder") {
            return true;
        }
        found = true;
        if !matches!(attr.meta, Meta::Path(_)) {
            let next = Error::new_spanned(attr, "`#[builder]` does not take arguments");
            match &mut error {
                Some(error) => error.combine(next),
                None => error = Some(next),
            }
        }
        false
    });
    error.map_or(Ok(found), Err)
}

fn parse_extends(input: ParseStream) -> Result<Option<Ident>> {
    if input.peek(kw::extends) {
        input.parse::<kw::extends>()?;
        return Ok(Some(input.parse()?));
    }
    Ok(None)
}

/// Like `syn::Visibility`, but also accepts `priv` as an explicit "private".
fn parse_visibility(input: ParseStream) -> Result<Visibility> {
    if input.parse::<Option<Token![priv]>>()?.is_some() {
        if input.peek(Token![pub]) {
            return Err(input.error("`priv` and `pub` cannot be combined"));
        }
        return Ok(Visibility::Inherited);
    }
    input.parse()
}

fn reject_implements(input: ParseStream) -> Result<()> {
    if input.peek(kw::implements) {
        return Err(input.error(
            "`implements` is not supported yet; write a separate `impl Trait for Class` block",
        ));
    }
    Ok(())
}

/// Catches modifiers from other languages before they turn into a vague
/// "expected `:`". Methods are handled earlier, in `is_member`.
fn reject_foreign_modifier(input: ParseStream) -> Result<()> {
    // `public: bool` is a fine field, so only complain when a name follows.
    if input.peek(Ident) && input.peek2(Ident::peek_any) {
        let word: Ident = input.fork().parse()?;
        let hint = match word.to_string().as_str() {
            "public" => "use `pub` instead of `public`",
            "private" => "use `priv` instead of `private`",
            "protected" => {
                "Rust has no `protected`; `pub(super)` or `pub(crate)` is the closest match"
            }
            _ => return Ok(()),
        };
        return Err(Error::new(word.span(), hint));
    }
    Ok(())
}

/// Reports each repeated field once. Left to rustc, it would be reported several
/// times, because a field also appears in the constructor.
pub(crate) fn check_duplicates(fields: &[Field]) -> Result<()> {
    let mut errors: Option<Error> = None;
    for (index, field) in fields.iter().enumerate() {
        // Two fields may share a name if `#[cfg]` keeps only one of them.
        let clashes = fields[..index].iter().any(|earlier| {
            earlier.name == field.name
                && cfgs(&earlier.attrs).next().is_none()
                && cfgs(&field.attrs).next().is_none()
        });
        if clashes {
            let error = Error::new(
                field.name.span(),
                format!("field `{}` is already declared", field.name),
            );
            match &mut errors {
                Some(errors) => errors.combine(error),
                None => errors = Some(error),
            }
        }
    }
    errors.map_or(Ok(()), Err)
}
