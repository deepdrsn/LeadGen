import { Suspense, useCallback, useEffect, useRef, useState } from "react";
import { Navigate, Route, Routes } from "react-router-dom";
import Layout from "./components/Layout";
import WelcomeOverlay from "./components/WelcomeOverlay";
import Spinner from "./components/Spinner";
import { api, auth } from "./api";
import { SessionProvider } from "./session";
import { AskPratikProvider } from "./components/AskPratik";
import { useToast } from "./components/Toast";

import ErrorBoundary from "./components/ErrorBoundary";

import { lazy } from "react";
const Dashboard = lazy(() => import("./pages/Dashboard"));
const Leads = lazy(() => import("./pages/Leads"));
const Applications = lazy(() => import("./pages/Applications"));
const Discover = lazy(() => import("./pages/Discover"));
const Clients = lazy(() => import("./pages/Clients"));
const Contracts = lazy(() => import("./pages/Contracts"));
const Settings = lazy(() => import("./pages/Settings"));
const LinkedinCallback = lazy(() => import("./pages/LinkedinCallback"));
const Login = lazy(() => import("./pages/Login"));

type AuthState = "checking" | "authed" | "guest";

export default function App() {
  const [authState, setAuthState] = useState<AuthState>("checking");
  const [username, setUsername] = useState<string | null>(null);
  const [welcome, setWelcome] = useState(false);
  const sawWelcome = useRef(false);
  const { notify } = useToast();

  const finisPreAuth = useCallback((authed: boolean, uname: string | null) => {
    const token = auth.getToken();
    setUsername(uname);
    setAuthState(authed && Boolean(token) ? "authed" : "guest");
  }, []);

  const check = useCallback(() => {
    setAuthState("checking");
    void api
      .authStatus()
      .then((s) => finisPreAuth(s.authenticated, s.username))
      .catch(() => {
        // Backend unreachable: let the app try to render; pages will surface errors.
        finisPreAuth(Boolean(auth.getToken()), null);
      });
  }, [finisPreAuth]);

  useEffect(() => {
    check();
    const onUnauthorized = () => {
      auth.clearToken();
      setAuthState("guest");
      notify("Session expired — please log in again.", "error");
    };
    window.addEventListener("leadgen:unauthorized", onUnauthorized);
    return () =>
      window.removeEventListener("leadgen:unauthorized", onUnauthorized);
  }, [check, notify]);

  const handleAuthed = (uname: string) => {
    setUsername(uname);
    setAuthState("authed");
    // Play the welcome animation once per session
    if (!sawWelcome.current) {
      sawWelcome.current = true;
      setWelcome(true);
    }
  };

  if (authState === "checking") {
    return (
      <div className="grid min-h-screen place-items-center bg-slate-950">
        <Spinner className="h-8 w-8" />
      </div>
    );
  }

  if (authState === "guest") {
    return <Suspense fallback={<div className="grid min-h-screen place-items-center bg-slate-950"><Spinner className="h-8 w-8" /></div>}><Login onSuccess={handleAuthed} /></Suspense>;
  }

  return (
    <SessionProvider username={username ?? "user"}>
      {welcome && (
        <WelcomeOverlay
          username={username ?? "user"}
          onDone={() => setWelcome(false)}
        />
      )}
      <AskPratikProvider>
        <ErrorBoundary>
        <Suspense fallback={<div className="grid min-h-screen place-items-center bg-slate-950"><Spinner className="h-8 w-8" /></div>}>
        <Routes>
          <Route path="/linkedin/callback" element={<LinkedinCallback />} />
          <Route element={<Layout />}>
            <Route path="/" element={<Dashboard />} />
            <Route path="/leads" element={<Leads />} />
            <Route path="/applications" element={<Applications />} />
            <Route path="/discover" element={<Discover />} />
            <Route path="/clients" element={<Clients />} />
            <Route path="/contracts" element={<Contracts />} />
            <Route path="/settings" element={<Settings />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Route>
        </Routes>
        </Suspense>
        </ErrorBoundary>
      </AskPratikProvider>
    </SessionProvider>
  );
}
