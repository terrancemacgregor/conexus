# Version graph

[[version-standard]] · [[distribution-plan]]

This is a concept page. The goal here is to work out a version number from what changed, without a person deciding it.

## Step 1: List what the project promises

Write down the things outside people depend on. That list, and nothing else, is what a version number talks about.

**Example**

`contract/conexus.contract.txt`

```sh
# Generated. Do not edit.
GET    /v1/knowledge-based-systems
POST   /v1/knowledge-based-systems
char  *conexus_lookup(void *handle, const char *system_id, const char *word)
```

## Step 2: Write the rule for each kind of change

Say in plain words which kinds of change are major, which are minor, and which are patch. This file is written once by a person and then never guessed at again.

**Example**

`contract/rules.txt`

```sh
line removed   major
line changed   major
line added     minor
nothing moved  patch
```

## Step 3: Record the list at every release

At each release, save the state of that list into the repository. The saved file is the record of what you promised last time.

**Example**

```sh
$ git tag v1.2.0
# contract/conexus.contract.txt is now the record of version 1.2.0
```

## Step 4: Compare the new state to the last record

Before the next release, build the list again and compare it against the saved one. The result is a set of differences, not an opinion.

**Example**

```sh
- GET    /v1/knowledge-based-systems
+ GET    /v1/systems
+ GET    /v1/systems/{system_id}/report
```

## Step 5: Label each difference and keep the worst one

Look up every difference in the rules and give it a label. The worst label found is the version bump, and nothing else in the code can change that answer.

**Example**

```sh
/v1/knowledge-based-systems removed   major
/v1/systems added                     minor
/v1/systems/{system_id}/report added  minor

worst label = major   ->   1.2.0 becomes 2.0.0
```
