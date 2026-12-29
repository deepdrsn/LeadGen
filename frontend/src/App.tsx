import { Navigate, Route, Routes, useNavigate, useLocation } from "react-router-dom";
import { useEffect, useState } from "react";
import { api, auth } from "./api";
import Layout from "./components/Layout";
import Dashboard from "./pages/Dashboard";
import Leads from "./pages/Leads";
import Clients from "./pages/Clients";
import Applications from "./pages/Applications";
import Discover from "./pages/Discover";
import Settings from "./pages/Settings";
import Landing from "./pages/Landing";
import LoginPage, { SignupPage } from "./pages/Login";
import LinkedinCallback from "./pages/LinkedinCallback";
import Admin from "./pages/admin/Admin";
import { SessionProvider } from "./session";

export default function App() {
  const navigate = useNavigate();
  const location = useLocation();
  const [username, setUsername] = useState("");
  const [role, setRole] = useState("member");
  const [sessionChecked, setSessionChecked] = useState(false);

  useEffect(() => {
    void api.authStatus().then((s) => {
      if (s.authenticated && s.username) {
        setUsername(s.username);
        setRole(s.role ?? "member");
      }
    }).catch(() => undefined)
      .finally(() => setSessionChecked(true));
  }, []);

  useEffect(() => {
    const onUnauthorized = () => {
      auth.clearToken();
      navigate("/login");
    };
    window.addEventListener("leadgen:unauthorized", onUnauthorized);
    return () =>
      window.removeEventListener("leadgen:unauthorized", onUnauthorized);
  }, [navigate]);

  const token = auth.getToken();
  const isAuthenticated = !!token;

  return (
    <Routes>
      <Route path="/" element={<Landing />} />
      <Route path="/landing" element={<Landing />} />
      <Route path="/login" element={isAuthenticated ? <Navigate to="/app" replace /> : <LoginPage />} />
      <Route path="/signup" element={isAuthenticated ? <Navigate to="/app" replace /> : <SignupPage />} />
      <Route path="/linkedin/callback" element={<LinkedinCallback />} />
      <Route
        path="/app"
        element={
          isAuthenticated && sessionChecked ? (
            <SessionProvider username={username || "Account"} role={role}>
              <Layout />
            </SessionProvider>
          ) : isAuthenticated ? (
            <div className="session-loading">Loading workspace...</div>
          ) : (
            <Navigate to="/login" replace state={{ from: location.pathname }} />
          )
        }
      >
        <Route index element={<Dashboard />} />
        <Route path="discover" element={<Discover />} />
        <Route path="leads" element={<Leads />} />
        <Route path="applications" element={<Applications />} />
        <Route path="follow-ups" element={<Applications />} />
        <Route path="outreach" element={<Applications />} />
        <Route path="clients" element={<Clients />} />
        <Route path="settings" element={<Settings />} />
        <Route path="profile" element={<Settings />} />
        <Route path="admin" element={<Admin />} />
        <Route path="*" element={<Navigate to="/app" replace />} />
      </Route>
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  );
}