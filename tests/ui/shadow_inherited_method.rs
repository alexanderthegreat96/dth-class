use dth_class::class;

class! {
    pub class Base {
        pub name: String,

        pub fn greet(&self) -> String {
            format!("hi {}", self.name)
        }
    }
}

class! {
    pub class Derived extends Base {
        // Not marked `override`, so this silently shadowing `greet` is rejected.
        pub fn greet(&self) -> String {
            String::new()
        }
    }
}

fn main() {}
