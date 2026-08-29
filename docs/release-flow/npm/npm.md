# Step 3: npm (the JavaScript client)

[[distribution-plan]] · before: [[crates-io]] · next: [[pypi]]

## Input

The file `clients/js/conexus.js`, wrapped in a small package folder with its own `package.json`, published on the same tag.

The command that runs is:

```
npm publish --access public
```

## Output

The package `conexus-client` on npmjs.com, so any web or Node project can talk to a local Conexus server.

## What the output looks like

The page at `https://www.npmjs.com/package/conexus-client` shows:

```
conexus-client   0.1.0
HTTP client for the Conexus local server.

Install
  npm i conexus-client

Repository   github.com/terrancemacgregor/ebedded-dictionary
License      MIT
Unpacked     8.2 kB
```

A developer runs:

```
$ npm install conexus-client

added 1 package in 0.6s
```

Then writes:

```js
import { createClient } from "conexus-client";

const conexus = createClient("http://127.0.0.1:8787");
const systems = await conexus.listSystems();
console.log(systems);
```

And sees:

```
[ { id: "3f9c...", name: "acme-terms", type: "terms-list" } ]
```

## Steps to make it happen

1. Make a folder `clients/js/package.json` with the name, the version, `"type": "module"`, and the entry file.
2. Check the name `conexus-client` is free on npmjs.com.
3. Make an npm automation token and put it in GitHub Actions secrets as `NPM_TOKEN`.
4. Add a publish job to the release workflow.

## Watch out for

- The npm version must match the tag. Set it from the tag in the workflow so the two never drift apart.
- The client speaks to the HTTP API. It must move with the API contract version, not with the crate version. Say which API version each release supports.
- npm allows unpublish only within 72 hours. Treat every publish as final.

## Done when

`npm install conexus-client` works in a new empty project and `listSystems()` returns data from a running server.
