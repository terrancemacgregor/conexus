//! Builds a small product structure as a concept scheme and prints it as SKOS
//! in Turtle. Three levels: Component, Feature, Subfeature.
//! Run it with: cargo run --example product_structure
//! Give it a path to keep the database: cargo run --example product_structure -- /tmp/product.sqlite

use conexus::{
    Conexus, Result, LIFECYCLE_DEPRECATION_ID, LIFECYCLE_DRAFT_ID, LIFECYCLE_PUBLISHED_ID,
    TYPE_CONCEPT_SCHEME,
};

fn main() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("conexus-example-{}", std::process::id()));
    let path = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| dir.join("product.sqlite"));

    let db = Conexus::open_path(&path)?;
    db.seed_lookups()?;
    let me = Some("example");

    let scheme = db.create_system(
        "Product structure",
        "The parts of the product, as a customer would name them.",
        TYPE_CONCEPT_SCHEME,
        "en",
        LIFECYCLE_DRAFT_ID,
        me,
    )?;
    let levels = ["Component", "Feature", "Subfeature"].map(String::from);
    db.set_levels(&scheme.id, &levels, me)?;

    let blog = db.create_concept(
        &scheme.id,
        "Blog",
        &[],
        "The articles we publish, and what a reader can do with them.",
        None,
        LIFECYCLE_PUBLISHED_ID,
        me,
    )?;
    let listen = db.create_concept(
        &scheme.id,
        "Listen",
        &["Audio".to_string()],
        "I can listen to an article.",
        Some(&blog.id),
        LIFECYCLE_PUBLISHED_ID,
        me,
    )?;
    db.create_concept(
        &scheme.id,
        "Playback speed control",
        &[],
        "Lets a listener make the reading faster or slower.",
        Some(&listen.id),
        LIFECYCLE_PUBLISHED_ID,
        me,
    )?;
    db.create_concept(
        &scheme.id,
        "Download as audio",
        &[],
        "Retired. Listening now happens in the page.",
        Some(&listen.id),
        LIFECYCLE_DEPRECATION_ID,
        me,
    )?;

    print!(
        "{}",
        db.export_turtle(&scheme.id, Some("https://example.com/product/"), false)?
    );
    Ok(())
}
