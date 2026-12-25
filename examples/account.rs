use dth_class::class;

class! {
    /// A bank account.
    #[derive(Debug, Clone)]
    pub class Account {
        pub owner: String,
        priv currency: &'static str,
        priv balance_cents: i64 = 0,
        priv history: Vec<String> = vec![format!("opened by {owner}")],
    }
}

impl Account {
    pub fn deposit(&mut self, cents: i64) {
        self.balance_cents += cents;
        self.history.push(format!("+{cents} {}", self.currency));
    }
}

fn main() {
    let mut account = Account::new("Ada".to_string(), "EUR");
    account.deposit(12_50);
    println!("{account:#?}");
}
