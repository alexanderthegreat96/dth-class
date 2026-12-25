//! Inheritance across separate `class!` blocks.
//!
//! `Dog extends Animal` copies Animal's fields and methods into Dog, so
//! `Dog::new` takes every field and `self.name` reaches the inherited field
//! directly. `override` replaces an inherited method; it chains, so `GuideDog`
//! below inherits `fetch` from `Dog` two levels down.
//!
//! This is flattening, not subtyping: a `Dog` is not usable as an `Animal`, and
//! there is no virtual dispatch. The base must be declared before the derived
//! class, in the same scope and crate.
//!
//! Run with `cargo run --example animals`.

use dth_class::class;

class! {
    #[derive(Debug)]
    pub class Animal {
        pub name: String,

        pub fn speak(&self) -> String {
            format!("{} makes a sound", self.name)
        }
    }
}

class! {
    #[derive(Debug)]
    pub class Dog extends Animal {
        pub breed: String,

        override fn speak(&self) -> String {
            format!("{} barks", self.name)
        }

        pub fn fetch(&self) -> String {
            format!("{} fetches the ball", self.name)
        }
    }
}

class! {
    #[derive(Debug)]
    pub class GuideDog extends Dog {
        pub handler: String,

        override fn speak(&self) -> String {
            format!("{} stays quiet, working", self.name)
        }
    }
}

fn main() {
    let animal = Animal::new("Critter".into());
    println!("{}", animal.speak());

    // Dog::new takes the inherited `name` first, then its own `breed`.
    let dog = Dog::new("Rex".into(), "Labrador".into());
    println!("{} and {}", dog.speak(), dog.fetch());

    // GuideDog::new: name (from Animal), breed (from Dog), handler (its own).
    let guide = GuideDog::new("Ada".into(), "Poodle".into(), "Grace".into());
    println!(
        "{} (handler: {}), and still {}",
        guide.speak(),
        guide.handler,
        guide.fetch(), // inherited from Dog, two levels up
    );
}
