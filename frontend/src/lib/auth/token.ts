const TOKEN_KEY = "auth_token";

export interface TokenPayload {
  sub: string;
  tenant_id: string;
  email: string;
  exp: number;
}

export function saveToken(token: string): void {
  window.localStorage.setItem(TOKEN_KEY, token);
}

export function getToken(): string | null {
  try {
    return typeof window === "undefined"
      ? null
      : window.localStorage.getItem(TOKEN_KEY);
  } catch {
    return null;
  }
}

export function removeToken(): void {
  try {
    if (typeof window !== "undefined")
      window.localStorage.removeItem(TOKEN_KEY);
  } catch {
    // The browser can deny access to persistent storage.
  }
}

export function decodeToken(token: string): TokenPayload | null {
  try {
    const parts = token.split(".");
    if (parts.length !== 3 || parts.some((part) => !part)) return null;
    const base64 = parts[1].replace(/-/g, "+").replace(/_/g, "/");
    const bytes = Uint8Array.from(atob(base64), (char) => char.charCodeAt(0));
    const value: unknown = JSON.parse(new TextDecoder().decode(bytes));
    if (typeof value !== "object" || value === null) return null;
    const payload = value as Partial<TokenPayload>;
    if (
      typeof payload.sub !== "string" ||
      !payload.sub ||
      typeof payload.tenant_id !== "string" ||
      !payload.tenant_id ||
      typeof payload.email !== "string" ||
      !payload.email ||
      typeof payload.exp !== "number" ||
      !Number.isSafeInteger(payload.exp) ||
      Date.now() >= payload.exp * 1000
    ) {
      return null;
    }
    return {
      sub: payload.sub,
      tenant_id: payload.tenant_id,
      email: payload.email,
      exp: payload.exp,
    };
  } catch {
    return null;
  }
}
