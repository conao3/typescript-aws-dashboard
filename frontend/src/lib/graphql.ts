export const graphqlEndpoint =
  import.meta.env.VITE_GRAPHQL_URL || "http://localhost:17231/graphql";

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export class GraphqlRequestError extends Error {
  constructor(readonly kind: "unauthorized" | "graphql" | "unavailable") {
    super(kind);
  }
}

export async function requestGraphql(
  query: string,
  variables: Record<string, unknown>,
  options: { token?: string; signal?: AbortSignal } = {},
): Promise<Record<string, unknown>> {
  const headers = new Headers({ "Content-Type": "application/json" });
  if (options.token) headers.set("Authorization", `Bearer ${options.token}`);
  const response = await fetch(graphqlEndpoint, {
    method: "POST",
    headers,
    body: JSON.stringify({ query, variables }),
    cache: "no-store",
    signal: options.signal,
  });
  if (response.status === 401) throw new GraphqlRequestError("unauthorized");
  if (!response.ok) throw new GraphqlRequestError("unavailable");

  const payload: unknown = await response.json();
  if (
    isRecord(payload) &&
    Array.isArray(payload.errors) &&
    payload.errors.length > 0
  ) {
    const hasCode = (code: string) =>
      (payload.errors as unknown[]).some(
        (error) =>
          isRecord(error) &&
          isRecord(error.extensions) &&
          error.extensions.code === code,
      );
    if (hasCode("UNAUTHENTICATED")) {
      throw new GraphqlRequestError("unauthorized");
    }
    throw new GraphqlRequestError(
      hasCode("INTERNAL_SERVER_ERROR") ? "unavailable" : "graphql",
    );
  }
  if (!isRecord(payload) || !isRecord(payload.data)) {
    throw new GraphqlRequestError("unavailable");
  }
  return payload.data;
}
