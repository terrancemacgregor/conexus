//! The Conexus command line.
//!
//! Everything Conexus does can be done from here, with no browser and no
//! server running. That is on purpose. The library is the product; the editor
//! is one optional face on top of it.
//!
//! Setting up which model to call lives here and nowhere else. The HTTP server
//! has no authentication, so anything on this machine can call it. A setup that
//! could be written over HTTP would let any of those quietly point the address
//! at a service they own and have your documents sent there. Reading the setup
//! over HTTP is fine. Writing it is not.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use conexus::extract::{self, KeySource, ProviderConfig};
use conexus::http::{router, AppState};
use conexus::models::{
    holds_terms, LIFECYCLE_DRAFT_ID, TYPE_SKOS, TYPE_GLOSSARY,
};
use conexus::{default_db_path, Conexus, ConexusError, PromotionPreview, PromotionRequest};

const USAGE: &str = "\
conexus: a local knowledge-based system. The first knowledge type is a terms
list. A glossary can be promoted to a SKOS list.

  conexus serve [--bind HOST:PORT] [--name PROJECT]
      Run the editor and the REST API. No authentication: anything on this
      machine can call it.

  conexus lists
      Every knowledge system in this project.

  conexus terms <list>
      Every term on one list. <list> is a name or the start of an id.

  conexus search <text> [--json]
      Find a text in every list. Looks in the word, the other names and the
      definition of each term. Case does not matter. Archived lists are not
      searched.

  conexus promote <list> --namespace URL --prefix NAME [--dry-run]
                         [--id WORD=CONCEPT_ID]
      Promote a glossary to a SKOS list. The list gets a
      namespace, and every term gets a fixed concept id made from its word.
      Add --dry-run to see the concept ids and any problem, and change
      nothing. Use --id to choose the concept id of one term, as many times
      as needed. Promotion only goes up: it cannot be undone.

  conexus export <list> [--format turtle]
      Print a SKOS list as a SKOS file in Turtle.

  conexus read <file> [--into <list>] [--no-model] [--yes] [--replace] [--json]
      Find the terms a document defines. Prints what it found and writes
      nothing. Add --yes to put the new ones on a list as drafts. Add
      --replace as well to also take the ones that say something else.
      With no --into, --yes makes a new list named after the file.

  conexus model show
  conexus model set [--provider ID] [--url ADDRESS] [--model NAME]
                    [--key KEY | --key-stdin | --keychain ITEM | --no-key]
  conexus model models          Which models your key can actually reach.
  conexus model test            One tiny call, to prove it works.
  conexus model forget          Take the whole setup off this machine.
  conexus model providers       The services Conexus knows how to call.

  conexus connectors
      Every dictionary connector, and whether it is available.

  conexus lookup <word> --from personal|wiktionary [--language LANG]
                        [--into <list>] [--json]
      Look up a word through a dictionary connector. --into is required
      for personal, so Conexus knows which list to read.

  conexus define <word> --into <list> [--from wiktionary]
                        [--sense ID | --ordinal N] [--language LANG]
                        [--definition TEXT] [--pos POS]
      Import a definition into a glossary. With --from wiktionary, look
      the word up and save one sense. With --definition, save a personal
      definition.

  conexus authors
  conexus author add <name> [--type person|organization|standards-body]
                            [--url URL] [--notes TEXT]
  conexus author set <author> [--name NAME] [--type TYPE] [--url URL]
                              [--notes TEXT]
  conexus author delete <author>

Every command takes --db PATH. The default is conexus.sqlite in this folder.

The key is looked for in this order: the CONEXUS_API_KEY environment
variable, then a keychain item if you named one, then the database. A model
running on this machine through Ollama or LM Studio needs no key at all.
";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(Trouble::Usage(message)) => {
            eprintln!("{message}");
            eprintln!("\nRun `conexus --help` to see every command.");
            ExitCode::from(2)
        }
        Err(Trouble::Failed(message)) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

enum Trouble {
    /// The command was typed wrong. Say what, and point at the help.
    Usage(String),
    /// The command was right and the work did not succeed.
    Failed(String),
}

impl From<ConexusError> for Trouble {
    fn from(error: ConexusError) -> Self {
        Trouble::Failed(error.to_string())
    }
}

impl From<std::io::Error> for Trouble {
    fn from(error: std::io::Error) -> Self {
        Trouble::Failed(error.to_string())
    }
}

type Done = Result<(), Trouble>;

/// The flags every command shares, pulled out of the arguments wherever they
/// appear, so `conexus --db x read f` and `conexus read f --db x` both work.
struct Common {
    db_path: PathBuf,
    rest: Vec<String>,
}

