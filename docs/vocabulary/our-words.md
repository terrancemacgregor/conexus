# Our words

[[home]]

Conexus keeps its own words in Conexus. The list is named "Conexus terms". It
is a taxonomy: each term is below the thing it is a kind of or a part of.

## The files

| File | What it is |
|---|---|
| `conexus-terms.json` | The source. Each term has a word, a definition, and its child terms. |
| `conexus-vocab.ttl` | The same terms as a SKOS file. A script makes this file. Do not edit it. |

## Add or change a term

1. Open `conexus-terms.json`.
2. Add the term below its parent term. Give it a `word` and a one-line `definition`.
3. Run `scripts/vocabulary.py ttl` to make the SKOS file again.

Add a term only when this project already uses the word.

## See the terms in the editor

1. Start Conexus: `conexus serve`.
2. Run `scripts/vocabulary.py load --server http://127.0.0.1:8787`.
3. Open the editor and click **Conexus terms** below Taxonomies.

The command stops if the server already has a list with that name.

## The strategy of the tree

A taxonomy hierarchy strategy is the rule that decides which term goes below
which term. This tree uses the form strategy. One set of terms can have more
than one tree, each with a different strategy. In SKOS, each tree is one
concept scheme.
