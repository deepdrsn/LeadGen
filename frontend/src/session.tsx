import { createContext, useContext, useMemo, type ReactNode } from "react";

export interface Session {
  username: string;
  role: string;
}

const SessionContext = createContext<Session | null>(null);

export function SessionProvider({ username, role, children }: Session & { children: ReactNode }) {
  const value = useMemo(() => ({ username, role }), [username, role]);
  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>;
}

export function useSession(): Session {
  const ctx = useContext(SessionContext);
  if (!ctx) throw new Error("useSession must be used inside <SessionProvider>");
  return ctx;
}