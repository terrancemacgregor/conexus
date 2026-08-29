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
    if (type.includes("html")) return await res.text();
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
  };
}
