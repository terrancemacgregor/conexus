# Conexus project rules

**Tagline:** The edge hiding in plain sight: your connected terms.

The source of truth for what this project is and what it ships is
[architecture/fullplan.md](architecture/fullplan.md). Read it before writing
anything that describes the product: the README, the documentation pages inside
the app, report wording, or a commit message. If this file and the plan ever
disagree, the plan wins and this file gets fixed.

## What Conexus is

Conexus is an embeddable open-source library. It sits in front of a local
knowledge organization system. Agents and programs talk to it through a REST API
described in OpenAPI, and a host project can also call it in process.

A knowledge type is a way of organizing and structuring information for the
semantic web. There are many knowledge types. The first one Conexus implements
is a **glossary**: a flat set of agreed terms, with no relationships between
them. A term inside it is an official word plus a definition, and the word is unique
inside one list.

The second type is a **SKOS list**. A glossary is promoted to one.
It is still a flat list, but the list has a namespace and each term has a fixed
concept id.

A **taxonomy** is a tree over the terms of one glossary. It has one plain
sentence that says the rule its terms are grouped by, the taxonomy hierarchy
strategy. One glossary can have many taxonomies. The ontology is not built.

The plan defines a term. It does not define the container, so the wording above
is the one this project uses for the list itself. Keep it consistent everywhere:
a glossary is the set, a term is one word plus its meaning. Every screen,
document and message says glossary, and the type id in the API and in the
database is `glossary`. The type was called a terms list before, with the id
`terms-list`. A caller that still sends the old id gets a glossary, and a
database that holds it is moved over when it is opened.

Conexus also includes a reporting engine that produces branded output, such as
training material and glossaries.

A project embeds a version of the library to build its own local glossary. The
people and things that use it are team members, training teams, software teams,
marketers, agents, and other Conexus knowledge-based systems.

## Why it exists

People use different words for the same thing, and the same word for different
things. Search misses records. Teams talk past each other. Software guesses.
Training stays slow because there is no single list of what the project means.

The three business problems it attacks:

1. You miss sales because the right terms are not used.
2. Bad definitions cause expensive mistakes and misunderstanding.
3. You miss opportunities because your knowledge stays disconnected.

Connected terms give faster training products, seamless onboarding, better
products to sell, and better agentic development.

## What it is not

- Not a cloud service and not an account. It runs on one machine, on one project.
- Not a dictionary of general English. It holds what **this** project means.
- Not a schema for the whole semantic web yet. Only the glossary and the SKOS list exist.

## Shape of the code

- Rust, one crate, SQLite in one file, scope of one project on the local machine.
- `api/conexus-openapi.yaml` is the public contract for HTTP calls and for
  in-process calls. Write the contract from working behaviour, not the reverse.
- Everything is versioned in one `version` table: systems, terms, and later
  types. Each change stores a full JSON snapshot with a timestamp and the person
  who made it, so anything can be read back or restored.
- The HTTP binary has no authentication. Any local process can call it.
- The editor is one HTML file served from the binary. No build step.

## Interface rules

These hold for every screen in the editor. They are not suggestions.

- **No pop-ups. One page for one thing.** A click on a thing opens the page of
  that thing, at its own address. Do not open a window over the screen to show
  a thing or to change a thing. Example: a click on a term in a thesaurus opens
  the page of that term, and the Back control goes to the thesaurus. A new
  screen must follow this rule. The windows that are in the editor now move to
  pages one at a time.
- **Every box you can type in shows a live count**, in the form `12 of 240`,
  in the same place: the label row for a dialog, the line under the box
  everywhere else. Use `counterFor(field, kind)` or `metaFor(field, kind, saved)`
  in `src/ui/index.html`. The limit comes from the server at `/v1/limits`, so
  the count and the rule can never disagree. A field over its limit turns the
  count red and says how much to cut.
- **No Edit buttons.** A field that can be changed is already a box. It saves
  itself a moment after you stop typing, and again when you click away, and the
  line under it says Typing, Saving, or Saved. Use `typeToSave`.
- **A value that is picked, not typed** (status, language) shows as a tag with a
  small pencil beside it. The pencil swaps in the picker, and choosing saves.
  Use `factField`.
- **Nothing decorative.** No coloured edges, no accent stripes on panels. Colour
  means something: brand for what is selected, green for published, amber for
  in progress, red for a problem.
- **Content is left aligned** to the same edge as the toolbar above it. Boxes
  and tables fill the panel. Only long prose gets a reading width.
- **Long text never breaks a screen.** Tables clamp to a few lines and end with
  an ellipsis. The whole thing is readable on the page for that one thing.

## Writing rules for this project

- Describe the product in the words of the plan. Do not invent a new definition
  of Conexus, a knowledge type, or a term.
- Plain words, grade 10 reading level.
- Write all documentation and all tutorials in ASD-STE100, Simplified Technical
  English. This includes the README, the files in `docs`, the `/docs` pages in
  the app, and the words of the tutorial in `src/ui/tutorial.md`. Use short
  sentences: 20 words at most for an instruction, 25 at most for a description.
  Use the active voice and the present tense. Give one instruction in one
  sentence, and start it with the verb. Use the same word for the same thing
  each time. Write one topic in one paragraph.
- No em dashes, en dashes, curly quotes, ellipsis characters, or non-breaking
  spaces anywhere: code, docs, HTML, commit messages.
- The documentation pages inside the app (`/docs`) are part of the product. When
  the plan changes, change them in the same commit.

## Commit rules

- A commit message says what changed and why, in plain words.
- Never add a co-author line, a generator line, a tool name, or any other
  attribution for the tools used to write the code. The author of every commit
  is the person who owns this repository.
