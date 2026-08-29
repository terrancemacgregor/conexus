# Idea: publish a terms list to the web

**Status: an idea. Nothing here is built. Do not start it without saying so first.**

Written 2026-08-29.

---

## The idea

Let a person mark a terms list as public. Conexus then copies that list up to an S3
bucket, and anyone with the link can read it. A second site, built later, reads the same
bucket and lets people browse and search every list that has been published.

## Why it is worth doing

Most of it already exists. Conexus already:

- keeps a terms list in SQLite
- serves it as JSON over HTTP
- renders a report for one list and an overview across all of them
- draws the visual editor from the same data

So the new parts are small: a way to say "this one is public", a job that writes the file
to S3, and a public place to read it from.

---

## Careful: "published" already means something else

The lifecycle statuses today are **draft**, **published** and **deprecation**. Those
describe how settled a *word* is. They say nothing about who can see it.

"Public" is a different question, and it is asked about the *whole list*, not about one
word. Two different ideas need two different fields. Do not overload the lifecycle
status.

Suggested shape:

- A new field on the knowledge based system, something like `visibility`, with the values
  `private` and `public`. Default `private`.
- Only words with the lifecycle status **published** get copied up. Draft words are
  work in progress, and deprecated words are on the way out. Neither belongs on a public
  page by default.

That second rule needs a decision. It may be that deprecated words should go up too, with
a marker, because a reader who meets an old word still needs to know what it meant.

---

## The S3 layout

This is the part worth deciding now, because a bucket layout is hard to change once
people have links to it.

A terms list is small. A few hundred words with definitions is tens of kilobytes. So
**one file per list** is the right call. There is no reason to split a list across files,
and one file makes it trivial to fetch, cache and search.

```
s3://<bucket>/
  index.json                       every public list, one line each
  k/<system-id>/latest.json        the current version of one list
  k/<system-id>/v/<n>.json         a frozen copy of version n
```

### What each file is for

**`k/<system-id>/latest.json`** is the address people share. It always holds the newest
public version. Give it a short cache time, about five minutes, so a change reaches
readers quickly.

**`k/<system-id>/v/<n>.json`** never changes once written. That is what makes it useful:
a project can pin itself to version 12 of a dictionary and know the words will not move
under it. That is the whole point of this project. Cache these forever.

**`index.json`** lists every public system: its id, its name, its type, its word count,
and when it last changed. The browsing site reads this one file instead of listing the
bucket. Listing a bucket is slow, needs credentials, and gets worse as the bucket grows.
A single index file does not.

### Rules for the layout

- The bucket itself stays private. A CloudFront distribution in front of it serves the
  files, so there is one stable domain and no public bucket.
- Every file is JSON, served as `application/json`.
- Nothing in the bucket is ever deleted when a list is unpublished. Instead, remove the
  entry from `index.json` and stop updating `latest.json`. Old version files stay, because
  something out there may be pinned to one.
- The file format should be the same shape the API already returns, so one reader works
  against both a local Conexus and the public bucket.

---

## Dynamic or not

Dynamic. Write to S3 whenever a public list changes.

The whole list is one small file, so there is no clever patching to do. Rewrite the file.
Add a short delay, a few seconds, so that editing ten words in a row causes one upload
instead of ten.

Write the version file first, then `latest.json`, then `index.json`. In that order a
reader never sees an index entry pointing at a file that is not there yet.

---

## The browsing site, later

A separate static site that reads `index.json`, lists every public terms list, and lets
people search across all of them. It needs no server: it is HTML, a little JavaScript,
and the same bucket.

Search across every list can start simple, by loading the index and fetching the lists a
person opens. If that gets slow, build a single search file during upload.

---

## What is deliberately not decided

- **Who is allowed to publish.** Conexus has no login today. Publishing to a public URL
  is exactly the kind of action that needs one. This is the real blocker, and it is why
  the idea is parked.
- **Where the AWS credentials come from.** The tool is a single binary people run on
  their own machine.
- **The domain name.**
- **Whether deprecated words go up.**

---

## Related

- [[knowledge-based-systems]] for what a terms list is
- `docs/design/assets/README.md` for the brand files a public site would use
