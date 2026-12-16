import { createContext, useContext, useState, useEffect } from "react";
import {
  decodeToken,
  getToken,
  removeToken,
  saveToken,
  type TokenPayload,
} from "./token";

interface Session {
  token: string;
  user: TokenPayload;
}

interface AuthContextValue {
  isAuthenticated: boolean;
  user: TokenPayload | null;
  token: string | null;
  login: (token: string) => void;
  logout: () => void;
  isLoading: boolean;
}

const AuthContext = createContext<AuthContextValue | null>(null);

export function AuthProvider({ children }: { children: React.ReactNode }) {
  const [session, setSession] = useState<Session | null>(null);
  const [isLoading, setIsLoading] = useState(true);

  useEffect(() => {
    function updateSession() {
      const token = getToken();
      const user = token && decodeToken(token);
      if (token && !user && getToken() === token) removeToken();
      setSession(token && user ? { token, user } : null);
    }
    updateSession();
    setIsLoading(false);
    function onStorage(event: StorageEvent) {
      if (event.key === "auth_token" || event.key === null) updateSession();
    }
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  useEffect(() => {
    if (!session) return;
    let timeout: number;
    function checkExpiry(active: Session) {
      const remaining = active.user.exp * 1000 - Date.now();
      if (remaining <= 0) {
        if (getToken() === active.token) removeToken();
        setSession((current) =>
          current?.token === active.token ? null : current,
        );
        return;
      }
      timeout = window.setTimeout(
        () => checkExpiry(active),
        Math.min(remaining, 2_147_483_647),
      );
    }
    checkExpiry(session);
    return () => window.clearTimeout(timeout);
  }, [session]);

  function login(token: string) {
    const user = decodeToken(token);
    if (!user) throw new Error("Invalid session");
    saveToken(token);
    setSession({ token, user });
  }

  function logout() {
    removeToken();
    setSession(null);
  }

  return (
    <AuthContext.Provider
      value={{
        isAuthenticated: session !== null,
        user: session?.user ?? null,
        token: session?.token ?? null,
        login,
        logout,
        isLoading,
      }}
    >
      {children}
    </AuthContext.Provider>
  );
}

export function useAuth() {
  const context = useContext(AuthContext);
  if (!context) {
    throw new Error("useAuth must be used within AuthProvider");
  }
  return context;
}