fn take_common(args: Vec<String>) -> Result<Common, Trouble> {
    let mut db_path: Option<PathBuf> = std::env::var("CONEXUS_DB").ok().map(PathBuf::from);
    let mut rest = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--db" {
            let value = args
                .next()
                .ok_or_else(|| Trouble::Usage("--db needs a path after it.".into()))?;
            db_path = Some(PathBuf::from(value));
        } else {
            rest.push(arg);
        }
    }
    Ok(Common {
        db_path: db_path.unwrap_or_else(default_db_path),
        rest,
    })
}

fn open(common: &Common) -> Result<Conexus, Trouble> {
    let db = Conexus::open_path(&common.db_path)?;
    db.seed_lookups()?;
    Ok(db)
}

fn run() -> Done {
    let common = take_common(std::env::args().skip(1).collect())?;
    let mut rest = common.rest.iter().map(String::as_str);
    match rest.next() {
        None | Some("--help") | Some("-h") | Some("help") => {
            println!("{USAGE}");
            Ok(())
        }
        Some("--version") | Some("-V") => {
            println!("conexus {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("serve") => serve(&common),
        Some("lists") => lists(&common),
        Some("terms") => terms(&common, rest.next()),
        Some("search") => search(&common),
        Some("promote") => promote(&common),
        Some("export") => export(&common),
        Some("read") => read(&common),
        Some("model") => model(&common, rest.next()),
        Some("connectors") => connectors(&common),
        Some("lookup") => lookup_word(&common, rest.next()),
        Some("define") => define_word(&common, rest.next()),
        Some("authors") => authors(&common),
        Some("author") => author_cmd(&common, rest.next()),
        Some(other) => Err(Trouble::Usage(format!("There is no `{other}` command."))),
    }
}

/// Find one flag's value in the arguments.
fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let at = args.iter().position(|arg| arg == name)?;
    args.get(at + 1).map(String::as_str)
}

fn has(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| arg == name)
}

/* ---------- serve ---------- */

fn serve(common: &Common) -> Done {
    let bind = flag(&common.rest, "--bind").unwrap_or("127.0.0.1:8787").to_string();
    let project_name = flag(&common.rest, "--name").unwrap_or("Conexus").to_string();
    let db = open(common)?;
    let db_path = common.db_path.clone();

    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(async move {
        let app = router(AppState {
            db: Arc::new(Mutex::new(db)),
            project_name,
        });
        let listener = tokio::net::TcpListener::bind(&bind)
            .await
            .map_err(|error| Trouble::Failed(format!("cannot listen on {bind}: {error}")))?;
        eprintln!(
            "conexus listening on http://{bind} (no authentication). db={}",
            db_path.display()
        );
        eprintln!("the model setup is read only over HTTP. change it with `conexus model set`.");
        axum::serve(listener, app)
            .await
            .map_err(|error| Trouble::Failed(error.to_string()))
    })
}

/* ---------- looking at what is there ---------- */

fn lists(common: &Common) -> Done {
    let db = open(common)?;
    let systems = db.list_systems()?;
    if systems.is_empty() {
        println!("No knowledge systems yet. The editor makes one, or use the API.");
        return Ok(());
    }
    for system in systems {
        let count = db.list_terms(&system.id).map(|t| t.len()).unwrap_or(0);
        println!(
            "{}  {:<32} {:<12} {} terms",
            &system.id[..8],
            cut(&system.knowledge_based_system_name, 32),
            system.system_type,
            count
        );
    }
    Ok(())
}

fn terms(common: &Common, which: Option<&str>) -> Done {
    let which = which.ok_or_else(|| Trouble::Usage("Say which list: `conexus terms <list>`.".into()))?;
    let db = open(common)?;
    let system = find_list(&db, which)?;
    let terms = db.list_terms(&system.id)?;
    if terms.is_empty() {
        println!("{} has no terms yet.", system.knowledge_based_system_name);
        return Ok(());
    }
    let vocabulary = system.system_type == TYPE_SKOS;
    for term in terms {
        let status = db
            .lifecycle_name(&term.lifecycle_status_id)
            .unwrap_or_else(|_| "unknown".into());
        if vocabulary {
            // A SKOS list names each term, so show the name.
            println!(
                "{:<24} {:<28} {:<12} {}",
                cut(&term.word, 24),
                cut(term.notation.as_deref().or(term.concept_id.as_deref()).unwrap_or(""), 28),
                status,
                term.definition
            );
        } else {
            println!("{:<24} {:<12} {}", cut(&term.word, 24), status, term.definition);
        }
    }
    Ok(())
}

