import { createContext, useContext, type ReactNode } from "react";

export interface Session {
  username: string;
}

const SessionContext = createContext<Session | null>(null);

export function SessionProvider({ username, children }: Session & { children: ReactNode }) {
  return <SessionContext.Provider value={{ username }}>{children}</SessionContext.Provider>;
}

export function useSession(): Session {
  const ctx = useContext(SessionContext);
  if (!ctx) throw new Error("useSession must be used inside <SessionProvider>");
  return ctx;
}