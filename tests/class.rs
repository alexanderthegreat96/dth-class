use std::fmt::Debug;

use dth_class::class;

mod zoo {
    use dth_class::class;

    class! {
        #[derive(Debug, Clone, PartialEq)]
        pub class Dog {
            pub name: String,
            priv age: u8 = 0,
            pub(crate) breed: Option<String> = None,
            chip_id: u64,
        }
    }

    impl Dog {
        pub fn private_parts(&self) -> (u8, u64) {
            (self.age, self.chip_id)
        }
    }
}

#[test]
fn only_fields_without_defaults_are_parameters() {
    let dog = zoo::Dog::new("Rex".into(), 42);
    assert_eq!(dog.name, "Rex");
    assert_eq!(dog.breed, None);
    assert_eq!(dog.private_parts(), (0, 42));
}

#[test]
fn derives_are_kept() {
    let dog = zoo::Dog::new("Rex".into(), 42);
    assert_eq!(dog.clone(), dog);
}

class! {
    class Rect {
        area: u32 = width * height,
        width: u32,
        height: u32,
        double_area: u32 = area * 2,
        r#type: &'static str = "rect",
    }

    class Empty {}
}

#[test]
fn defaults_can_read_parameters_and_earlier_defaults() {
    let rect = Rect::new(3, 4);
    assert_eq!((rect.width, rect.height), (3, 4));
    assert_eq!((rect.area, rect.double_area), (12, 24));
    assert_eq!(rect.r#type, "rect");
}

#[test]
fn a_class_can_be_empty() {
    let Empty {} = Empty::new();
}

class! {
    class Buffer<'a, T: Clone, const N: usize = 2>
    where
        T: Debug,
    {
        label: &'a str,
        items: [T; N],
        copy: Vec<T> = items.to_vec(),
    }
}

#[test]
fn generics_lifetimes_and_where_clauses_work() {
    let label = String::from("numbers");
    let buffer: Buffer<i32> = Buffer::new(&label, [1, 2]);
    assert_eq!(buffer.label, "numbers");
    assert_eq!(buffer.items.to_vec(), buffer.copy);
}

class! {
    class Fresh {
        items: Vec<u8> = Vec::new(),
        capacity: usize = Self::CAPACITY
    }
}

impl Fresh {
    const CAPACITY: usize = 8;
}

#[test]
fn defaults_run_on_every_call() {
    let mut first = Fresh::new();
    first.items.push(1);
    let second = Fresh::new();
    assert!(second.items.is_empty());
    assert_eq!(second.capacity, 8);
}

class! {
    class Conditional {
        #[cfg(test)]
        value: u8,
        #[cfg(not(test))]
        value: DoesNotExist,
        #[cfg(not(test))]
        extra: DoesNotExist = nope(),
    }

    #[cfg(not(test))]
    class Missing {
        value: DoesNotExist,
    }
}

#[test]
fn cfg_reaches_the_constructor() {
    assert_eq!(Conditional::new(7).value, 7);
}

class! {
    class Words {
        public: bool,
        private: bool,
        class: bool,
    }
}

#[test]
fn words_that_look_like_modifiers_are_valid_names() {
    let words = Words::new(true, false, true);
    assert!(words.public && !words.private && words.class);
}

class! {
    #[builder]
    #[derive(Debug, PartialEq)]
    pub class Server {
        pub host: String,
        pub port: u16 = 8080,
        pub addr: String = format!("{host}:{port}"),
    }
}

#[test]
fn builder_fills_defaults_when_fields_are_left_unset() {
    let server = Server::builder().host("localhost".into()).build();
    assert_eq!(server.port, 8080);
    assert_eq!(server.addr, "localhost:8080");
}

#[test]
fn builder_overrides_defaults_and_later_defaults_see_the_override() {
    let server = Server::builder()
        .host("example.com".into())
        .port(443)
        .build();
    // `addr` default reads the overridden `port`, not the original default.
    assert_eq!(server.addr, "example.com:443");
}

#[test]
#[should_panic(expected = "`host` was not set; call `.host(..)` before `.build()`")]
fn builder_panics_when_a_required_field_is_missing() {
    let _ = Server::builder().port(1).build();
}

class! {
    pub class Counter {
        const STEP: u32 = 1;

        priv count: u32 = 0,

        pub fn get(&self) -> u32 {
            self.count
        }

        pub fn bumped(mut self) -> Self {
            self.count += Self::STEP;
            self
        }
    }
}

#[test]
fn methods_and_consts_live_inside_the_class_block() {
    let counter = Counter::new().bumped().bumped();
    assert_eq!(counter.get(), 2);
    assert_eq!(Counter::STEP, 1);
}

class! {
    #[builder]
    class Lonely {
        count: u32 = 0,
    }
}

#[test]
fn builder_works_without_any_required_fields() {
    assert_eq!(Lonely::builder().build().count, 0);
    assert_eq!(Lonely::builder().count(7).build().count, 7);
}

mod inheritance {
    use dth_class::class;

    class! {
        #[derive(Debug)]
        pub class Animal {
            pub name: String,
            priv legs: u8 = 4,

            pub fn legs(&self) -> u8 {
                self.legs
            }

            pub fn describe(&self) -> String {
                format!("{} has {} legs", self.name, self.legs)
            }
        }
    }

    class! {
        #[derive(Debug)]
        pub class Dog extends Animal {
            pub breed: String,

            override fn describe(&self) -> String {
                format!("{} the {}", self.name, self.breed)
            }

            pub fn fetch(&self) -> String {
                format!("{} fetches", self.name)
            }
        }
    }

    class! {
        pub class Puppy extends Dog {
            pub weeks: u8 = 0,
        }
    }

    #[test]
    fn derived_class_gets_base_fields_and_methods() {
        // `name` (base, no default) then `breed` (own, no default); `legs` keeps
        // its inherited default.
        let dog = Dog::new("Rex".into(), "Lab".into());
        assert_eq!(dog.name, "Rex");
        assert_eq!(dog.legs(), 4); // inherited method reaching an inherited private field
        assert_eq!(dog.fetch(), "Rex fetches"); // own method
    }

    #[test]
    fn override_replaces_the_inherited_method() {
        let dog = Dog::new("Rex".into(), "Lab".into());
        assert_eq!(dog.describe(), "Rex the Lab");
    }

    #[test]
    fn inheritance_chains_and_carries_overrides() {
        // Puppy inherits Dog's fields (incl. the inherited `name`/`legs`) and
        // Dog's already-overridden `describe`.
        let puppy = Puppy::new("Fido".into(), "Poodle".into());
        assert_eq!(puppy.name, "Fido");
        assert_eq!(puppy.legs(), 4);
        assert_eq!(puppy.weeks, 0);
        assert_eq!(puppy.describe(), "Fido the Poodle");
        assert_eq!(puppy.fetch(), "Fido fetches"); // inherited two levels down
    }
}