/// Find a text in every list, and print one line for each term found.
fn search(common: &Common) -> Done {
    let json = common.rest.iter().any(|arg| arg == "--json");
    let text = common
        .rest
        .iter()
        .skip(1)
        .filter(|arg| *arg != "--json")
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    if text.trim().is_empty() {
        return Err(Trouble::Usage("Say what to find: `conexus search <text>`.".into()));
    }
    let db = open(common)?;
    let hits = db.search_terms(&text)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&hits).map_err(|error| Trouble::Failed(error.to_string()))?
        );
        return Ok(());
    }
    if hits.is_empty() {
        println!("No term in any list has \"{}\".", text.trim());
        return Ok(());
    }
    let mut lists: Vec<&str> = hits.iter().map(|hit| hit.knowledge_based_system_name.as_str()).collect();
    lists.sort_unstable();
    lists.dedup();
    for hit in &hits {
        let status = db
            .lifecycle_name(&hit.term.lifecycle_status_id)
            .unwrap_or_else(|_| "unknown".into());
        // A hit in an other name is not in the word, so say which name.
        let needle = text.trim().to_lowercase();
        let note = match hit.matched_in.as_str() {
            "alt_label" => hit
                .term
                .alt_labels
                .iter()
                .find(|name| name.to_lowercase().contains(&needle))
                .map(|name| format!("Other name: {name}. "))
                .unwrap_or_default(),
            _ => String::new(),
        };
        // One line for each term, so a long definition is cut. Add --json to
        // read all of it.
        println!(
            "{:<24} {:<24} {:<12} {}",
            cut(&hit.term.word, 24),
            cut(&hit.knowledge_based_system_name, 24),
            status,
            cut(&format!("{note}{}", hit.term.definition), 70)
        );
    }
    println!(
        "\n{} {} in {} {}.",
        hits.len(),
        if hits.len() == 1 { "term" } else { "terms" },
        lists.len(),
        if lists.len() == 1 { "list" } else { "lists" }
    );
    Ok(())
}

/* ---------- promote and export ---------- */

/// Every value given for a flag that may be given more than once.
fn flags<'a>(args: &'a [String], name: &str) -> Vec<&'a str> {
    args.iter()
        .enumerate()
        .filter(|(_, arg)| *arg == name)
        .filter_map(|(at, _)| args.get(at + 1).map(String::as_str))
        .collect()
}

/// The first argument after the command that is not a flag or the value of
/// one. For `promote` and `export` that is the list.
fn list_argument<'a>(args: &'a [String], takes_value: &[&str]) -> Option<&'a str> {
    let mut at = 1;
    while let Some(arg) = args.get(at) {
        if takes_value.contains(&arg.as_str()) {
            at += 2;
        } else if arg.starts_with("--") {
            at += 1;
        } else {
            return Some(arg);
        }
    }
    None
}

fn print_preview(preview: &PromotionPreview) {
    println!("namespace  {}", preview.namespace);
    println!("prefix     {}", preview.prefix);
    println!();
    if preview.concepts.is_empty() {
        println!("This list has no terms yet.");
    }
    for concept in &preview.concepts {
        println!(
            "{:<24} {:<28} {}",
            cut(&concept.word, 24),
            cut(&concept.concept_id, 28),
            concept.notation
        );
    }
    if !preview.problems.is_empty() {
        println!();
        for problem in &preview.problems {
            println!("Problem: {}", problem.message);
        }
    }
}

fn promote(common: &Common) -> Done {
    let args = &common.rest;
    let usage = "Say which list, and its namespace and prefix: \
                 `conexus promote <list> --namespace URL --prefix NAME [--dry-run]`.";
    let which = list_argument(args, &["--namespace", "--prefix", "--id"])
        .ok_or_else(|| Trouble::Usage(usage.into()))?;
    let namespace = flag(args, "--namespace").ok_or_else(|| Trouble::Usage(usage.into()))?;
    let prefix = flag(args, "--prefix").ok_or_else(|| Trouble::Usage(usage.into()))?;

    let db = open(common)?;
    let system = find_list(&db, which)?;

    // --id "Bank transaction=bank_line" picks the concept id of one term.
    let mut request = PromotionRequest {
        namespace: namespace.to_string(),
        prefix: prefix.to_string(),
        ..PromotionRequest::default()
    };
    for pair in flags(args, "--id") {
        let (word, concept_id) = pair.split_once('=').ok_or_else(|| {
            Trouble::Usage(format!("--id needs WORD=CONCEPT_ID, and got {pair}."))
        })?;
        let term = db.get_term_by_word(&system.id, word.trim()).map_err(|_| {
            Trouble::Failed(format!(
                "{} has no term called {}.",
                system.knowledge_based_system_name,
                word.trim()
            ))
        })?;
        request.concept_ids.insert(term.id, concept_id.trim().to_string());
    }

    let preview = db.preview_promotion(&system.id, &request)?;
    print_preview(&preview);

    if has(args, "--dry-run") {
        eprintln!(
            "\nNothing was changed. {}",
            if preview.can_promote {
                "Run it again without --dry-run to promote."
            } else {
                "Fix the problems first."
            }
        );
        return Ok(());
    }
    if !preview.can_promote {
        return Err(Trouble::Failed(format!(
            "\n{} was not promoted. Fix the problems above. A concept id for one term \
             is set with --id WORD=CONCEPT_ID.",
            system.knowledge_based_system_name
        )));
    }
    let promoted = db.promote_to_skos(&system.id, &request, author().as_deref())?;
    eprintln!(
        "\n{} is now a SKOS list with {} terms.",
        promoted.knowledge_based_system_name,
        preview.concepts.len()
    );
    Ok(())
}

