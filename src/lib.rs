//! Class syntax for Rust.
//!
//! ```
//! use dth_class::class;
//!
//! class! {
//!     /// A dog.
//!     #[derive(Debug)]
//!     pub class Dog {
//!         pub name: String,
//!         priv age: u8 = 0,
//!         tag: String = format!("dog:{name}"),
//!
//!         pub fn describe(&self) -> String {
//!             format!("{} is {} ({})", self.name, self.age, self.tag)
//!         }
//!     }
//! }
//!
//! // Only `name` has no default, so it is the only argument.
//! let dog = Dog::new("Rex".to_string());
//! assert_eq!(dog.describe(), "Rex is 0 (dog:Rex)");
//! ```
//!
//! Methods live in the class body, as above. A class can also carry a
//! `#[builder]` or `extends` another class. See [`class!`] for the full syntax.

pub use dth_class_macros::class;

/// Internal bridge used by `extends`. Generated code refers to it by path; it is
/// not part of the public API and may change at any time.
#[doc(hidden)]
pub use dth_class_macros::__class_resolve;
