/// Checks the error messages in `tests/ui`. After changing one on purpose, run
/// `TRYBUILD=overwrite cargo test --test ui` and review the diff.
#[test]
fn error_messages() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}