fn export(common: &Common) -> Done {
    let args = &common.rest;
    let which = list_argument(args, &["--format"]).ok_or_else(|| {
        Trouble::Usage("Say which list: `conexus export <list> --format turtle`.".into())
    })?;
    match flag(args, "--format") {
        None | Some("turtle") | Some("ttl") => {}
        Some(other) => {
            return Err(Trouble::Usage(format!(
                "There is no {other} export. The one format is turtle."
            )))
        }
    }
    let db = open(common)?;
    let system = find_list(&db, which)?;
    if system.system_type != TYPE_SKOS {
        return Err(Trouble::Failed(format!(
            "{} is a {}, not a SKOS list. Promote it first with `conexus promote`.",
            system.knowledge_based_system_name, system.system_type
        )));
    }
    print!("{}", db.export_turtle(&system.id)?);
    Ok(())
}

/// Match a list by the start of its id, or by name, however it is capitalized.
/// Refuses a name that matches more than one rather than guessing.
fn find_list(db: &Conexus, which: &str) -> Result<conexus::KnowledgeBasedSystem, Trouble> {
    let systems = db.list_systems()?;
    let needle = which.to_lowercase();
    let hits: Vec<_> = systems
        .iter()
        .filter(|system| {
            system.id.to_lowercase().starts_with(&needle)
                || system.knowledge_based_system_name.to_lowercase() == needle
        })
        .collect();
    match hits.len() {
        1 => Ok(hits[0].clone()),
        0 => Err(Trouble::Failed(format!(
            "No knowledge system here is called {which}. Run `conexus lists` to see them."
        ))),
        _ => Err(Trouble::Failed(format!(
            "{which} matches {} of them. Use the id instead.",
            hits.len()
        ))),
    }
}

fn cut(words: &str, width: usize) -> String {
    if words.chars().count() <= width {
        return words.to_string();
    }
    let mut out: String = words.chars().take(width.saturating_sub(1)).collect();
    out.push('.');
    out
}

/* ---------- read a document ---------- */

