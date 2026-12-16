import { Link, createFileRoute } from "@tanstack/react-router";
import { Heading } from "react-aria-components";
import { AmiImports } from "../components/AmiImports";
import { AppHeader, Sidebar } from "../components/layout";
import { useAuth } from "../lib/auth";

export const Route = createFileRoute("/")({ component: Dashboard });

function Dashboard() {
  const { token, user, isLoading, logout } = useAuth();
  return (
    <div className="min-h-screen bg-gray-50">
      <AppHeader />
      <div className="flex h-[calc(100vh-4rem)]">
        <Sidebar />
        <main className="min-w-0 flex-1 overflow-auto">
          <div className="mx-auto max-w-7xl px-4 py-8 sm:px-6 lg:px-8">
            <Heading className="text-3xl font-bold text-gray-900">
              Dashboard
            </Heading>
            {isLoading ? (
              <p role="status" className="mt-4">
                Checking your session…
              </p>
            ) : token && user ? (
              <AmiImports
                key={token}
                token={token}
                tenantId={user.tenant_id}
                onSignOut={logout}
              />
            ) : (
              <p className="mt-4">
                <Link to="/login" className="underline">
                  Sign in
                </Link>{" "}
                to view AMI imports.
              </p>
            )}
          </div>
        </main>
      </div>
    </div>
  );
}
