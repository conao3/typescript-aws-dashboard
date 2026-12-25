import { afterEach, expect, test, vi } from "vitest";
import { requestGraphql } from "./graphql";

afterEach(() => vi.unstubAllGlobals());

function respond(response: Response) {
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue(response));
  return requestGraphql("{ hello }", {});
}

test.each([
  ["UNAUTHENTICATED", "unauthorized"],
  ["INTERNAL_SERVER_ERROR", "unavailable"],
  ["BAD_USER_INPUT", "graphql"],
])("classifies %s errors as %s", async (code, kind) => {
  await expect(
    respond(
      Response.json({
        data: null,
        errors: [{ message: "failed", extensions: { code } }],
      }),
    ),
  ).rejects.toMatchObject({ kind });
});

test("classifies HTTP failures and returns data", async () => {
  await expect(
    respond(new Response(null, { status: 401 })),
  ).rejects.toMatchObject({ kind: "unauthorized" });
  await expect(
    respond(new Response(null, { status: 503 })),
  ).rejects.toMatchObject({ kind: "unavailable" });
  await expect(
    respond(Response.json({ data: { hello: "hi" } })),
  ).resolves.toEqual({ hello: "hi" });
});