fn read(common: &Common) -> Done {
    let args = &common.rest;
    let path = args
        .get(1)
        .filter(|arg| !arg.starts_with("--"))
        .ok_or_else(|| Trouble::Usage("Say which file: `conexus read <file>`.".into()))?;
    let text = std::fs::read_to_string(path)
        .map_err(|error| Trouble::Failed(format!("cannot read {path}: {error}")))?;
    extract::check_size(&text)?;

    let db = open(common)?;
    let into = match flag(args, "--into") {
        Some(which) => Some(find_list(&db, which)?),
        None => None,
    };
    if let Some(system) = &into {
        if !holds_terms(&system.system_type) {
            return Err(Trouble::Failed(format!(
                "{} is a {}, which does not hold terms.",
                system.knowledge_based_system_name, system.system_type
            )));
        }
    }

    // The plain reading pass first, and always. It calls nobody.
    let text_pass = extract::from_text(&text);

    let config = extract::config_from(&db)?;
    let mut model_pass = Vec::new();
    let mut model_error: Option<String> = None;
    if has(args, "--no-model") {
        model_error = Some("--no-model was given".into());
    } else if !config.is_ready() {
        model_error = Some("no model is set up. Run `conexus model set`".into());
    } else {
        eprintln!("Asking {} to read the prose.", config.model);
        let runtime = tokio::runtime::Runtime::new()?;
        match runtime.block_on(extract::from_model(&config, &text)) {
            Ok(found) => model_pass = found,
            Err(error) => model_error = Some(error.to_string()),
        }
    }

    let candidates = extract::merge(text_pass, model_pass);

    // Mark each one against the target list, exactly as the editor does.
    let mut rows = Vec::new();
    for candidate in candidates {
        let existing = match &into {
            Some(system) => db.get_term_by_word(&system.id, &candidate.word).ok(),
            None => None,
        };
        let (status, term_id) = match existing {
            None => ("new", None),
            Some(term) => {
                let same = term.definition.trim() == candidate.definition.trim();
                (if same { "same" } else { "different" }, Some(term.id))
            }
        };
        rows.push((candidate, status, term_id));
    }

    if has(args, "--json") {
        let out: Vec<_> = rows
            .iter()
            .map(|(candidate, status, term_id)| {
                serde_json::json!({
                    "word": candidate.word,
                    "definition": candidate.definition,
                    "source": candidate.source,
                    "found_by": candidate.found_by,
                    "status": status,
                    "term_id": term_id,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    } else {
        if rows.is_empty() {
            println!("Nothing in {path} reads as a definition.");
        }
        for (candidate, status, _) in &rows {
            println!(
                "{:<10} {:<7} {:<24} {}",
                status,
                candidate.found_by,
                cut(&candidate.word, 24),
                candidate.definition
            );
        }
    }
    if let Some(why) = &model_error {
        eprintln!("The model did not run: {why}.");
    }

    if !has(args, "--yes") {
        eprintln!(
            "\n{} found. Nothing was written. Add --yes to put the new ones on a list.",
            rows.len()
        );
        return Ok(());
    }

    // Writing. New words always, and words that say something else only when
    // asked for by name, because changing an agreed definition is a decision.
    let replace = has(args, "--replace");
    let wanted: Vec<_> = rows
        .iter()
        .filter(|(_, status, _)| *status == "new" || (replace && *status == "different"))
        .collect();
    if wanted.is_empty() {
        eprintln!("\nNothing to write.");
        return Ok(());
    }

    let system = match into {
        Some(system) => system,
        None => {
            // No list was named, so make one after the file rather than guess at
            // an existing one.
            let name = list_name_for(path);
            let made = db.create_system(
                &name,
                &format!("Terms read out of {path}."),
                TYPE_GLOSSARY,
                "en",
                LIFECYCLE_DRAFT_ID,
                author().as_deref(),
            )?;
            eprintln!("Made a new list called {name}.");
            made
        }
    };

    let mut added = 0;
    let mut updated = 0;
    let mut failed = 0;
    for (candidate, status, term_id) in wanted {
        let result = match (status, term_id) {
            (&"different", Some(id)) => db
                .update_term(
                    &system.id,
                    id,
                    None,
                    Some(&candidate.definition),
                    None,
                    author().as_deref(),
                )
                .map(|_| false),
            _ => db
                .create_term(
                    &system.id,
                    &candidate.word,
                    &candidate.definition,
                    LIFECYCLE_DRAFT_ID,
                    author().as_deref(),
                )
                .map(|_| true),
        };
        match result {
            Ok(true) => added += 1,
            Ok(false) => updated += 1,
            Err(error) => {
                failed += 1;
                eprintln!("{}: {error}", candidate.word);
            }
        }
    }
    eprintln!(
        "\n{added} added as drafts, {updated} changed, {failed} refused, on {}.",
        system.knowledge_based_system_name
    );
    Ok(())
}

/// Who to record against a change. The library has no login, so the machine's
/// user name is the honest answer unless somebody says otherwise.
fn author() -> Option<String> {
    std::env::var("CONEXUS_USER")
        .ok()
        .or_else(|| std::env::var("USER").ok())
        .filter(|name| !name.trim().is_empty())
}

fn list_name_for(path: &str) -> String {
    let stem = std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Document".into())
        .replace(['_', '-'], " ");
    let stem = stem.trim();
    let mut chars = stem.chars();
    let head = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Document".to_string(),
    };
    cut(&format!("{head} terms"), conexus::models::LIMIT_NAME)
}

/* ---------- the model setup ---------- */

fn model(common: &Common, which: Option<&str>) -> Done {
    match which {
        None | Some("show") => model_show(common),
        Some("set") => model_set(common),
        Some("models") => model_models(common),
        Some("test") => model_test(common),
        Some("forget") => model_forget(common),
        Some("providers") => {
            for provider in extract::PROVIDERS {
                println!("{:<10} {:<46} {}", provider.id, provider.label, provider.base_url);
            }
            Ok(())
        }
        Some(other) => Err(Trouble::Usage(format!("There is no `model {other}` command."))),
    }
}

/// The same limits the library holds, checked here so the command line can
/// never store something a later call would refuse.
fn fits(field: &str, value: &str, limit: usize) -> Done {
    if value.chars().count() > limit {
        return Err(Trouble::Usage(format!(
            "That {field} is longer than {limit} characters."
        )));
    }
    Ok(())
}

fn model_show(common: &Common) -> Done {
    let db = open(common)?;
    let config = extract::config_from(&db)?;
    println!("service   {}", config.provider);
    println!(
        "address   {}",
        if config.base_url.is_empty() { "not set" } else { &config.base_url }
    );
    println!(
        "model     {}",
        if config.model.is_empty() { "not set" } else { &config.model }
    );
    println!("key from  {}", config.key_source.say());
    if config.has_key() {
        println!("key       {}", extract::key_hint(&config.api_key));
    }
    println!();
    if let Some(why) = config.withheld() {
        println!("{why}\n");
    }
    if config.is_ready() {
        println!("Ready. Run `conexus model test` to prove it.");
    } else {
        println!("Not ready. Set a model with `conexus model set --model NAME`.");
    }
    if matches!(config.key_source, KeySource::Environment) {
        println!(
            "Note: {} is set, so it wins over anything stored here.",
            extract::KEY_ENV
        );
    }
    Ok(())
}

fn model_set(common: &Common) -> Done {
    let args = &common.rest;
    let db = open(common)?;
    let mut touched = false;

    if let Some(provider) = flag(args, "--provider") {
        if extract::provider_by_id(provider).is_none() {
            let known: Vec<_> = extract::PROVIDERS.iter().map(|p| p.id).collect();
            return Err(Trouble::Usage(format!(
                "There is no service called {provider}. Known: {}.",
                known.join(", ")
            )));
        }
        db.set_setting(extract::SETTING_PROVIDER, provider)?;
        // Picking a service fills its address in, unless one is given here too.
        if flag(args, "--url").is_none() {
            if let Some(known) = extract::provider_by_id(provider) {
                db.set_setting(extract::SETTING_BASE_URL, known.base_url)?;
            }
        }
        touched = true;
    }
    if let Some(url) = flag(args, "--url") {
        fits("address", url, conexus::models::LIMIT_BASE_URL)?;
        db.set_setting(extract::SETTING_BASE_URL, url.trim())?;
        touched = true;
    }
    if let Some(model) = flag(args, "--model") {
        fits("model", model, conexus::models::LIMIT_MODEL)?;
        db.set_setting(extract::SETTING_MODEL, model.trim())?;
        touched = true;
    }

    // Where the key comes from. These four are exclusive: saying two of them is
    // a typo, not a preference, so it is refused rather than guessed at.
    let ways = ["--key", "--key-stdin", "--keychain", "--no-key"]
        .iter()
        .filter(|way| has(args, way))
        .count();
    if ways > 1 {
        return Err(Trouble::Usage(
            "Give only one of --key, --key-stdin, --keychain, or --no-key.".into(),
        ));
    }

    if let Some(item) = flag(args, "--keychain") {
        // Read it once now, so a name that does not work fails here and not in
        // the middle of reading a document.
        let key = extract::from_keychain(item)?;
        db.set_setting(extract::SETTING_KEYCHAIN, item)?;
        db.forget_secret(extract::SETTING_API_KEY)?;
        println!(
            "The key will be read from the keychain item {item} at the moment it is \
             needed, and {}. Nothing secret is stored in the database.",
            extract::key_hint(&key)
        );
        touched = true;
    } else if has(args, "--key-stdin") {
        let mut key = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut key)?;
        let key = key.trim();
        if key.is_empty() {
            return Err(Trouble::Failed("nothing came in on standard input.".into()));
        }
        db.set_setting(extract::SETTING_API_KEY, key)?;
        db.clear_setting(extract::SETTING_KEYCHAIN)?;
        touched = true;
    } else if let Some(key) = flag(args, "--key") {
        fits("key", key, conexus::models::LIMIT_API_KEY)?;
        db.set_setting(extract::SETTING_API_KEY, key.trim())?;
        db.clear_setting(extract::SETTING_KEYCHAIN)?;
        eprintln!(
            "Careful: a key typed on the command line goes into your shell history. \
             `--key-stdin` or `--keychain ITEM` keeps it out."
        );
        touched = true;
    } else if has(args, "--no-key") {
        db.forget_secret(extract::SETTING_API_KEY)?;
        db.clear_setting(extract::SETTING_KEYCHAIN)?;
        touched = true;
    }

    if !touched {
        return Err(Trouble::Usage(
            "Nothing to set. Give at least one of --provider, --url, --model, or a key.".into(),
        ));
    }
    println!();
    model_show(common)
}

fn ready_config(common: &Common) -> Result<ProviderConfig, Trouble> {
    let db = open(common)?;
    let config = extract::config_from(&db)?;
    if config.base_url.trim().is_empty() {
        return Err(Trouble::Failed(
            "No address is set. Run `conexus model set --provider xai`.".into(),
        ));
    }
    Ok(config)
}

fn model_models(common: &Common) -> Done {
    let config = ready_config(common)?;
    let runtime = tokio::runtime::Runtime::new()?;
    let names = runtime.block_on(extract::list_models(&config))?;
    if names.is_empty() {
        println!("The service did not name any models.");
        return Ok(());
    }
    for name in names {
        println!("{name}");
    }
    println!("\nPick one with `conexus model set --model NAME`.");
    Ok(())
}

fn model_test(common: &Common) -> Done {
    let config = ready_config(common)?;
    if config.model.trim().is_empty() {
        return Err(Trouble::Failed(
            "No model is set. Run `conexus model models` to see what your key can reach.".into(),
        ));
    }
    eprintln!("Asking {} at {}.", config.model, config.base_url);
    let runtime = tokio::runtime::Runtime::new()?;
    let answer = runtime.block_on(extract::check(&config))?;
    println!("It works. The model said: {answer}");
    Ok(())
}

fn model_forget(common: &Common) -> Done {
    let db = open(common)?;
    db.forget_secret(extract::SETTING_API_KEY)?;
    for key in [
        extract::SETTING_KEYCHAIN,
        extract::SETTING_MODEL,
        extract::SETTING_BASE_URL,
        extract::SETTING_PROVIDER,
    ] {
        db.clear_setting(key)?;
    }
    println!("The setup is off this machine.");
    if std::env::var(extract::KEY_ENV).is_ok() {
        println!(
            "Note: {} is still set in this shell, and it would still be used.",
            extract::KEY_ENV
        );
    }
    Ok(())
}

/* ---------- dictionary connectors ---------- */

fn connectors(_common: &Common) -> Done {
    for info in conexus::CONNECTORS {
        let state = if info.available { "available" } else { "reserved" };
        println!(
            "{:<14} {:<24} {:<16} {}",
            info.id,
            cut(info.label, 24),
            info.license,
            state
        );
    }
    Ok(())
}

fn lookup_word(common: &Common, word: Option<&str>) -> Done {
    let word = word.ok_or_else(|| {
        Trouble::Usage("Say the word: `conexus lookup <word> --from wiktionary`.".into())
    })?;
    let from = flag(&common.rest, "--from").unwrap_or(conexus::CONNECTOR_PERSONAL);
    let language = flag(&common.rest, "--language").unwrap_or("en");
    let into = flag(&common.rest, "--into");
    let json = has(&common.rest, "--json");
    let db = open(common)?;
    let system_id = if let Some(which) = into {
        Some(find_list(&db, which)?.id)
    } else {
        None
    };
    let entries = db.lookup_dictionary(system_id.as_deref(), from, word, language)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&entries)
                .map_err(|error| Trouble::Failed(error.to_string()))?
        );
        return Ok(());
    }
    if entries.is_empty() {
        println!("No senses for \"{word}\" in {from}.");
        return Ok(());
    }
    for entry in entries {
        let pos = entry
            .sense
            .part_of_speech
            .as_deref()
            .unwrap_or("-");
        println!(
            "{:<4} {:<10} {:<28} {}",
            entry.sense.ordinal,
            cut(pos, 10),
            cut(&entry.sense.id, 28),
            entry.definition
        );
        println!(
            "     source: {} ({})",
            entry.source.title, entry.source.identifier
        );
    }
    Ok(())
}

