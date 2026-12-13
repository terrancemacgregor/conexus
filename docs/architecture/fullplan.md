# Conexus full plan

[[home]] · [[plans]] · [[distribution-plan]]

This is the working plan for Conexus. [[plans]] is the short product brief. This file is the full plan: what we ship, what we refuse, how the pieces fit, and in what order we build.

**Tagline:** The edge hiding in plain sight: your connected terms.

## 1. What we are building

Conexus is an embeddable open-source library. It sits in front of a local knowledge organization system. Agents and programs talk to it through a REST API described in OpenAPI. 

A knowledge type is a way of organizing and structuring information for the semantic web.  While there are many types of knowledge, the first knowledge type that we will implement is a glossary type. A term is an official word plus a definition. The type id in the API and in the database is `glossary`. This type was called a terms list before, with the id `terms-list`. A caller that still sends the old id gets a glossary, and a database that holds it is moved over when it is opened. 

The knowledge types make a ladder. Each type adds one thing to the type before it.

1. Glossary: a word plus a definition. Done.
2. Taxonomy: adds a tree. A term can have a parent in the same list. Nobody makes a taxonomy directly. A glossary becomes a taxonomy when the first term gets a parent, and it is a glossary again when the last parent is removed. The type id is `taxonomy`. Done.
3. Thesaurus: adds links between related terms. Not built.
4. SKOS: adds a namespace, and a fixed id for each term. A glossary or a taxonomy is promoted to it, and a tree stays a tree (`skos:broader` in the Turtle file). Follows W3C SKOS. A promotion never moves down. The type id is `skos`. This type was called a controlled vocabulary before, with the id `controlled-vocabulary`. That name is the general name for every list of agreed terms, so it was wrong for one step. A caller that still sends the old id gets SKOS, and a database that holds it is moved over when it is opened. Done.
5. Ontology: adds formal classes and properties. Not built.

The library includes a reporting engine for generating branded outputs like training materials and glossaries.

A project would embed a version of this library to build their own local glossary. Users include team members, training teams, software teams, marketers, other Conexus knowledge based systems  and agents.

## 2. Why it exists

People use different words for the same thing, and the same word for different things. Search misses records. Teams talk past each other. Software guesses. Training stays slow because there is no single list of what the project means.

Business problems this plan attacks:

1. You miss sales because the right terms aren't used.
2. Bad definitions cause expensive mistakes and misunderstanding.  
3. You miss out on opportunities because our knowledge stays disconnected.

Connected terms allow for faster training products, seamless onboarding, and better products to sell, and better agentic development.

## 3. Deliverable

- Language: Rust
- Scope: one project, on the local machine
- Store: SQLite
 
- Knowledge Based System API
	- REST, OpenAPI, CRUD
- Reporting Engine:
	- Branding on reports: project name or logo on the export
	- 
- Terms-List - knowledge based system.
	- REST with OpenAPI interface, full CRUD
	- Reporting Engine - Export the terms as HTML


## 7. Domain model

## Knowledge-based system

A container. Fields:

- `id` (uuid_v4) 
- `knowledge_based_system_name` (string) 
- `type` (`glossary` or `skos`)
- `supported_language`  (example: en for english)
- `namespace` (SKOS list only. An absolute http or https address that ends in `/` or `#`. Set by promotion and never changed after that)
- `prefix` (SKOS list only. Lowercase letters, digits and underscores, and the first one is a letter)

## LifeCycle Status
Both knowledge base systems and their deliverables will use life cycle status ID.  It is a common status throughout many published objects.
- lifecycle_status_id (uuid_v4)
- lifecycle_status_name (string) (examples: draft, deprecation, published)

## Versioning
We version every item, not only knowledge-based systems. Terms, systems, and later types all use one `version` table. Each change gets a row with the object id, object type, version number, timestamp, the full state stored as a JSON blob, and an optional user ID.

### Term  KnowledgeBasedSystem (only when `type` is `glossary` or `skos`)

- `id` (uuid_v4)
- `word` (official word, unique inside that system)
- `definition` (what this project means by that word)
- `lifecycle_status_id`

A term on a SKOS list also has:

- `concept_id` (same character rule as the prefix, unique inside that system. It comes from the word: "Bank transaction" gives `bank_transaction`. It never changes, and it is never used again, even after its term is deleted)
- `notation` (optional. Starts as the prefix, a dot, and the concept id)
- `alt_labels` (optional. Other names for the term. One may not repeat the word of its own term or the word of another term in that system)

### Promotion

A SKOS list is not created directly. A glossary is promoted to one.

- Promotion changes the list in place. The list keeps its id and every term keeps its id.
- Promotion is a saved change. The list and every term get a new version with the name of the user.
- No lifecycle status changes. A draft stays a draft.
- A dry run comes first. It changes nothing. It returns the concept id and notation for every term, and every problem that blocks the promotion: two terms with the same concept id, two terms with the same word, a namespace or a prefix that is not valid.
- A promotion is refused while a problem remains.
- A term added after promotion must have a concept id. Conexus suggests one from the word.
- There is no demotion.

## 8. API

The single source of truth is the OpenAPI specification stored as a YAML file named conexus-openapi.yaml.

Resources:

