# dth_class

Adding support for classses and some basic inheritance in rust. I am perfectly aware that `rust` is against the concept of inheritance, therefore, this project should be treated as an `experiment`. It was a fun thing to work on and a good use of AI. I would not invest time into something like this if I had to do it all manually. You can check the rest of the implementation below. The `examples` folder can show you how to use the syntax.

```rust
use dth_class::class;

class! {
    #[derive(Debug)]
    pub class Dog {
        pub name: String,
        priv age: u8 = 0,
        tag: String = format!("dog:{name}"),
    }
}

let dog = Dog::new("Rex".to_string());
```

## Installation

```sh
cargo add dth_class
```

Or add it to your `Cargo.toml`:

```toml
[dependencies]
dth_class = "0.1"
```

The procedural macros live in a companion crate, `dth_class_macros`, pulled in
automatically. Depend on `dth_class`, not on it directly.

## Rules

- Fields without a default become parameters of `new`, in declaration order.
- Defaults run on every call, top to bottom. They can read any parameter and any defaulted field above them.
- No modifier means private, the same as `priv`. Private is per module, as everywhere in Rust.
- `new` has the same visibility as the class.
- Attributes, generics, lifetimes and `where` clauses work as they do on a struct.

## Methods

Methods, `const`s and associated `type`s can be written directly inside the
class body, mixed with fields in any order. They are emitted into an inherent
`impl`, so they share the class's generics and `where` clause.

```rust
class! {
    pub class Counter {
        priv count: u32 = 0,

        pub fn get(&self) -> u32 {
            self.count
        }
    }
}
```

A separate `impl Counter { .. }` block still works too, for trait impls or when
you prefer to keep them apart.

## Builder

`new` takes the fields that have no default, positionally. To set a field that
_does_ have a default, or to name fields rather than pass them in order, add
`#[builder]` to the class. It generates a named builder next to `new`, leaving
`new` unchanged.

```rust
class! {
    #[builder]
    pub class Server {
        pub host: String,
        pub port: u16 = 8080,
    }
}

let server = Server::builder()
    .host("localhost".to_string())
    .port(443)        // override the default; omit it to keep 8080
    .build();
```

`build` applies each field's default where it was not set, in declaration order,
so a default still reads the fields above it. It panics if a field with no
default was never set.

## Inheritance

A class can `extends` another class declared earlier in the same scope. The
derived class copies the base's fields (ahead of its own) and the base's
methods. A method marked `override` replaces the inherited one of the same name.

```rust
class! {
    pub class Animal {
        pub name: String,
        pub fn speak(&self) -> String { format!("{} makes a sound", self.name) }
    }
}

class! {
    pub class Dog extends Animal {
        pub breed: String,
        override fn speak(&self) -> String { format!("{} barks", self.name) }
        pub fn fetch(&self) -> String { format!("{} fetches", self.name) }
    }
}

// `name` comes first (inherited), then `breed`.
let dog = Dog::new("Rex".to_string(), "Labrador".to_string());
```

This is flattening, not subtyping: a `Dog` is not usable as an `Animal` and
there is no virtual dispatch. Because a macro cannot see another class across
blocks, the base and derived class must live in the **same scope and crate**,
with the base **declared first**. Generic base classes are not supported yet,
and extending an unknown base reports a missing internal `__dth_inherit_*` macro
rather than a tailored message.

## Not supported yet

`implements`. For trait impls, write a normal `impl Trait for Class` block.

## How it works

### Pipeline

`class!` runs in three stages, one per file:

1. **Parse** (`parse.rs`) turns the tokens into the tree in `ast.rs`: a list of
   `Class`, each with attributes, visibility, generics, an optional `extends`,
   fields, and members (associated items, each flagged if it was `override`).
   Parse errors are reported here, pointing at the user's own tokens.
2. **Resolve** (`resolve.rs`) runs only for a class that `extends` another. It
   merges the base's fields and methods into the derived class. A class with no
   base skips this stage.
3. **Expand** (`expand.rs`) generates the struct, its `impl`, the optional
   builder, and the inheritance bridge macro.

Any error becomes a `compile_error!` via `syn::Error::into_compile_error`, so a
bad `class!` still produces a diagnostic rather than a panic.

### What a class expands to

```rust
#[derive(Debug)]
pub class Dog {
    pub name: String,
    priv age: u8 = 0,
    tag: String = format!("dog:{name}"),
}
```

becomes, in essence:

```rust
#[derive(Debug)]
pub struct Dog {
    pub name: String,
    age: u8,
    tag: String,
}

impl Dog {
    #[doc = "Creates a new `Dog`."]
    #[must_use]
    #[allow(clippy::too_many_arguments, clippy::new_without_default)]
    pub fn new(name: String) -> Self {
        let age: u8 = 0;
        let tag: String = format!("dog:{name}");
        Self { name, age, tag }
    }
}

// plus a hidden `macro_rules! __dth_inherit_Dog { .. }`, described below
```