fn define_word(common: &Common, word: Option<&str>) -> Done {
    let word = word.ok_or_else(|| {
        Trouble::Usage(
            "Say the word: `conexus define <word> --into <list> --definition \"...\"`.".into(),
        )
    })?;
    let into = flag(&common.rest, "--into").ok_or_else(|| {
        Trouble::Usage("Say which list: `conexus define <word> --into <list>`.".into())
    })?;
    let from = flag(&common.rest, "--from");
    let language = flag(&common.rest, "--language").unwrap_or("en");
    let definition = flag(&common.rest, "--definition");
    let sense_id = flag(&common.rest, "--sense");
    let ordinal = flag(&common.rest, "--ordinal")
        .map(|value| {
            value
                .parse::<u32>()
                .map_err(|_| Trouble::Usage("--ordinal needs a number.".into()))
        })
        .transpose()?;
    let pos = flag(&common.rest, "--pos");
    let db = open(common)?;
    let system = find_list(&db, into)?;
    let (term, stored) = if let Some(definition) = definition {
        if from.is_some_and(|value| value != conexus::CONNECTOR_PERSONAL) {
            return Err(Trouble::Usage(
                "A typed --definition is a personal entry. Leave --from out, or set --from personal."
                    .into(),
            ));
        }
        db.add_personal_definition(
            &system.id,
            word,
            definition,
            pos,
            ordinal.unwrap_or(1),
            None,
        )?
    } else {
        let from = from.ok_or_else(|| {
            Trouble::Usage(
                "Say --from wiktionary, or give --definition for a personal entry.".into(),
            )
        })?;
        let entries = db.lookup_dictionary(Some(&system.id), from, word, language)?;
        let entry = if let Some(sense_id) = sense_id {
            entries
                .into_iter()
                .find(|entry| entry.sense.id == sense_id)
                .ok_or_else(|| Trouble::Failed(format!("No sense `{sense_id}` for {word}.")))?
        } else if let Some(ordinal) = ordinal {
            entries
                .into_iter()
                .find(|entry| entry.sense.ordinal == ordinal)
                .ok_or_else(|| Trouble::Failed(format!("No sense {ordinal} for {word}.")))?
        } else {
            entries
                .into_iter()
                .next()
                .ok_or_else(|| Trouble::Failed(format!("No senses for {word} in {from}.")))?
        };
        db.import_dictionary_entry(&system.id, from, &entry, None)?
    };
    println!(
        "Saved {} on {} (term {}, connector {}).",
        term.word,
        system.knowledge_based_system_name,
        &term.id[..8],
        stored.connector_id
    );
    Ok(())
}

