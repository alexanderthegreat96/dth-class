use dth_class::class;

class! {
    pub class Base {
        pub name: String,
    }
}

class! {
    pub class Derived extends Base {
        override fn missing(&self) -> u8 {
            0
        }
    }
}

fn main() {}