The constructor is the heart of it. Each field with no default becomes a
parameter; each field with a default becomes a `let` binding. The bindings are
emitted **in declaration order**, which is exactly why a default can read any
parameter and any earlier default: by the time `tag`'s binding runs, `name` and
`age` are already in scope. `#[cfg(..)]` on a field is copied onto its parameter,
its binding, and its mention in the `Self { .. }` literal, so a field that is
configured out stays consistent everywhere.

### Telling fields from methods

The body allows fields and items in any order, so the parser decides which is
next by forking the stream and looking **past** the leading attributes and
visibility for an item keyword — `fn`, `const`, `type`, `async`, `unsafe`, or
`override`. Everything else is a field. The lookahead matches keywords only, so
a raw identifier such as `r#type` is still a valid field name. `priv` is handled
by a small wrapper around `syn::Visibility`; words from other languages
(`public`, `private`, `protected`) are caught and redirected before they turn
into a vague "expected `:`".

### The builder

`#[builder]` is a marker the macro consumes; it never reaches the struct. It
generates a `NameBuilder` whose fields are all `Option`, a `builder()` that
starts them `None`, one setter per field, and a `build` that replays the same
default logic as `new` — in declaration order, so later defaults still see
earlier overrides. A field left unset falls back to its default, or, if it has
none, `build` panics naming the field. The panic is deliberate over
compile-time enforcement: typestate builders turn a forgotten field into an
opaque type error, whereas the panic names what to fix.

### The inheritance bridge

A procedural macro only sees the tokens inside its own `class! { .. }` call, so
when `Dog extends Animal` expands, `Animal`'s fields are not available. The
bridge works around this at macro-expansion time, in two moves.

First, every class emits a hidden carrier macro holding its **final** fields and
methods as tokens:

```rust
macro_rules! __dth_inherit_Animal {
    ($($subclass:tt)*) => {
        ::dth_class::__class_resolve! {
            base_name { Animal }
            base_fields { pub name: String }
            base_items { pub fn speak(&self) -> String { /* .. */ } }
            $($subclass)*
        }
    };
}
```

Second, `Dog extends Animal` does not emit a struct. It emits a call to that
carrier, packaging its own pieces as labelled sections (an overriding method is
tagged with a `#[__dth_override]` marker attribute):

```rust
__dth_inherit_Animal! {
    attrs { #[derive(Debug)] }
    vis { pub }
    builder { false }
    name { Dog }
    generics { }
    own_fields { pub breed: String }
    own_items {
        #[__dth_override] fn speak(&self) -> String { /* .. */ }
        pub fn fetch(&self) -> String { /* .. */ }
    }
}
```

The carrier splices its stored `base_*` sections in front and forwards
everything to `__class_resolve!`, a second (hidden) proc macro. That one parses
the sections, concatenates `base_fields` then `own_fields`, and layers the
methods: an `#[__dth_override]` item replaces the inherited method of the same
name, a plain item that would shadow one is rejected, and an `override` with no
match is rejected. The merged class then goes through the **same** `expand.rs`
code path as any other — including re-emitting `__dth_inherit_Dog` with the
merged members, which is what lets `extends Dog` chain.

### Why the constraints

Everything above follows from one fact — a macro cannot read another macro's
input — plus a few implementation choices:

- The carrier is a plain `macro_rules!`, not `#[macro_export]`, so it is scoped
  textually. That keeps it from polluting the crate root and from breaking
  classes written inside a function body, but it means the base and derived
  class must share a **scope**, with the base **first**. Cross-module and
  cross-crate inheritance are out.
- The carrier calls the resolver by the absolute path `::dth_class::...`, so
  renaming the `dth_class` dependency breaks `extends`.
- The base's generics are not carried across the bridge, so a **generic base is
  unsupported**. The base's fields and methods are copied by value, which is why
  this is flattening rather than subtyping.

The one diagnostic the design cannot improve is extending an unknown base: the
missing carrier surfaces as rustc's `cannot find macro __dth_inherit_<Base>`,
because whether the base exists is only knowable at macro-resolution time, after
the derived class's own expansion has finished. The span still points at the
base name. `tests/ui/extends_unknown_base.rs` pins this.

## Layout

- `src`: the `dth_class` crate that users depend on
- `dth_class_macros/src/ast.rs`: the syntax tree
- `dth_class_macros/src/parse.rs`: parsing and error messages
- `dth_class_macros/src/expand.rs`: code generation
- `dth_class_macros/src/resolve.rs`: merges a base into a class that `extends` it
- `tests/class.rs`: behaviour tests
- `tests/ui`: expected error messages

## Commands

```sh
cargo run --example account   # also: shapes, builder, animals
cargo test --workspace
TRYBUILD=overwrite cargo test --test ui   # after changing an error message
```

## License

Licensed under the [MIT License](LICENSE). Copyright (c) 2026 alexanderthegreat96.