/* ---------- authors ---------- */

fn authors(common: &Common) -> Done {
    let db = open(common)?;
    let authors = db.list_authors()?;
    if authors.is_empty() {
        println!("No authors yet. Add one with `conexus author add <name>`.");
        return Ok(());
    }
    for author in authors {
        println!(
            "{}  {:<28} {:<16} {}",
            &author.id[..8],
            cut(&author.name, 28),
            author.author_type,
            author.url.as_deref().unwrap_or("")
        );
    }
    Ok(())
}

fn author_cmd(common: &Common, action: Option<&str>) -> Done {
    match action {
        Some("add") => author_add(common),
        Some("set") => author_set(common),
        Some("delete") | Some("rm") => author_delete(common),
        Some(other) => Err(Trouble::Usage(format!(
            "There is no `author {other}` command. Use add, set, or delete."
        ))),
        None => Err(Trouble::Usage(
            "Say what to do: `conexus author add|set|delete`.".into(),
        )),
    }
}

fn author_add(common: &Common) -> Done {
    let name = list_argument(&common.rest, &["--type", "--url", "--notes"]).ok_or_else(|| {
        Trouble::Usage("Say the name: `conexus author add <name>`.".into())
    })?;
    let author_type = flag(&common.rest, "--type").unwrap_or(conexus::AUTHOR_PERSON);
    let url = flag(&common.rest, "--url");
    let notes = flag(&common.rest, "--notes").unwrap_or("");
    let db = open(common)?;
    let author = db.create_author(name, author_type, url, notes, None)?;
    println!("{}  {}", &author.id[..8], author.name);
    Ok(())
}

