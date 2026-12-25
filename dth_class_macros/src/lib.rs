//! Procedural macros for `dth_class`. Depend on `dth_class` rather than on this crate.

mod ast;
mod expand;
mod parse;
mod resolve;

use proc_macro::TokenStream;
use syn::parse_macro_input;

/// Declares one or more classes.
///
/// ```text
/// class! {
///     #[builder]                                   // optional: also build a builder
///     #[attributes]
///     [pub | pub(crate) | priv] class Name<Generics> [extends Base] where Bounds {
///         [pub | pub(crate) | priv] field: Type,
///         [pub | pub(crate) | priv] field: Type = default,
///
///         [pub | ..] fn method(&self) { .. }       // methods, `const`s and `type`s
///         override fn inherited(&self) { .. }      // replace a method from Base
///     }
/// }
/// ```
///
/// Each class becomes a plain struct and a `new` constructor that has the same
/// visibility as the class.
///
/// # Methods
///
/// Methods, `const`s and associated `type`s may be written inside the class
/// body, interleaved with fields. They are emitted into an inherent `impl`
/// alongside `new`, so they share the class's generics and `where` clause.
///
/// # Constructor
///
/// * Fields without a default become parameters of `new`, in declaration order.
/// * Fields with a default are not parameters. Defaults run on every call, from
///   top to bottom, and can read any parameter and any defaulted field above them.
///   A default that needs to keep a non-`Copy` value must clone it.
///
/// # Visibility
///
/// A field with no modifier is private, and `priv` says so explicitly. As
/// everywhere in Rust, private means private to the enclosing *module*, not to
/// the class.
///
/// # Builder
///
/// Adding `#[builder]` to the class generates a named builder beside `new`:
/// `Name::builder()` starts it, a setter per field (`.field(value)`) fills it in,
/// and `.build()` constructs the class. Unlike `new`, the builder can override a
/// field that has a default, and it names every field instead of taking them in
/// order. Defaults are applied at `build` time, in declaration order, for any
/// field left unset; `build` panics if a field with no default was never set.
///
/// # Inheritance
///
/// A class may `extends` another class declared earlier in the same scope. The
/// derived class copies the base's fields (ahead of its own) and the base's
/// methods, so `Dog::new` takes every field and `self.name` reaches an inherited
/// field directly. A method marked `override` replaces the inherited one of the
/// same name; a plain method may not silently shadow an inherited one.
///
/// This is flattening, not subtyping: a `Dog` is not usable as an `Animal`, and
/// there is no virtual dispatch. The base and the derived class must sit in the
/// same module or block, in the same crate, with the base first. Generic base
/// classes are not supported yet.
///
/// # Attributes
///
/// Attributes on the class and its fields, such as `#[derive(..)]`, doc comments
/// and `#[serde(..)]`, are kept on the struct. `#[cfg(..)]` also applies to the
/// matching parts of the constructor. `#[builder]` is consumed by the macro and
/// is not placed on the struct.
#[proc_macro]
pub fn class(input: TokenStream) -> TokenStream {
    let classes = parse_macro_input!(input as ast::Classes);
    expand::classes(&classes)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Internal bridge for `extends`. A base class emits a `macro_rules!` that calls
/// this with its own fields and items prepended to the derived class's; this
/// merges them and generates the derived class. Not part of the public API.
#[doc(hidden)]
#[proc_macro]
pub fn __class_resolve(input: TokenStream) -> TokenStream {
    let resolved = parse_macro_input!(input as resolve::ResolveInput);
    resolve::resolve(resolved)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
