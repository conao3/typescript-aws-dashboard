import { GraphqlRequestError, isRecord, requestGraphql } from "./graphql";

export const importTaskPageSize = 25;

export interface ImportTask {
  id: string;
  tenantId: string;
  importTaskId: string;
  status: string;
  statusMessage: string | null;
  imageId: string | null;
  progress: string | null;
  createdAt: string;
}

export interface ImportTaskFilters {
  importTaskId: string;
  status: string;
}

export interface ImportTaskPage {
  tasks: ImportTask[];
  hasMore: boolean;
}

function isImportTask(value: unknown): value is ImportTask {
  return (
    isRecord(value) &&
    typeof value.id === "string" &&
    typeof value.tenantId === "string" &&
    typeof value.importTaskId === "string" &&
    typeof value.status === "string" &&
    typeof value.createdAt === "string" &&
    [value.statusMessage, value.imageId, value.progress].every(
      (field) => field === null || typeof field === "string",
    )
  );
}

export async function listImportTasks(
  token: string,
  tenantId: string,
  filters: ImportTaskFilters,
  offset: number,
  signal: AbortSignal,
): Promise<ImportTaskPage> {
  const data = await requestGraphql(
    `query ImportTasks($filter: Ec2AmiImportTaskFilter!) {
      ec2AmiImportTasks(filter: $filter) {
        id tenantId importTaskId status statusMessage imageId progress createdAt
      }
    }`,
    {
      filter: {
        importTaskId: filters.importTaskId.trim() || undefined,
        status: filters.status.trim() || undefined,
        limit: importTaskPageSize + 1,
        offset,
      },
    },
    { token, signal },
  );

  const rows: unknown = data.ec2AmiImportTasks;
  if (
    !Array.isArray(rows) ||
    rows.length > importTaskPageSize + 1 ||
    !rows.every((row) => isImportTask(row) && row.tenantId === tenantId)
  ) {
    throw new GraphqlRequestError("unavailable");
  }
  return {
    tasks: rows.slice(0, importTaskPageSize),
    hasMore: rows.length > importTaskPageSize,
  };
}