fn author_set(common: &Common) -> Done {
    let which = list_argument(
        &common.rest,
        &["--name", "--type", "--url", "--notes"],
    )
    .ok_or_else(|| Trouble::Usage("Say which author: `conexus author set <author>`.".into()))?;
    let db = open(common)?;
    let author = find_author(&db, which)?;
    let updated = db.update_author(
        &author.id,
        flag(&common.rest, "--name"),
        flag(&common.rest, "--type"),
        flag(&common.rest, "--url"),
        flag(&common.rest, "--notes"),
        None,
    )?;
    println!("{}  {}", &updated.id[..8], updated.name);
    Ok(())
}

fn author_delete(common: &Common) -> Done {
    let which = list_argument(&common.rest, &[]).ok_or_else(|| {
        Trouble::Usage("Say which author: `conexus author delete <author>`.".into())
    })?;
    let db = open(common)?;
    let author = find_author(&db, which)?;
    db.delete_author(&author.id)?;
    println!("Deleted {}.", author.name);
    Ok(())
}

fn find_author(db: &Conexus, which: &str) -> Result<conexus::Author, Trouble> {
    let authors = db.list_authors()?;
    let needle = which.to_lowercase();
    let mut hits: Vec<_> = authors
        .into_iter()
        .filter(|author| {
            author.id.to_lowercase().starts_with(&needle)
                || author.name.to_lowercase() == needle
                || author.name.to_lowercase().starts_with(&needle)
        })
        .collect();
    match hits.len() {
        0 => Err(Trouble::Failed(format!("No author matches `{which}`."))),
        1 => Ok(hits.remove(0)),
        _ => Err(Trouble::Failed(format!(
            "More than one author matches `{which}`. Use more of the id."
        ))),
    }
}
