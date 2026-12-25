//! Methods, trait impls and generics.
//!
//! Inherent methods can live inside the class body, next to the fields. Trait
//! implementations stay in their own `impl Trait for Class` block, which is the
//! idiomatic Rust place for them.
//!
//! Run with `cargo run --example shapes`.

use std::fmt;

use dth_class::class;

class! {
    /// A rectangle. `area` is computed once, at construction.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub class Rectangle {
        pub width: f64,
        pub height: f64,
        priv area: f64 = width * height,

        pub fn area(&self) -> f64 {
            self.area
        }

        /// Reuses `new`, so the cached `area` default is recomputed.
        pub fn scaled(self, factor: f64) -> Self {
            Self::new(self.width * factor, self.height * factor)
        }
    }
}

// Trait implementations stay in their own `impl` block.
impl fmt::Display for Rectangle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{} (area {})", self.width, self.height, self.area)
    }
}

class! {
    /// A generic stack. Generics and `where` clauses apply to the methods too.
    pub class Stack<T>
    where
        T: Clone,
    {
        priv items: Vec<T> = Vec::new(),

        pub fn push(&mut self, value: T) {
            self.items.push(value);
        }

        pub fn peek(&self) -> Option<&T> {
            self.items.last()
        }

        pub fn len(&self) -> usize {
            self.items.len()
        }

        pub fn is_empty(&self) -> bool {
            self.items.is_empty()
        }
    }
}

fn main() {
    let rect = Rectangle::new(3.0, 4.0);
    println!("{rect}");
    println!("scaled x2: {}", rect.scaled(2.0));
    assert_eq!(rect.scaled(2.0).area(), 48.0);

    let mut stack = Stack::new();
    stack.push("a");
    stack.push("b");
    println!("stack holds {} items, top = {:?}", stack.len(), stack.peek());
    assert!(!stack.is_empty());
}
