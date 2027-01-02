import { useCallback, useEffect, useState } from "react";
import { api } from "../../api";
import { useToast } from "../../components/Toast";
import { useSession } from "../../session";
import Modal from "../../components/Modal";

type AdminUser = {
  username: string;
  role: "admin" | "user";
  created_at: string;
};

export default function Admin() {
  const { role, username } = useSession();
  const { notify } = useToast();
  const [users, setUsers] = useState<AdminUser[]>([]);
  const [loading, setLoading] = useState(false);
  const [pendingDelete, setPendingDelete] = useState<AdminUser | null>(null);
  const [savingUsername, setSavingUsername] = useState<string | null>(null);

  const loadUsers = useCallback(async () => {
    setLoading(true);
    try {
      setUsers(await api.listAdminUsers());
    } catch (error) {
      notify(error instanceof Error ? error.message : "Failed to load users", "error");
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    if (role === "admin") void loadUsers();
  }, [loadUsers, role]);

  const changeRole = async (user: AdminUser) => {
    setSavingUsername(user.username);
    try {
      await api.updateAdminRole(user.username, user.role === "admin" ? "user" : "admin");
      notify(`Updated ${user.username}'s role`);
      await loadUsers();
    } catch (error) {
      notify(error instanceof Error ? error.message : "Failed to update role", "error");
    } finally {
      setSavingUsername(null);
    }
  };

  const deleteUser = async () => {
    if (!pendingDelete) return;
    const user = pendingDelete;
    setSavingUsername(user.username);
    try {
      await api.deleteAdminUser(user.username);
      notify(`Deleted ${user.username}`);
      setPendingDelete(null);
      await loadUsers();
    } catch (error) {
      notify(error instanceof Error ? error.message : "Failed to delete user", "error");
    } finally {
      setSavingUsername(null);
    }
  };

  if (role !== "admin") {
    return (
      <section className="card p-6">
        <h1 className="page-title">Administrator access required</h1>
        <p className="page-description">Your account does not have permission to manage users.</p>
      </section>
    );
  }

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">User administration</h1>
          <p className="page-description">Review account roles and remove accounts.</p>
        </div>
        <button className="btn btn-secondary" onClick={() => void loadUsers()} disabled={loading}>
          Refresh
        </button>
      </header>

      <section className="card table-card">
        {loading && users.length === 0 ? (
          <p className="empty">Loading users…</p>
        ) : users.length === 0 ? (
          <p className="empty">No accounts found.</p>
        ) : (
          <div className="table-scroll">
            <table>
              <thead>
                <tr>
                  <th>Username</th>
                  <th>Role</th>
                  <th>Created</th>
                  <th>Actions</th>
                </tr>
              </thead>
              <tbody>
                {users.map((user) => (
                  <tr key={user.username}>
                    <td>{user.username}{user.username === username ? " (you)" : ""}</td>
                    <td><span className="status">{user.role}</span></td>
                    <td>{user.created_at}</td>
                    <td>
                      <div className="flex flex-wrap gap-2">
                        <button
                          className="btn btn-secondary"
                          disabled={savingUsername !== null || user.username === username}
                          onClick={() => void changeRole(user)}
                        >
                          Make {user.role === "admin" ? "user" : "admin"}
                        </button>
                        <button
                          className="btn btn-secondary"
                          disabled={savingUsername !== null || user.username === username}
                          onClick={() => setPendingDelete(user)}
                        >
                          Delete
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      <Modal
        open={pendingDelete !== null}
        title="Delete account"
        onClose={() => setPendingDelete(null)}
        footer={
          <>
            <button className="btn btn-secondary" onClick={() => setPendingDelete(null)}>
              Cancel
            </button>
            <button className="btn btn-primary" onClick={() => void deleteUser()} disabled={savingUsername !== null}>
              Delete account
            </button>
          </>
        }
      >
        <p>
          Remove {pendingDelete?.username}'s account and access? Their personal database files will be
          archived in the local deleted-user-data folder and will not be reused if the username is
          registered again. The archive is retained and is not automatically purged. Deletion waits for
          in-flight work to finish.
        </p>
      </Modal>
    </>
  );
}
