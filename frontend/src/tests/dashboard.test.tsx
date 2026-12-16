// @vitest-environment jsdom

import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from "@tanstack/react-router";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AuthProvider } from "../lib/auth";
import { Route as DashboardRoute } from "../routes/index";

const storageKey = "auth_token";
const fetchMock = vi.fn<typeof fetch>();

function syntheticToken(tenant_id: string) {
  const payload = btoa(
    JSON.stringify({
      tenant_id,
      sub: "test-user",
      email: "reader@example.test",
      exp: Math.floor(Date.now() / 1000) + 300,
    }),
  );
  return `header.${payload}.signature`;
}

function result(ids: string[], tenantId = "tenant-a") {
  return Response.json({
    data: {
      ec2AmiImportTasks: ids.map((importTaskId) => ({
        id: importTaskId,
        tenantId,
        importTaskId,
        status: "completed",
        statusMessage: "Imported",
        imageId: null,
        progress: "100",
        createdAt: "2026-01-01T00:00:00Z",
      })),
    },
  });
}

async function startDashboard() {
  const root = createRootRoute({
    component: () => (
      <AuthProvider>
        <Outlet />
      </AuthProvider>
    ),
  });
  const route = createRoute({
    getParentRoute: () => root,
    path: "/",
    component: DashboardRoute.options.component,
  });
  const login = createRoute({
    getParentRoute: () => root,
    path: "/login",
    component: () => <p>Login page</p>,
  });
  const router = createRouter({
    routeTree: root.addChildren([route, login]),
    history: createMemoryHistory({ initialEntries: ["/"] }),
  });
  await router.load();
  render(<RouterProvider router={router} />);
}

beforeEach(() => {
  fetchMock.mockReset();
  vi.stubGlobal("fetch", fetchMock);
  vi.spyOn(window, "scrollTo").mockImplementation(() => {});
});

afterEach(() => {
  cleanup();
  window.localStorage.clear();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("clears invalid saved sessions and asks visitors to sign in without requesting task data", async () => {
  window.localStorage.setItem(storageKey, "invalid-session");
  await startDashboard();
  expect(await screen.findByText("to view AMI imports.")).toBeTruthy();
  expect(window.localStorage.getItem(storageKey)).toBeNull();
  expect(fetchMock).not.toHaveBeenCalled();
});

test("filters and pages saved imports through the dashboard route", async () => {
  const token = syntheticToken("tenant-a");
  window.localStorage.setItem(storageKey, token);
  fetchMock
    .mockResolvedValueOnce(
      result(Array.from({ length: 26 }, (_, i) => `import-${i + 1}`)),
    )
    .mockResolvedValueOnce(result(["import-26"]))
    .mockResolvedValueOnce(result([]));
  function filterSent(call: number) {
    return JSON.parse(String(fetchMock.mock.calls[call][1]?.body)).variables
      .filter;
  }

  await startDashboard();
  expect(await screen.findByText("import-25")).toBeTruthy();
  expect(screen.queryByText("import-26")).toBeNull();
  expect(screen.getAllByText("100%")).toHaveLength(25);
  expect(
    new Headers(fetchMock.mock.calls[0][1]?.headers).get("Authorization"),
  ).toBe(`Bearer ${token}`);

  fireEvent.click(screen.getByRole("button", { name: "Next" }));
  expect(await screen.findByText("import-26")).toBeTruthy();
  expect(screen.queryByText("import-25")).toBeNull();
  expect(filterSent(1)).toEqual({ limit: 26, offset: 25 });

  fireEvent.change(screen.getByLabelText("Status"), {
    target: { value: " active " },
  });
  fireEvent.change(screen.getByLabelText("Import task ID"), {
    target: { value: " import-42 " },
  });
  fireEvent.click(screen.getByRole("button", { name: "Apply filters" }));
  expect(
    await screen.findByText("No AMI imports match the current filters."),
  ).toBeTruthy();
  expect(filterSent(2)).toEqual({
    limit: 26,
    offset: 0,
    status: "active",
    importTaskId: "import-42",
  });
});

test("discards late results from a previous session", async () => {
  const first = syntheticToken("tenant-a");
  const second = syntheticToken("tenant-b");
  window.localStorage.setItem(storageKey, first);
  let resolveFirst!: (value: Response) => void;
  fetchMock
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveFirst = resolve;
        }),
    )
    .mockResolvedValueOnce(result(["import-current"], "tenant-b"));

  await startDashboard();
  expect(fetchMock).toHaveBeenCalledTimes(1);
  act(() => {
    window.localStorage.setItem(storageKey, second);
    window.dispatchEvent(
      new StorageEvent("storage", {
        key: storageKey,
        oldValue: first,
        newValue: second,
      }),
    );
  });
  expect(await screen.findByText("import-current")).toBeTruthy();
  expect(fetchMock.mock.calls[0][1]?.signal?.aborted).toBe(true);
  await act(async () => {
    resolveFirst(result(["import-stale"]));
  });
  expect(screen.queryByText("import-stale")).toBeNull();
  expect(screen.getByText("import-current")).toBeTruthy();
});

test("rejects mismatched rows and lets the user retry", async () => {
  window.localStorage.setItem(storageKey, syntheticToken("tenant-a"));
  fetchMock
    .mockResolvedValueOnce(result(["import-mismatched"], "tenant-b"))
    .mockResolvedValueOnce(result(["import-current"]));

  await startDashboard();
  expect(await screen.findByRole("alert")).toHaveProperty(
    "textContent",
    "Unable to load AMI imports. Please try again.",
  );
  expect(screen.queryByText("import-mismatched")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Retry" }));
  expect(await screen.findByText("import-current")).toBeTruthy();
});
