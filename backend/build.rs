// Re-embed sqlx::migrate! whenever a migration file is added or edited.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
