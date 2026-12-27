import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useToast } from "../../components/Toast";
import { useSession } from "../../session";
import Button from "../../components/Button";
import { Icon } from "../../components/Icon";
import Modal from "../../components/Modal";

interface UserRow {
  username: string;
  role: string;
  created_at: string;
}

export default function Admin() {
  const { role } = useSession();
  const navigate = useNavigate();
  const toast = useToast();
  const notify = toast.notify;

  // Check admin-only access
  if (role !== "admin") {
    return (
      <div className="min-h-screen p-8 text-center">
        <h1 className="text-2xl font-bold text-slate-600">Access Denied</h1>
        <p className="mt-4 text-slate-500">Administrator access required.</p>
        <Button size="sm" onClick={() => navigate("/")}>
          Go to Dashboard
        </Button>
      </div>
    );
  }

  const [users, setUsers] = useState<UserRow[]>([]);
  const [showDeleteConfirm, setShowDeleteConfirm] = useState(false);
  const [deletingUser, setDeletingUser] = useState<string | null>(null);
  const [showAddUser, setShowAddUser] = useState(false);
  const [newUsername, setNewUsername] = useState("");
  const [newPassword, setNewPassword] = useState("");

  const loadUsers = async () => {
    try {
      const resp = await fetch("/api/admin/users", {
        headers: {
          Authorization: `Bearer ${sessionStorage.getItem("leadgen_token")}`,
        },
      });
      const data = await resp.json();
      setUsers(data || []);
    } catch (e) {
      notify("Failed to load users", "error");
    }
  };

  useEffect(() => {
    loadUsers();
  }, []);

  const doDeleteUserAccount = async (username: string) => {
    try {
      await fetch(`/api/admin/users/${username}`, {
        method: "DELETE",
        headers: {
          Authorization: `Bearer ${sessionStorage.getItem("leadgen_token")}`,
        },
      });
      notify(`User ${username} deleted`);
      await loadUsers();
      setDeletingUser(null);
      setShowDeleteConfirm(false);
    } catch (e) {
      notify("Failed to delete user", "error");
      setDeletingUser(username);
      setShowDeleteConfirm(false);
    }
  };

  const handleDeleteConfirm = async () => {
    if (!deletingUser) return;
    await doDeleteUserAccount(deletingUser);
    setShowDeleteConfirm(false);
  };

  const doHandleAddUser = async () => {
    if (!newUsername.trim()) return;
    try {
      const existsRes = await fetch("/api/admin/users", {
        headers: {
          Authorization: `Bearer ${sessionStorage.getItem("leadgen_token")}`,
        },
      });
      const exists: any = await existsRes.json();
      if (exists && exists.some((u: any) => u.username === newUsername)) {
        notify("Username already taken", "error");
        setNewUsername("");
        return;
      }
      await fetch("/api/register", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: `Bearer ${sessionStorage.getItem("leadgen_token")}`,
        },
        body: JSON.stringify({
          username: newUsername,
          password: newPassword || "password123",
        }),
      });
      notify(`User ${newUsername} created`);
      await loadUsers();
      setNewUsername("");
      setNewPassword("");
      setShowAddUser(false);
    } catch (e) {
      notify("Failed to create user", "error");
    }
  };

  return (
    <div className="min-h-screen bg-slate-50">
      <div className="max-w-7xl mx-auto py-8">
        {/* Header */}
        <div className="bg-white rounded-2xl shadow-lg border border-slate-200 p-6 mb-8">
          <div className="flex justify-between items-center">
            <h1 className="text-3xl font-extrabold text-slate-900">
              Admin Panel
            </h1>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => navigate("/")}
              className="flex items-center gap-2"
            >
              <Icon name="arrow-left" className="h-4 w-4" /> Back
            </Button>
          </div>
          <p className="mt-1 text-sm text-slate-500">
            Manage users, roles, and system data
          </p>
        </div>

        {/* Users Management Section */}
        <div className="bg-white rounded-2xl shadow-lg border border-slate-200">
          <h2 className="text-2xl font-bold text-slate-900 mb-6">
            User Management
          </h2>

          {/* User List */}
          {users.length === 0 ? (
            <div className="py-12 text-center text-slate-500">
              <Icon name="user-plus" className="h-12 w-12 mx-auto mb-3 opacity-50" />
              <p>No users found.</p>
            </div>
          ) : (
            <div className="overflow-x-auto rounded-xl bg-slate-50 p-4">
              <table className="w-full">
                <thead>
                  <tr className="border-b border-slate-200 text-xs font-medium text-slate-500 uppercase">
                    <th className="px-6 py-3">Username</th>
                    <th className="px-6 py-3">Role</th>
                    <th className="px-6 py-3">Created At</th>
                    <th className="px-6 py-3 text-right">Actions</th>
                  </tr>
                </thead>
                <tbody>
                  {users.map((user) => (
                    <tr
                      key={user.username}
                      className="border-b border-slate-100 even:bg-slate-50 hover:bg-slate-100"
                    >
                      <td className="px-6 py-3 font-medium text-slate-900">
                        {user.username}
                      </td>
                      <td className="px-6 py-3">
                        <span
                          className={
                            "inline-flex items-center px-2 py-1 text-xs rounded " +
                            (user.role === "admin"
                              ? "bg-red-100 text-red-800"
                              : "bg-green-100 text-green-800")
                          }>
                          {user.role}
                        </span>
                      </td>
                      <td className="px-6 py-3 text-sm text-slate-500">
                        {user.created_at}
                      </td>
                      <td className="px-6 py-3 text-right">
                        <div className="flex gap-2">
                          <Button size="sm" onClick={() => setShowDeleteConfirm(true)}>
                            Toggle Role
                          </Button>
                          <Button
                            size="sm"
                            variant="danger"
                            onClick={() => {
                              setDeletingUser(user.username);
                              setShowDeleteConfirm(true);
                            }}
                          >
                            Delete
                          </Button>
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}

          {/* Delete Confirm Modal */}
          {showDeleteConfirm && deletingUser && (
            <Modal
              open={true}
              title={`Delete User: ${deletingUser}`}
              onClose={() => setShowDeleteConfirm(false)}
            >
              <div className="max-w-md px-6 py-6">
                <p className="text-sm text-slate-600 mb-6">
                  Are you sure you want to delete user <strong>{deletingUser}</strong>?
                  This action cannot be undone. This will also delete their
                  per-user database.
                </p>
              </div>
              <footer className="px-6 py-4 border-t border-slate-200">
                <>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => setShowDeleteConfirm(false)}
                  >
                    Cancel
                  </Button>
                  <Button
                    size="sm"
                    variant="danger"
                    onClick={handleDeleteConfirm}
                  >
                    Delete User
                  </Button>
                </>
              </footer>
            </Modal>
          )}

          {/* Add New User Section */}
          {showAddUser && (
            <div className="mt-8 bg-white rounded-2xl shadow-lg border border-slate-200 p-8">
              <h3 className="text-xl font-bold text-slate-900 mb-6">
                Create New User
              </h3>
              <div className="grid gap-6">
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-2">
                    Username
                  </label>
                  <input
                    value={newUsername}
                    onChange={(e) => setNewUsername(e.target.value)}
                    type="text"
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-600 focus:outline-none focus:ring-2 focus:ring-indigo-600/20"
                    placeholder="e.g. john_doe"
                    required
                  />
                </div>
                <div>
                  <label className="block text-sm font-medium text-slate-700 mb-2">
                    Password (8+ chars)
                  </label>
                  <input
                    value={newPassword}
                    onChange={(e) => setNewPassword(e.target.value)}
                    type="password"
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-600 focus:outline-none focus:ring-2 focus:ring-indigo-600/20"
                    placeholder="e.g. SecurePass123"
                    required
                  />
                </div>
              </div>
              <div className="mt-6 flex gap-3">
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => setShowAddUser(false)}
                >
                  Cancel
                </Button>
                <Button size="sm" onClick={doHandleAddUser}>
                  Create User
                </Button>
              </div>
            </div>
          )}

          {/* Add User Button (always visible) */}
          <div className="mt-8">
            <Button
              size="sm"
              onClick={() => setShowAddUser(true)}
            >
              <Icon name="user-plus" className="h-4 w-4 mr-2" /> Add New User
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}