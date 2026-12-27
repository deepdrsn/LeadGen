import { useState } from "react";
import { api, auth } from "../api";
import Button from "../components/Button";
import { useToast } from "../components/Toast";

type Mode = "login" | "register";

export default function Login({ onSuccess }: { onSuccess?: (username: string, role?: string) => void }) {
  const [mode, setMode] = useState<Mode>("login");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const { notify } = useToast();

  const switchMode = () => {
    setMode(mode === "login" ? "register" : "login");
  };

  const login = async () => {
    try {
      const result = await api.login(username, password);
      if (result.token) {
        auth.setToken(result.token);
        onSuccess?.(result.username, result.role);
        notify(`Logged in as ${result.username}`, "success");
      } else {
        notify("Login failed", "error");
      }
    } catch (e) {
      notify("Cannot reach the backend", "error");
    }
  };

  const register = async () => {
    try {
      const result = await api.register(username, password);
      if (result.token) {
        auth.setToken(result.token);
        onSuccess?.(result.username, result.role);
        notify(`Account created: ${result.username}`, "success");
      } else {
        notify(result.message || "Registration failed", "error");
      }
    } catch (e) {
      notify("Cannot reach the backend", "error");
    }
  };

  return (
    <div className="min-h-screen bg-slate-50 flex items-center justify-center p-4">
      <div className="bg-white rounded-3xl shadow-2xl w-full max-w-md p-8 border border-slate-200">
        <h2 className="text-2xl font-bold text-slate-900 mb-6 text-center">
          {mode === "login" ? "Sign In" : "Create Account"}
        </h2>
        <form
          onSubmit={mode === "login" ? login : register}
          className="grid gap-4"
        >
          <div>
            <label className="block text-sm font-medium text-slate-700 mb-2">Username</label>
            <input
              type="text"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              placeholder="Username"
              required
            />
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-700 mb-2">Password (8+ chars)</label>
            <input
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Password"
              required
            />
          </div>
          {mode === "register" && (
            <div>
              <label className="block text-sm font-medium text-slate-700 mb-2">Confirm Password</label>
              <input
                type="password"
                value={confirm}
                onChange={(e) => setConfirm(e.target.value)}
                placeholder="Confirm Password"
                required
              />
            </div>
          )}
          <Button type="submit" className="w-full">
            {mode === "login" ? "Sign In" : "Create Account"}
          </Button>
        </form>
        <p className="mt-4 text-sm text-slate-500 text-center">
          {mode === "login"
            ? "Don't have an account? "
            : "Already have an account? "}
          <span onClick={switchMode} className="cursor-pointer underline underline-offset-2 text-indigo-600">
            {mode === "login" ? "Create Account" : "Sign In"}
          </span>
        </p>
      </div>
    </div>
  );
}