- `GET/POST /v1/knowledge-based-systems`
- `GET/PATCH/DELETE /v1/knowledge-based-systems/{systemId}`
- `GET/POST /v1/knowledge-based-systems/{systemId}/items`
- `GET/PATCH/DELETE /v1/knowledge-based-systems/{systemId}/items/{itemId}`
- `POST /v1/knowledge-based-systems/{systemId}/promote`
- `GET /v1/knowledge-based-systems/{systemId}/export?format=turtle`

Behavior:

- Create, read, update, delete knowledge-based systems
- Create, read, update, delete items inside a knowledge-based system
- If the knowledge-based system type does not support items, item routes return 409. 
- Missing knowledge-based system or item returns 404.
- Promote a glossary to a SKOS list, with a dry run. A second promotion, or a blocked one, returns 409.
- Export a SKOS list as a Turtle file. Labels and definitions carry the language of the list.



OpenAPI is the public contract for both RESTful calls and internal application calls.   The library can be called either through an HTTP server and a RESTful interface or from a direct call to its internal application interface.


## 10. Library (Rust)

One crate (Rust package) to start. Split only when the codebase gets too big to manage in one crate.
Just say the host project embeds the library and calls its functions or the REST API.
- WebAssembly for JavaScript
- C bindings for Python and anything that can call C

Core stays one Rust codebase. Bindings wrap it. They do not fork the model.

## 11. Reporting

### Header template

- Provides the shared branding header containing the project name and logo for use across all reports.

### Output abstraction layer

- Defines a common interface for generating reports in different formats.
- Allows swapping output formats without changing the reporting logic.
- v1 implements HTML only; other formats can be added later.

### All knowledge-based systems reporting

- Generates a branded overview of every knowledge-based system in the library.
- Includes id, name, type, lifecycle status, and summary counts by type and status.
- Uses the header template for branding.
- Uses the output abstraction layer to produce the report.
- Export format: HTML.

### Knowledge-based system reporting

- Generates a branded HTML report for a single knowledge-based system.
- Displays the system's terms with their words and definitions.
- Uses the header template for branding.
- Uses the output abstraction layer to produce the report.
- Export format: HTML.


## 13. Versioning

### Rust crate library versioning

- The entire Conexus library is packaged and released as a single Rust crate
- The crate version tracks all changes to the core codebase
- Example: conexus-v0.8.3

### SQLite database file versioning

- The SQLite engine version, such as 3.45
- The schema version tracks our table structure changes
- Example: schema-v4

### OpenAPI contract versioning

- The OpenAPI specification is the public contract for all API calls
- Changes to endpoints or behavior require a new contract version
- Example: openapi-v1.1

### Item versioning

- One `version` table for every item: knowledge-based systems, terms, and later types
- Each object has its own version numbers
- A change stores a JSON snapshot of that object so it can be rolled back
- Example: term Car at version 3, system glossary at version 2

  
# Milestones
## Milestone 1: Define database objects
- Identify and document all core data objects (systems, terms, lifecycle status, versions, etc).
	- Define structure, relationships, and constraints via DDL

---
## Milestone 2: Database Building

- Provide a sensible default SQLite filename and location that works across operating systems. Let the host project override the default path.
- Create the SQLite database file from the DDLs.

- Database System Functions
	- Seed lookup and system library tables.
	- Clear lookup and system library tables.
-  Database User Inserted Functions
	- Seed test data
	- Clear test data 

- Database CI/CD
	- Set up migrations

## Milestone 3: Rust Crate Setup 
- Rust crate.
- Crate versioning def and setup
- CI/CD Automation
---

## Milestone 4: Business Logic Layer
  
- In-process create / read / update / delete for systems and terms.
- Reject term writes when the type does not hold terms.
- Lookup a term by word inside a system.
- 
- Tests around Car, Engine, Tire.

Done when the in-process API can create the system, write the three terms, read them back, update Tire, delete Engine, and fetch a term by word.--

## Milestone 5: Tests, seed data, and validation

- Comprehensive tests on the in-process loop.
- Seed data and alternate test sets.
- Validate the full create / read / update / delete / lookup loop before any HTTP surface exists.
---

## Milestone 6: Reporting engine
- Header template: project name and logo.
- Output abstraction layer.
- Knowledge-based system report: branded HTML of words and definitions.
- All-systems overview report: branded HTML with id, name, type, lifecycle status, and counts.
- Export the terms as HTML
Done when Car and Tire (Engine deleted) appear correctly in branded HTML.


## Milestone 7: Lock Interface Contract

- Write `conexus-openapi.yaml` from the working in-process interface, not the other way around.
- Keep this plan in sync when the product changes.
- OpenAPI is the public contract for HTTP and for internal application calls.  

Done when the YAML describes the behavior already proven in Milestones.

--- 

## Milestone 8: Interface Implementation
 
- Serve the OpenAPI routes.
- Same behavior as in-process operations.
- 404 for missing system or item.
- 409 when the system type does not support items.

Done when we can run tests  for CRUD that works over HTTP with no behavior drift from the in-process path.

---

## Milestone 9: Package front-end clients
  
- Clients call the API.
- WebAssembly and C bindings. Core stays one Rust codebase. They do not fork the model
- Publish the crate to crates.io and attach the OpenAPI YAML plus bindings to GitHub releases for easy download.
- Build and run automated tests against the WebAssembly and C bindings to confirm they behave identically to the core.
- Include a small HTTP binary in the crate so the library can also run as a standalone service.
- Document that the HTTP binary has no authentication, so any local process can access it.
---