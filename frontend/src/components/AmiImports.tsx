import { useEffect, useState, type FormEvent } from "react";
import { GraphqlRequestError } from "../lib/graphql";
import {
  importTaskPageSize,
  listImportTasks,
  type ImportTaskFilters,
  type ImportTaskPage,
} from "../lib/import-tasks";

interface RequestPage {
  filters: ImportTaskFilters;
  offset: number;
}

type Result = { request: RequestPage } & (
  { page: ImportTaskPage; error?: never } | { error: string; page?: never }
);

const initialRequest: RequestPage = {
  filters: { importTaskId: "", status: "" },
  offset: 0,
};

const controlClass =
  "rounded-md border border-gray-300 px-3 py-2 disabled:opacity-50";

export function AmiImports({
  token,
  tenantId,
  onSignOut,
}: {
  token: string;
  tenantId: string;
  onSignOut: () => void;
}) {
  const [request, setRequest] = useState(initialRequest);
  const [result, setResult] = useState<Result>();
  const current = result?.request === request ? result : undefined;

  useEffect(() => {
    const controller = new AbortController();
    listImportTasks(
      token,
      tenantId,
      request.filters,
      request.offset,
      controller.signal,
    ).then(
      (page) => {
        if (!controller.signal.aborted) setResult({ request, page });
      },
      (error: unknown) => {
        if (controller.signal.aborted) return;
        const unauthorized =
          error instanceof GraphqlRequestError && error.kind === "unauthorized";
        setResult({
          request,
          error: unauthorized
            ? "Your session was rejected. Sign out and sign in again."
            : "Unable to load AMI imports. Please try again.",
        });
      },
    );
    return () => controller.abort();
  }, [token, tenantId, request]);

  function applyFilters(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const fields = new FormData(event.currentTarget);
    setRequest({
      offset: 0,
      filters: {
        importTaskId: String(fields.get("importTaskId") ?? ""),
        status: String(fields.get("status") ?? ""),
      },
    });
  }

  const page = current?.page;
  return (
    <section aria-labelledby="ami-imports-heading" className="mt-8 space-y-4">
      <h2 id="ami-imports-heading" className="text-xl font-semibold">
        EC2 AMI imports
      </h2>
      <p className="text-gray-700">
        Review previously synced import tasks. Filters match exact values.
      </p>
      <form
        className="flex flex-wrap items-end gap-3"
        onSubmit={applyFilters}
        onReset={() => setRequest({ ...initialRequest })}
      >
        <label className="flex flex-col gap-1">
          Import task ID
          <input name="importTaskId" maxLength={255} className={controlClass} />
        </label>
        <label className="flex flex-col gap-1">
          Status
          <input name="status" maxLength={255} className={controlClass} />
        </label>
        <button type="submit" className={controlClass}>
          Apply filters
        </button>
        <button type="reset" className={controlClass}>
          Clear filters
        </button>
      </form>
      {!current && <p role="status">Loading AMI imports…</p>}
      {current?.error && (
        <div className="space-y-2">
          <p role="alert">{current.error}</p>
          <button
            type="button"
            className={controlClass}
            onClick={() => setRequest({ ...request })}
          >
            Retry
          </button>{" "}
          <button type="button" className={controlClass} onClick={onSignOut}>
            Sign out
          </button>
        </div>
      )}
      {page && page.tasks.length === 0 && (
        <p role="status">
          {request.offset > 0
            ? "This page is empty. Go back to the previous page."
            : "No AMI imports match the current filters."}
        </p>
      )}
      {page && page.tasks.length > 0 && (
        <div className="overflow-x-auto rounded-lg bg-white">
          <table className="w-full text-left">
            <caption className="sr-only">Stored EC2 AMI import tasks</caption>
            <thead>
              <tr className="border-b border-gray-200">
                {[
                  "Import task ID",
                  "Status",
                  "Progress",
                  "Image ID",
                  "Created (UTC)",
                ].map((label) => (
                  <th key={label} scope="col" className="p-3">
                    {label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {page.tasks.map((task) => (
                <tr key={task.id} className="border-b border-gray-200">
                  <th scope="row" className="p-3 font-medium">
                    {task.importTaskId}
                  </th>
                  <td className="p-3">
                    {task.status || "Unknown"}
                    {task.statusMessage && (
                      <span className="block text-sm text-gray-600">
                        {task.statusMessage}
                      </span>
                    )}
                  </td>
                  <td className="p-3">
                    {task.progress
                      ? /^\d+$/.test(task.progress)
                        ? `${task.progress}%`
                        : task.progress
                      : "—"}
                  </td>
                  <td className="p-3">{task.imageId || "—"}</td>
                  <td className="p-3">{task.createdAt}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <div className="flex items-center gap-3">
        <button
          type="button"
          className={controlClass}
          disabled={request.offset === 0}
          onClick={() =>
            setRequest({
              ...request,
              offset: request.offset - importTaskPageSize,
            })
          }
        >
          Previous
        </button>
        <p role="status">
          {page && page.tasks.length > 0
            ? `Showing ${request.offset + 1}–${request.offset + page.tasks.length}`
            : `Page ${request.offset / importTaskPageSize + 1}`}
        </p>
        <button
          type="button"
          className={controlClass}
          disabled={!page?.hasMore}
          onClick={() =>
            setRequest({
              ...request,
              offset: request.offset + importTaskPageSize,
            })
          }
        >
          Next
        </button>
      </div>
    </section>
  );
}
