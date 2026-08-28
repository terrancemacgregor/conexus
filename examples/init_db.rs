//! Creates the local conexus.sqlite file with the schema and the lookup rows.
//! Run it with: cargo run --example init_db
//! Give it a path to use a different file: cargo run --example init_db -- /tmp/my.sqlite

use conexus::{default_db_path, Conexus, Result};

fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(default_db_path);

    let conexus = Conexus::open_path(&path)?;
    conexus.seed_lookups()?;

    println!("database ready: {}", path.display());
    println!("schema version: {}", conexus.schema_version()?);
    Ok(())
}
