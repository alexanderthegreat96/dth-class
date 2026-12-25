mod zoo {
    use dth_class::class;

    class! {
        pub class Dog {
            pub name: String,
            priv age: u8 = 0,
        }
    }
}

fn main() {
    let dog = zoo::Dog::new("Rex".to_string());
    println!("{} {}", dog.name, dog.age);
}
