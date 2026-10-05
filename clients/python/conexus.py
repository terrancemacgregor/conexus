"""HTTP client for the Conexus local server. No auth."""

from urllib.parse import quote
from urllib.request import Request, urlopen
import json


class ConexusClient:
    def __init__(self, base="http://127.0.0.1:8787"):
        self.base = base.rstrip("/")

    def _req(self, method, path, body=None):
        data = None if body is None else json.dumps(body).encode()
        headers = {"Content-Type": "application/json"} if body is not None else {}
        req = Request(self.base + path, data=data, headers=headers, method=method)
        with urlopen(req) as res:
            raw = res.read()
            if res.status == 204 or not raw:
                return None
            ctype = res.headers.get("Content-Type", "")
            if "html" in ctype or "turtle" in ctype:
                return raw.decode()
            return json.loads(raw)

    def list_systems(self):
        return self._req("GET", "/v1/knowledge-based-systems")

    def create_system(self, name, type="terms-list"):
        return self._req("POST", "/v1/knowledge-based-systems", {"name": name, "type": type})

    def lookup(self, system_id, word):
        return self._req(
            "GET",
            f"/v1/knowledge-based-systems/{system_id}/items?word={quote(word)}",
        )

    def create_item(self, system_id, word, definition):
        return self._req(
            "POST",
            f"/v1/knowledge-based-systems/{system_id}/items",
            {"word": word, "definition": definition},
        )

    # Concept schemes (type "concept-scheme"), after W3C SKOS.

    def set_levels(self, system_id, levels):
        return self._req(
            "PUT",
            f"/v1/knowledge-based-systems/{system_id}/levels",
            {"levels": levels},
        )

    def create_concept(self, system_id, pref_label, definition="", broader_id=None, alt_labels=None):
        return self._req(
            "POST",
            f"/v1/knowledge-based-systems/{system_id}/concepts",
            {
                "pref_label": pref_label,
                "definition": definition,
                "broader_id": broader_id,
                "alt_labels": alt_labels or [],
            },
        )

    def lookup_concept(self, system_id, label):
        return self._req(
            "GET",
            f"/v1/knowledge-based-systems/{system_id}/concepts?label={quote(label)}",
        )

    def tree(self, system_id):
        return self._req("GET", f"/v1/knowledge-based-systems/{system_id}/tree")

    def export_turtle(self, system_id, base=None):
        query = f"?base={quote(base, safe='')}" if base else ""
        return self._req("GET", f"/v1/knowledge-based-systems/{system_id}/export.ttl{query}")
