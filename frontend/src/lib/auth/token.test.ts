import { expect, test } from "vitest";
import { decodeToken, getToken } from "./token";

function token(payload: Record<string, unknown>): string {
  const bytes = new TextEncoder().encode(JSON.stringify(payload));
  const base64url = btoa(String.fromCharCode(...bytes))
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");
  return `header.${base64url}.signature`;
}

const claims = {
  sub: "reader",
  tenant_id: "tenant-a",
  email: "読者🗾@example.test",
  exp: Math.floor(Date.now() / 1000) + 300,
};

test("decodes a base64url UTF-8 session for display", () => {
  expect(decodeToken(token(claims))).toEqual(claims);
});

test("rejects expired, malformed and incomplete sessions", () => {
  expect(decodeToken(token({ ...claims, exp: 0 }))).toBeNull();
  expect(decodeToken(token({ ...claims, exp: "9999999999" }))).toBeNull();
  expect(decodeToken(token({ ...claims, tenant_id: null }))).toBeNull();
  expect(decodeToken("header.%.signature")).toBeNull();
  expect(decodeToken("header..signature")).toBeNull();
});

test("does not require browser storage during server rendering", () => {
  expect(getToken()).toBeNull();
});
