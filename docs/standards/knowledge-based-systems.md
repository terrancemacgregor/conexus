# Knowledge-based systems

[[home]]

These are kinds of knowledge organization systems. SKOS is a simple way to put some of them on the web. See [[skos-2009]].

## Contents

- [[#Term lists]]
- [[#Authority files]]
- [[#Synonym rings]]
- [[#Subject heading lists]]
- [[#Classification schemes]]
- [[#Taxonomies]]
- [[#Thesauri]]
- [[#Folksonomies]]
- [[#Semantic networks]]
- [[#Ontologies]]

## Term lists

### Definition

A flat list of allowed words. A glossary or a pick list. No tree, and no "this is broader than that."

### Why it helps

Everyone picks from the same short list, so records stay clean and software does not have to guess.

### Example

Country codes. The United States is `US`, not "USA" in one form and "United States" in another. See [ISO 3166 country codes](https://www.iso.org/iso-3166-country-codes.html).

## Authority files

### Definition

The official name for a person, place, organization, or work. Other spellings point to that one name.

### Why it helps

Mark Twain and Samuel Clemens are the same person. Search and catalogs can treat them as one.

### Example

The Library of Congress official name for Mark Twain is "Twain, Mark, 1835-1910." A search for Quintus Curtius Snodgrass still leads there. See [Library of Congress Names](https://id.loc.gov/authorities/names.html).

## Synonym rings

### Definition

A group of words treated as the same for search. No official "best" word. They just match each other.

### Why it helps

A person can type car, auto, or automobile and still find the same records.

### Example

Car, auto, automobile, and motorcar all retrieve the same set of results. See [WordNet entry for car](http://wordnetweb.princeton.edu/perl/webwn?s=car).

## Subject heading lists

### Definition

Agreed headings for what a work is about. Used to describe a book, article, or record.

### Why it helps

Two catalogers pick the same heading, so all works on that topic sit together.

### Example

A book about cars gets the heading "Automobiles," not "Cars" in one library and "Motor vehicles" in another. See [Library of Congress Subject Headings](https://id.loc.gov/authorities/subjects.html).

## Classification schemes

### Definition

A numbered or coded tree for putting things in a class, often for shelves or files.

### Why it helps

Each item gets one place in the tree, so you can browse nearby items and keep a collection in order.

### Example

In Library of Congress Classification, automobiles sit under class T (Technology), then TL (motor vehicles). See [Library of Congress Classification](https://id.loc.gov/authorities/classification).

## Taxonomies

### Definition

A hierarchy of categories. Often used on websites, shops, and products.

### Why it helps

A user can drill from a big category into a smaller one, like Vehicles, then Cars, then Sedans.

### Example

Google's product taxonomy has Vehicles and Parts, then Vehicle Parts and Accessories, then Motor Vehicle Parts. See [Google product taxonomy](https://support.google.com/merchants/answer/6324436).

## Thesauri

### Definition

Preferred terms, synonyms, broader, narrower, and related links. [[iso-25964]] describes this family.

### Why it helps

You get one official word, the other words that mean the same thing, and how terms sit above, below, or beside each other.

### Example

In the UNESCO Thesaurus, the official word is "Primary education." "Elementary education" points to that same term, and it sits under "Educational levels." See [UNESCO Thesaurus: Primary education](https://vocabularies.unesco.org/browser/thesaurus/en/page/?uri=http://vocabularies.unesco.org/thesaurus/concept9290).

## Folksonomies

### Definition

Tags people invent as they go. Not controlled in advance.

### Why it helps

New topics show up fast, in the words people actually use, with no committee waiting to approve a term.

### Example

On Flickr, people tag photos `sunset`, `beach`, or `golden-hour`. Those tags are not a fixed official list. See [Flickr tags](https://www.flickr.com/photos/tags).

## Semantic networks

### Definition

Ideas linked by many kinds of relationship, not only broader and related. A word can have several senses, each with its own links.

### Why it helps

Software can tell that a bank can be a river edge or a money place, and can follow richer links than a simple tree.

### Example

In WordNet, "car" as a vehicle has parts like "brake" and kinds like "sedan," and it is not mixed up with "car" as a railroad car. See [WordNet](https://wordnet.princeton.edu/).

## Ontologies

### Definition

A stricter model with types, rules, and logic. SKOS is lighter than this.

### Why it helps

Software can check facts and infer new ones, not only look up a term. A sedan is a car, a car is a vehicle, so a sedan is a vehicle.

### Example

schema.org says a `Car` is a kind of `Vehicle`, and a `Vehicle` can have a `brand` and a `model`. See [schema.org Car](https://schema.org/Car).
