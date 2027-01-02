import { useCallback, useState } from "react";
import { api, auth } from "../api";
import { useToast } from "../components/Toast";
import { Icon } from "../components/Icon";

function AuthShell({ signup: initialSignup = false, onSuccess }: { signup?: boolean; onSuccess?: (username: string) => void }) {
  const [signup, setSignup] = useState(initialSignup);
  const [recoveryMode, setRecoveryMode] = useState(false);
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [recoveryKey, setRecoveryKey] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmNewPassword, setConfirmNewPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [remember, setRemember] = useState(true);
  const [accepted, setAccepted] = useState(false);
  const [loading, setLoading] = useState(false);
  const [recoveryLoading, setRecoveryLoading] = useState(false);
  const [error, setError] = useState("");
  const [submitErrors, setSubmitErrors] = useState<string[]>([]);
  const { notify } = useToast();

  const validateUsername = useCallback(() => {
    if (!username.trim()) {
      setError("Username is required");
    } else if (username.trim().length < 3 || username.trim().length > 64) {
      setError("Username must be 3-64 characters");
    } else if (!/^[A-Za-z0-9_.-]+$/.test(username.trim())) {
      setError("Usernames can only contain letters, digits, _ - .");
    } else {
      setError("");
    }
  }, [username]);

  const submit = useCallback(async (event: React.FormEvent) => {
    event.preventDefault();
    setError("");
    setSubmitErrors([]);
    if (!username.trim() && !password) {
      setSubmitErrors(["Username is required", "Password is required"]);
      return;
    }
    if (!username.trim()) {
      setError("Username is required");
      return;
    }
    if (username.trim().length < 3 || username.trim().length > 64) {
      setError("Username must be 3-64 characters");
      return;
    }
    if (!/^[A-Za-z0-9_.-]+$/.test(username.trim())) {
      setError("Usernames can only contain letters, digits, _ - .");
      return;
    }
    if (!password) {
      setError("Password is required");
      return;
    }
    if (signup && password.length < 8) {
      setError("Password must be at least 8 characters");
      return;
    }
    if (signup && password !== confirm) {
      setError("Passwords do not match");
      return;
    }
    if (signup && !accepted) {
      setError("Please check the box to continue.");
      return;
    }
    if (!remember && !signup) {
      // The backend token remains in the existing session key. Remember-me is a UX preference;
      // no credentials are persisted.
    }
    setLoading(true);
    try {
      const result = signup
        ? await api.register(username.trim(), password)
        : await api.login(username.trim(), password);
      auth.setToken(result.token);
      notify(signup ? "Account created" : `Welcome back, ${result.username}`, "success");
      onSuccess?.(result.username);
      if (!onSuccess) window.location.assign("/app");
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : "Authentication failed";
      setError(message);
      notify(message, "error");
    } finally {
      setLoading(false);
    }
  }, [accepted, confirm, notify, onSuccess, password, remember, signup, username]);

  const recover = async (event: React.FormEvent) => {
    event.preventDefault();
    setError("");
    if (!username.trim()) {
      setError("Username is required");
      return;
    }
    if (!/^[A-Za-z0-9_.-]{3,64}$/.test(username.trim())) {
      setError("Enter a valid username (3-64 letters, digits, dots, dashes, or underscores)");
      return;
    }
    if (!recoveryKey.trim()) {
      setError("Recovery key is required");
      return;
    }
    if (newPassword.length < 8) {
      setError("New password must be at least 8 characters");
      return;
    }
    if (newPassword !== confirmNewPassword) {
      setError("Passwords do not match");
      return;
    }
    setRecoveryLoading(true);
    try {
      const result = await api.recoverPassword(
        username.trim(),
        recoveryKey.trim(),
        newPassword,
      );
      auth.setToken(result.token);
      notify("Password reset successfully", "success");
      onSuccess?.(result.username);
      if (!onSuccess) window.location.assign("/app");
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : "Password recovery failed";
      setError(message);
      notify(message, "error");
    } finally {
      setRecoveryLoading(false);
    }
  };

  return (
    <div className="auth-page">
      <aside className="auth-visual">
        <a className="auth-brand" href="/">
          <span className="brand-mark">L</span>
          <span>Lead<span className="brand-orange">Gen</span></span>
        </a>
        <div className="auth-copy">
          <div className="kicker">{signup ? "GET STARTED" : "A CLEARER WAY FORWARD"}</div>
          <h2>{signup ? "Your next opportunity could start here." : "Good to have you back."}</h2>
          <p>{signup
            ? "Save the searching, follow-ups, and little details for one place. You can get started in a minute."
            : "Your leads and next steps are right where you left them."}</p>
          <div className="auth-points">
            <span>✦ Find opportunities that fit</span>
            <span>✦ Keep your next steps in view</span>
            <span>✦ Make follow-ups easier</span>
          </div>
        </div>
        <small>LEADGEN · FIND. CONNECT. GROW.</small>
      </aside>
      <main className="auth-main">
        <a className="auth-back" href="/">← Back to website</a>
        <div className="auth-card">
          <div className="kicker">{recoveryMode ? "ACCOUNT RECOVERY" : signup ? "A FRESH START" : "YOUR WORKSPACE AWAITS"}</div>
          <h1>{recoveryMode ? "Reset your password." : signup ? "Let’s get you started." : "Welcome back."}</h1>
          <p className="auth-sub">{recoveryMode
            ? "Use the single-use recovery key you saved from Settings."
            : signup
              ? "Create a login and keep your opportunities moving."
              : "Sign in and pick up where you left off."}</p>
          {recoveryMode ? (
            <form className="auth-form" onSubmit={recover}>
              <div className="field">
                <label htmlFor="recovery-username">Username</label>
                <input id="recovery-username" className="input" type="text" autoComplete="username" value={username} onChange={(event) => setUsername(event.target.value)} />
              </div>
              <div className="field">
                <label htmlFor="recovery-key">Single-use recovery key</label>
                <input id="recovery-key" className="input" type="password" autoComplete="off" value={recoveryKey} onChange={(event) => setRecoveryKey(event.target.value)} />
              </div>
              <div className="field">
                <label htmlFor="new-password">New password</label>
                <input id="new-password" className="input" type="password" autoComplete="new-password" value={newPassword} onChange={(event) => setNewPassword(event.target.value)} />
              </div>
              <div className="field">
                <label htmlFor="confirm-new-password">Confirm new password</label>
                <input id="confirm-new-password" className="input" type="password" autoComplete="new-password" value={confirmNewPassword} onChange={(event) => setConfirmNewPassword(event.target.value)} />
              </div>
              {error && <div className="notice error" role="alert">{error}</div>}
              <button className="btn btn-primary auth-submit" type="submit" disabled={recoveryLoading}>
                {recoveryLoading ? "Please wait..." : "Reset password"}
                <Icon name="arrowUp" className="h-4 w-4" />
              </button>
            </form>
          ) : (
          <form className="auth-form" onSubmit={submit}>
            <div className="field">
              <label htmlFor="username">Username</label>
              <input id="username" className="input" type="text" autoComplete="username" value={username} onChange={(e) => { setUsername(e.target.value); if (error) setError(""); }} onBlur={validateUsername} placeholder={signup ? "Pick a username" : "Your username"} aria-describedby={signup ? "username-help" : undefined} />
              {signup && <small className="field-hint" id="username-help">3–64 characters. Letters, numbers, dots, dashes, and underscores.</small>}
            </div>
            <div className="field">
              <label htmlFor="password">Password</label>
              <div className="password-wrap">
                <input id="password" className="input" type={showPassword ? "text" : "password"} autoComplete={signup ? "new-password" : "current-password"} value={password} onChange={(e) => setPassword(e.target.value)} placeholder={signup ? "At least 8 characters" : "Enter your password"} />
                <button type="button" className="password-toggle" aria-label={showPassword ? "Hide password" : "Show password"} onClick={() => setShowPassword((visible) => !visible)}>
                  {showPassword ? "Hide" : "Show"}
                </button>
              </div>
            </div>
            {signup && (
              <>
                <div className="field">
                  <label htmlFor="confirm">Confirm password</label>
                  <input id="confirm" className="input" type={showPassword ? "text" : "password"} autoComplete="new-password" value={confirm} onChange={(e) => setConfirm(e.target.value)} placeholder="Enter password again" />
                </div>
                <label className="auth-check auth-terms"><input type="checkbox" checked={accepted} onChange={(e) => { setAccepted(e.target.checked); if (e.target.checked) setError(""); }} /> I’ll use LeadGen to manage my own opportunities and account information.</label>
              </>
            )}
            {!signup && (
              <div className="auth-options">
                <label className="auth-check"><input type="checkbox" checked={remember} onChange={(e) => setRemember(e.target.checked)} /> Remember me</label>
                <button type="button" className="auth-switch-button" onClick={() => { setRecoveryMode(true); setError(""); setSubmitErrors([]); }}>
                  Forgot your password?
                </button>
              </div>
            )}
            {submitErrors.map((message) => <div className="notice error" role="alert" key={message}>{message}</div>)}
            {error && <div className="notice error" role="alert">{error}</div>}
            <button className="btn btn-primary auth-submit" type="submit" disabled={loading}>
              {loading ? "Please wait..." : signup ? "Create account" : "Log in"}
              <Icon name="arrowUp" className="h-4 w-4" />
            </button>
          </form>
          )}
          <div className="auth-switch">
            {recoveryMode ? (
              <button type="button" className="auth-switch-button" onClick={() => { setRecoveryMode(false); setError(""); }}>
                Return to login
              </button>
            ) : (
              <>
                {signup ? "Already have an account?" : "New to LeadGen?"}
                {" "}
                <button type="button" className="auth-switch-button" onClick={() => { setSignup((current) => !current); setRecoveryMode(false); setError(""); setSubmitErrors([]); }}>
                  {signup ? "Sign in" : "Create an account"}
                </button>
              </>
            )}
          </div>
        </div>
      </main>
    </div>
  );
}

export default function LoginPage({ onSuccess }: { onSuccess?: (username: string) => void } = {}) {
  return <AuthShell onSuccess={onSuccess} />;
}

export function SignupPage() {
  return <AuthShell signup />;
}
