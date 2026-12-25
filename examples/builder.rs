//! Overriding defaults with the opt-in `#[builder]`.
//!
//! `new` takes only the fields that have no default, positionally. That is
//! concise, but it cannot set a defaulted field and adjacent same-typed
//! arguments are easy to swap. Adding `#[builder]` generates a named builder
//! alongside `new`: it names every field and lets you override any default.
//!
//! Run with `cargo run --example builder`.

use dth_class::class;

class! {
    /// Configuration for a small HTTP client.
    #[builder]
    #[derive(Debug)]
    pub class HttpConfig {
        pub base_url: String,                                      // required
        pub timeout_ms: u64 = 30_000,                              // overridable default
        pub retries: u8 = 3,
        pub user_agent: String = format!("dth_class/{}", env!("CARGO_PKG_VERSION")),
    }
}

impl HttpConfig {
    pub fn describe(&self) -> String {
        format!(
            "{} (timeout {}ms, {} retries) as {}",
            self.base_url, self.timeout_ms, self.retries, self.user_agent,
        )
    }
}

fn main() {
    // `new` still exists and takes only the required field.
    let default = HttpConfig::new("https://example.com".into());
    println!("new:     {}", default.describe());

    // The builder overrides only the fields you name; the rest fall back to
    // their defaults. Here `user_agent`'s default is left untouched.
    let custom = HttpConfig::builder()
        .base_url("https://api.example.com".into())
        .timeout_ms(5_000)
        .retries(5)
        .build();
    println!("builder: {}", custom.describe());
}
