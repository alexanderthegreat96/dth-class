use dth_class::class;

class! {
    pub class Lonely {
        pub name: String,

        override fn greet(&self) -> String {
            format!("hi {}", self.name)
        }
    }
}

fn main() {}
