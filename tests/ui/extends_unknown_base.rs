// Extending a class that was never declared (or is out of scope, or declared
// *after* this one) surfaces as a missing bridge macro. The message leaks an
// internal name, which is the known cost of resolving `extends` through a
// generated macro; the span still points at the offending base name.
use dth_class::class;

class! {
    class Dog extends Animal {
        name: String,
    }
}

fn main() {}
