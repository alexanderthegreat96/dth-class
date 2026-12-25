use dth_class::class;

class! {
    pub class Base {
        pub name: String,
    }
}

class! {
    pub class Derived extends Base {
        pub name: String,
    }
}

fn main() {}
