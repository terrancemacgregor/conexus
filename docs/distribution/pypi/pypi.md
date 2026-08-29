# Step 4: PyPI (the Python client)

[[distribution-plan]] · before: [[npm]] · next: [[ghcr]]

## Input

The file `clients/python/conexus.py`, wrapped in a small package folder with a `pyproject.toml`, published on the same tag.

The commands that run are:

```
python -m build
python -m twine upload dist/*
```

## Output

The package `conexus-client` on pypi.org, so any Python project can talk to a local Conexus server.

## What the output looks like

The page at `https://pypi.org/project/conexus-client/` shows:

```
conexus-client 0.1.0
HTTP client for the Conexus local server.

pip install conexus-client

Homepage   github.com/terrancemacgregor/ebedded-dictionary
License    MIT
Requires   Python >=3.9
```

A developer runs:

```
$ pip install conexus-client
Successfully installed conexus-client-0.1.0
```

Then writes:

```python
from conexus import ConexusClient

client = ConexusClient("http://127.0.0.1:8787")
print(client.list_systems())
```

And sees:

```
[{'id': '3f9c...', 'name': 'acme-terms', 'type': 'terms-list'}]
```

The upload job prints:

```
Uploading conexus_client-0.1.0-py3-none-any.whl
Uploading conexus_client-0.1.0.tar.gz
View at: https://pypi.org/project/conexus-client/0.1.0/
```

## Steps to make it happen

1. Add `clients/python/pyproject.toml` with the name, the version, and the Python floor.
2. Check the name `conexus-client` is free on pypi.org.
3. Set up PyPI trusted publishing for this repository. That way GitHub Actions uploads with no stored password at all. This is better than a token.
4. Add a publish job to the release workflow.
5. Test the whole thing once against test.pypi.org before the real one.

## Watch out for

- The client uses only the Python standard library. Keep it that way. No dependency means no version conflict for the user.
- A version on PyPI can never be replaced. Publish a new number instead.
- The package name uses a hyphen, `conexus-client`. The import name uses no hyphen, `conexus`. That is normal.

## Done when

`pip install conexus-client` works in a fresh virtual environment and `list_systems()` returns data from a running server.
