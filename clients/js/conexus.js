// HTTP client for the Conexus local server. No auth.
export function createClient(base = "http://127.0.0.1:8787") {
  async function req(method, path, body) {
    const res = await fetch(base + path, {
      method,
      headers: body ? { "content-type": "application/json" } : undefined,
      body: body ? JSON.stringify(body) : undefined,
    });
    if (res.status === 204) return null;
    if (!res.ok) throw new Error(await res.text());
    const type = res.headers.get("content-type") || "";
    if (type.includes("html") || type.includes("turtle")) return await res.text();
    return await res.json();
  }
  return {
    listSystems: () => req("GET", "/v1/knowledge-based-systems"),
    createSystem: (body) => req("POST", "/v1/knowledge-based-systems", body),
    getSystem: (id) => req("GET", `/v1/knowledge-based-systems/${id}`),
    listItems: (id) => req("GET", `/v1/knowledge-based-systems/${id}/items`),
    lookup: (id, word) =>
      req("GET", `/v1/knowledge-based-systems/${id}/items?word=${encodeURIComponent(word)}`),
    createItem: (id, body) =>
      req("POST", `/v1/knowledge-based-systems/${id}/items`, body),
    restore: (objectId, version_number) =>
      req("POST", `/v1/objects/${objectId}/restore`, { version_number }),
    // Concept schemes (type "concept-scheme"), after W3C SKOS.
    setLevels: (id, levels) =>
      req("PUT", `/v1/knowledge-based-systems/${id}/levels`, { levels }),
    listConcepts: (id) => req("GET", `/v1/knowledge-based-systems/${id}/concepts`),
    lookupConcept: (id, label) =>
      req("GET", `/v1/knowledge-based-systems/${id}/concepts?label=${encodeURIComponent(label)}`),
    createConcept: (id, body) =>
      req("POST", `/v1/knowledge-based-systems/${id}/concepts`, body),
    updateConcept: (id, conceptId, body) =>
      req("PATCH", `/v1/knowledge-based-systems/${id}/concepts/${conceptId}`, body),
    tree: (id) => req("GET", `/v1/knowledge-based-systems/${id}/tree`),
    exportTurtle: (id, base) =>
      req(
        "GET",
        `/v1/knowledge-based-systems/${id}/export.ttl` + (base ? `?base=${encodeURIComponent(base)}` : "")
      ),
  };
}
