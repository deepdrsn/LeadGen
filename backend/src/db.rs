use crate::models::*;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

#[derive(Clone)]
pub struct Db {
    pub conn: Arc<Mutex<Connection>>,
    auth_rate_limits_initialized: Arc<OnceLock<()>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AdminUpdateOutcome {
    Updated,
    NotFound,
    LastAdmin,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AdminBootstrapOutcome {
    Promoted,
    AlreadyConfigured,
    UserNotFound,
}

/// Directory that holds each user's isolated data database files. Set once at
/// startup via `set_user_data_dir` (derived from the main DATABASE_PATH).
static USER_DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
#[derive(Default)]
struct UserDbCache {
    connections: HashMap<String, Db>,
    retiring: HashSet<String>,
}

/// Cached per-user connections are shared by requests and the discovery worker.
/// A retiring path cannot be reopened until its connection has been released.
static USER_DBS: OnceLock<Mutex<UserDbCache>> = OnceLock::new();
static USER_DBS_CHANGED: OnceLock<Condvar> = OnceLock::new();

fn user_dbs() -> &'static Mutex<UserDbCache> {
    USER_DBS.get_or_init(|| Mutex::new(UserDbCache::default()))
}

fn user_dbs_changed() -> &'static Condvar {
    USER_DBS_CHANGED.get_or_init(Condvar::new)
}

/// Configure the directory where per-user data files are stored.
pub fn set_user_data_dir(dir: &str) {
    let _ = USER_DATA_DIR.set(PathBuf::from(dir));
}

fn legacy_username_for_file(username: &str) -> String {
    username
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn username_file_key(username: &str) -> String {
    ring::digest::digest(&ring::digest::SHA256, username.as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Absolute path of a user's isolated data database file.
pub fn user_db_path(username: &str) -> PathBuf {
    let dir = USER_DATA_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("."));
    dir.join(format!("user_{}.db", username_file_key(username)))
}

fn legacy_user_db_path(dir: &Path, username: &str) -> PathBuf {
    dir.join(format!("user_{}.db", legacy_username_for_file(username)))
}

/// Open (creating if needed) a user's isolated data database. Cached by path so
/// the same underlying connection is reused across requests and by the
/// auto-discovery worker. The full LeadGen schema is created on first use.
pub fn user_db_for(username: &str) -> Db {
    let path = user_db_path(username);
    user_db_for_path(username, &path)
}

fn user_db_for_path(username: &str, path: &Path) -> Db {
    let key = path.to_string_lossy().to_string();
    let mut cache = user_dbs().lock().unwrap_or_else(|p| p.into_inner());
    while cache.retiring.contains(&key) {
        cache = user_dbs_changed()
            .wait(cache)
            .unwrap_or_else(|p| p.into_inner());
    }
    if let Some(db) = cache.connections.get(&key) {
        return db.clone();
    }

    let db = Db::new(&path.to_string_lossy())
        .unwrap_or_else(|e| panic!("failed to open user db for {username}: {e}"));
    cache.connections.insert(key, db.clone());
    db
}

fn retire_user_db(path: &Path) -> Option<Db> {
    let key = path.to_string_lossy().to_string();
    let mut cache = user_dbs().lock().unwrap_or_else(|p| p.into_inner());
    while cache.retiring.contains(&key) {
        cache = user_dbs_changed()
            .wait(cache)
            .unwrap_or_else(|p| p.into_inner());
    }
    cache.retiring.insert(key.clone());
    cache.connections.remove(&key)
}

fn wait_for_user_db_close(db: Option<Db>) -> Result<(), Option<Db>> {
    if let Some(db) = db {
        let started = std::time::Instant::now();
        while Arc::strong_count(&db.conn) > 1 {
            if started.elapsed() > std::time::Duration::from_secs(180) {
                return Err(Some(db));
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    Ok(())
}

fn restore_retired_user_db(path: &Path, db: Option<Db>) {
    let key = path.to_string_lossy().to_string();
    let mut cache = user_dbs().lock().unwrap_or_else(|p| p.into_inner());
    if let Some(db) = db {
        cache.connections.insert(key.clone(), db);
    }
    cache.retiring.remove(&key);
    user_dbs_changed().notify_all();
}

fn release_user_db_retirement(path: &Path) {
    let key = path.to_string_lossy().to_string();
    let mut cache = user_dbs().lock().unwrap_or_else(|p| p.into_inner());
    cache.retiring.remove(&key);
    user_dbs_changed().notify_all();
}

struct ArchivedUserDatabase {
    files: Vec<(PathBuf, PathBuf)>,
}

struct ArchiveFailure {
    error: std::io::Error,
    recovery_failed: bool,
}

impl ArchivedUserDatabase {
    fn restore(self) -> std::io::Result<()> {
        for (original, archived) in self.files.into_iter().rev() {
            std::fs::rename(archived, original)?;
        }
        Ok(())
    }
}

fn archive_user_database(path: &Path) -> Result<Option<ArchivedUserDatabase>, ArchiveFailure> {
    let sources = [
        path.to_path_buf(),
        PathBuf::from(format!("{}-wal", path.to_string_lossy())),
        PathBuf::from(format!("{}-shm", path.to_string_lossy())),
    ];
    let existing: Vec<PathBuf> = sources
        .into_iter()
        .filter(|source| source.exists())
        .collect();
    if existing.is_empty() {
        return Ok(None);
    }

    let archive_root = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .join("deleted-user-data");
    std::fs::create_dir_all(&archive_root).map_err(|error| ArchiveFailure {
        error,
        recovery_failed: false,
    })?;

    let archive_id = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let archive_dir = archive_root.join(&archive_id);
    std::fs::create_dir(&archive_dir).map_err(|error| ArchiveFailure {
        error,
        recovery_failed: false,
    })?;
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for source in existing {
        let filename = source.file_name().unwrap_or_default().to_string_lossy();
        let archived = archive_dir.join(filename.as_ref());
        if let Err(error) = std::fs::rename(&source, &archived) {
            for (original, archived) in moved.iter().rev() {
                if let Err(restore_error) = std::fs::rename(archived, original) {
                    return Err(ArchiveFailure {
                        error: std::io::Error::new(
                            restore_error.kind(),
                            format!(
                                "could not archive user database ({error}); rollback also failed: {restore_error}"
                            ),
                        ),
                        recovery_failed: true,
                    });
                }
            }
            return Err(ArchiveFailure {
                error,
                recovery_failed: false,
            });
        }
        moved.push((source, archived));
    }

    Ok(Some(ArchivedUserDatabase { files: moved }))
}

fn restore_user_database(
    path: &Path,
    archived: Option<ArchivedUserDatabase>,
) -> std::io::Result<()> {
    if let Some(archived) = archived {
        archived.restore()?;
    }
    release_user_db_retirement(path);
    Ok(())
}

fn archive_error(error: std::io::Error) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(error))
}

impl Db {
    /// Create the user's isolated data database (full schema + default
    /// settings). Called at registration; the file is created lazily by
    /// `user_db_for` on first authenticated use otherwise.
    ///
    /// Default keywords are copied from the central database so that new users
    /// start with usable defaults rather than completely empty profiles.
    pub fn create_user_data(&self, username: &str) -> Result<(), Box<dyn std::error::Error>> {
        let path = user_db_path(username);
        self.create_user_data_at(&path)
    }

    fn create_user_data_at(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
        let user_db = Db::new(path.to_str().ok_or("bad user path")?)?;

        if let Some(kw) = self.get_setting("keywords") {
            let kw_value = kw.trim();
            if !kw_value.is_empty() {
                user_db.set_setting("keywords", kw_value)?;
            }
        }

        Ok(())
    }

    pub fn migrate_user_data_files(&self) -> Result<usize, Box<dyn std::error::Error>> {
        let dir = USER_DATA_DIR
            .get()
            .cloned()
            .unwrap_or_else(|| PathBuf::from("."));
        self.migrate_user_data_files_with_dir(&dir)
    }

    fn migrate_user_data_files_with_dir(
        &self,
        dir: &Path,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let current_layout: Option<String> = self
            .conn()
            .query_row(
                "SELECT value FROM settings WHERE key = 'user_db_layout_version'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if current_layout.as_deref() == Some("2") {
            return Ok(0);
        }
        let migrated = self.migrate_user_data_files_in(dir)?;
        self.set_setting("user_db_layout_version", "2")?;
        Ok(migrated)
    }

    fn migrate_user_data_files_in(
        &self,
        user_dir: &Path,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let usernames = self.list_users()?;
        let mut legacy_paths: HashMap<PathBuf, Vec<bool>> = HashMap::new();
        let mut target_paths = HashSet::new();
        for username in &usernames {
            let legacy_path = legacy_user_db_path(user_dir, username);
            let target_path = user_dir.join(format!("user_{}.db", username_file_key(username)));
            legacy_paths
                .entry(legacy_path)
                .or_default()
                .push(target_path.exists());
            if !target_paths.insert(target_path) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "multiple accounts map to one collision-safe user database",
                )
                .into());
            }
        }
        let mut ambiguous_legacy_paths = HashSet::new();
        for (legacy_path, targets_exist) in &legacy_paths {
            if legacy_path.exists()
                && targets_exist.len() > 1
                && targets_exist.iter().any(|exists| !exists)
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "multiple accounts map to one legacy user database; manual review is required",
                )
                .into());
            }
            if targets_exist.len() > 1 {
                ambiguous_legacy_paths.insert(legacy_path.clone());
            }
        }

        let mut migrated = 0;
        for username in usernames {
            let legacy_path = legacy_user_db_path(user_dir, &username);
            let target_path = user_dir.join(format!("user_{}.db", username_file_key(&username)));
            if target_path.exists() {
                if legacy_path.exists() && !ambiguous_legacy_paths.contains(&legacy_path) {
                    let source = Connection::open(&legacy_path)?;
                    let target = Connection::open(&target_path)?;
                    verify_database_copy(&source, &target)?;
                }
                continue;
            }
            if !legacy_path.exists() {
                continue;
            }

            let source = Connection::open(&legacy_path)?;
            let mut target = Connection::open(&target_path)?;
            rusqlite::backup::Backup::new(&source, &mut target)?.run_to_completion(
                128,
                std::time::Duration::from_millis(50),
                None,
            )?;
            verify_database_copy(&source, &target)?;
            migrated += 1;
        }
        Ok(migrated)
    }
}

fn verify_database_copy(
    source: &Connection,
    target: &Connection,
) -> Result<(), Box<dyn std::error::Error>> {
    let source_counts = database_table_row_counts(source)?;
    let target_counts = database_table_row_counts(target)?;
    let target_integrity: String = target.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    if target_integrity != "ok" || source_counts != target_counts {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "migrated user database failed integrity or row-count verification",
        )
        .into());
    }
    Ok(())
}

fn database_table_row_counts(conn: &Connection) -> Result<HashMap<String, i64>, rusqlite::Error> {
    let table_names: Vec<String> = conn
        .prepare(
            "SELECT name FROM sqlite_master
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
             ORDER BY name",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut counts = HashMap::new();
    for name in table_names {
        let quoted_name = name.replace('"', "\"\"");
        let count = conn.query_row(
            &format!("SELECT COUNT(*) FROM \"{quoted_name}\""),
            [],
            |row| row.get(0),
        )?;
        counts.insert(name, count);
    }
    Ok(counts)
}

impl Db {
    pub fn new(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let mut conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA busy_timeout = 5000;
             PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;",
        )?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS leads (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                url TEXT UNIQUE,
                budget TEXT,
                budget_min REAL,
                budget_max REAL,
                currency TEXT,
                location TEXT,
                technologies TEXT,
                client_name TEXT,
                posted_date TEXT,
                status TEXT NOT NULL DEFAULT 'new',
                score INTEGER NOT NULL DEFAULT 0,
                queued INTEGER NOT NULL DEFAULT 0,
                notes TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_leads_status ON leads(status);
            CREATE INDEX IF NOT EXISTS idx_leads_source ON leads(source);
            CREATE INDEX IF NOT EXISTS idx_leads_score ON leads(score);

            CREATE TABLE IF NOT EXISTS clients (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                lead_id INTEGER REFERENCES leads(id),
                name TEXT NOT NULL,
                email TEXT,
                company TEXT,
                country TEXT,
                website TEXT,
                whatsapp TEXT,
                source TEXT,
                linkedin TEXT,
                past_work TEXT,
                preferences TEXT,
                status TEXT NOT NULL DEFAULT 'active',
                notes TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS applications (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                lead_id INTEGER NOT NULL REFERENCES leads(id),
                client_id INTEGER REFERENCES clients(id),
                status TEXT NOT NULL DEFAULT 'saved',
                applied_at TEXT,
                replied_at TEXT,
                interviewed_at TEXT,
                offered_at TEXT,
                hired_at TEXT,
                company TEXT,
                contact TEXT,
                next_scheduled TEXT,
                follow_up_count INTEGER NOT NULL DEFAULT 0,
                last_follow_up TEXT,
                notes TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                interview_date TEXT,
                outcome TEXT,
                resume_id INTEGER REFERENCES resumes(id) ON DELETE SET NULL,
                draft_cover_letter TEXT,
                draft_proposal TEXT
            );

            CREATE TABLE IF NOT EXISTS resumes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                filename TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                size INTEGER NOT NULL,
                content BLOB NOT NULL,
                status TEXT NOT NULL DEFAULT 'processing',
                extracted_text TEXT,
                extracted_json TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS application_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
                event_type TEXT NOT NULL,
                status TEXT NOT NULL,
                occurred_at TEXT NOT NULL,
                note TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_application_events_app_time
                ON application_events(application_id, occurred_at, id);

            CREATE TABLE IF NOT EXISTS opportunity_metadata (
                lead_id INTEGER PRIMARY KEY REFERENCES leads(id) ON DELETE CASCADE,
                employment_type TEXT,
                location_scope TEXT,
                expiry_date TEXT,
                last_checked_at TEXT,
                verification_status TEXT NOT NULL DEFAULT 'unverified',
                original_source_url TEXT,
                duplicate_of INTEGER REFERENCES leads(id) ON DELETE SET NULL,
                review_status TEXT NOT NULL DEFAULT 'active',
                availability_override TEXT
                    CHECK (availability_override IS NULL OR availability_override IN ('active', 'expired', 'needs_review'))
            );

            CREATE TABLE IF NOT EXISTS opportunity_duplicates (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                lead_id INTEGER NOT NULL REFERENCES leads(id) ON DELETE CASCADE,
                duplicate_lead_id INTEGER NOT NULL REFERENCES leads(id) ON DELETE CASCADE,
                similarity REAL NOT NULL,
                review_status TEXT NOT NULL DEFAULT 'needs_review',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(lead_id, duplicate_lead_id)
            );

            CREATE INDEX IF NOT EXISTS idx_app_lead ON applications(lead_id);

            -- Multi-user account registry. Each registered user gets their own
            -- isolated data database file (see user_db_for), so account data is
            -- never shared between users.
            CREATE TABLE IF NOT EXISTS users (
                username TEXT PRIMARY KEY,
                password_hash TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT 'user',
                recovery_key_hash TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS sessions (
                token TEXT PRIMARY KEY,
                username TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY(username) REFERENCES users(username) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_sessions_username ON sessions(username);

            CREATE TABLE IF NOT EXISTS auth_failures (
                scope TEXT NOT NULL CHECK(scope IN ('login', 'recovery', 'register')),
                subject_hash TEXT NOT NULL,
                attempted_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_auth_failures_subject_time
                ON auth_failures(scope, subject_hash, attempted_at);
            CREATE INDEX IF NOT EXISTS idx_auth_failures_time
                ON auth_failures(attempted_at);

            INSERT OR IGNORE INTO settings (key, value)
            VALUES ('keywords', 'web development, react, rust, python'),
                   ('sources', 'indeed,remotive,weworkremotely,remoteok'),
                   ('max_leads_per_run', '100');
            "#,
        )?;
        Self::migrate(&tx)?;
        tx.commit()?;
        Ok(Db {
            conn: Arc::new(Mutex::new(conn)),
            auth_rate_limits_initialized: Arc::new(OnceLock::new()),
        })
    }

    pub fn ensure_auth_rate_limits_schema(&self) -> Result<(), rusqlite::Error> {
        if self.auth_rate_limits_initialized.get().is_some() {
            return Ok(());
        }
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let table_sql: Option<String> = tx
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'auth_failures'",
                [],
                |row| row.get(0),
            )
            .optional()?;

        match table_sql {
            None => tx.execute_batch(
                "CREATE TABLE auth_failures (
                     scope TEXT NOT NULL CHECK(scope IN ('login', 'recovery', 'register')),
                     subject_hash TEXT NOT NULL,
                     attempted_at INTEGER NOT NULL
                 );",
            )?,
            Some(sql) => {
                let normalized_sql: String = sql
                    .chars()
                    .filter(|character| !character.is_whitespace())
                    .flat_map(char::to_lowercase)
                    .collect();
                if !normalized_sql.contains("'register'") {
                    if !normalized_sql.contains("check(scopein('login','recovery'))") {
                        return Err(rusqlite::Error::InvalidQuery);
                    }

                    let columns = {
                        let mut statement = tx.prepare("PRAGMA table_info(auth_failures)")?;
                        let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
                        rows.collect::<Result<Vec<_>, _>>()?
                    };
                    let expected_columns: Vec<String> = ["scope", "subject_hash", "attempted_at"]
                        .iter()
                        .map(|column| (*column).to_owned())
                        .collect();
                    if columns != expected_columns {
                        return Err(rusqlite::Error::InvalidQuery);
                    }

                    // Existing databases keep their original CHECK constraint with
                    // CREATE TABLE IF NOT EXISTS, so rebuild this known legacy schema.
                    tx.execute_batch(
                        "CREATE TABLE auth_failures_migration (
                             scope TEXT NOT NULL CHECK(scope IN ('login', 'recovery', 'register')),
                             subject_hash TEXT NOT NULL,
                             attempted_at INTEGER NOT NULL
                         );
                         INSERT INTO auth_failures_migration (scope, subject_hash, attempted_at)
                         SELECT scope, subject_hash, attempted_at FROM auth_failures;
                         DROP TABLE auth_failures;
                         ALTER TABLE auth_failures_migration RENAME TO auth_failures;",
                    )?;
                }
            }
        }

        tx.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_auth_failures_subject_time
                 ON auth_failures(scope, subject_hash, attempted_at);
             CREATE INDEX IF NOT EXISTS idx_auth_failures_time
                 ON auth_failures(attempted_at);",
        )?;
        tx.commit()?;
        let _ = self.auth_rate_limits_initialized.set(());
        Ok(())
    }

    fn migrate(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
        let has_contracts_table: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'contracts')",
            [],
            |row| row.get(0),
        )?;
        if has_contracts_table {
            let contract_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM contracts", [], |row| row.get(0))?;
            if contract_count > 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    "legacy contracts table contains records; export and review it before upgrading",
                )
                .into());
            }
        }

        let user_cols: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info('users')")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !user_cols.iter().any(|c| c == "role") {
            conn.execute(
                "ALTER TABLE users ADD COLUMN role TEXT NOT NULL DEFAULT 'user'",
                [],
            )?;
        }
        if !user_cols.iter().any(|c| c == "recovery_key_hash") {
            conn.execute("ALTER TABLE users ADD COLUMN recovery_key_hash TEXT", [])?;
        }
        conn.execute(
            "UPDATE settings SET value = 'web development, react, rust, python'
             WHERE key = 'keywords'
               AND value = 'web development, react, rust, python, blockchain, solidity'",
            [],
        )?;
        if has_contracts_table {
            conn.execute("DROP TABLE contracts", [])?;
        }
        let lead_cols: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info('leads')")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !lead_cols.iter().any(|c| c == "queued") {
            conn.execute(
                "ALTER TABLE leads ADD COLUMN queued INTEGER NOT NULL DEFAULT 0",
                [],
            )?;
        }
        let app_cols: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info('applications')")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for (col, ddl) in [
            ("interview_date", "TEXT"),
            ("outcome", "TEXT"),
            (
                "resume_id",
                "INTEGER REFERENCES resumes(id) ON DELETE SET NULL",
            ),
            ("draft_cover_letter", "TEXT"),
            ("draft_proposal", "TEXT"),
        ] {
            if !app_cols.iter().any(|c| c == col) {
                conn.execute(
                    &format!("ALTER TABLE applications ADD COLUMN {col} {ddl}"),
                    [],
                )?;
            }
        }
        let metadata_cols: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info('opportunity_metadata')")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !metadata_cols.iter().any(|c| c == "availability_override") {
            conn.execute(
                "ALTER TABLE opportunity_metadata ADD COLUMN availability_override TEXT
                 CHECK (availability_override IS NULL OR availability_override IN ('active', 'expired', 'needs_review'))",
                [],
            )?;
        }
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS application_events (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
                 event_type TEXT NOT NULL,
                 status TEXT NOT NULL,
                 occurred_at TEXT NOT NULL,
                 note TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_application_events_app_time
                 ON application_events(application_id, occurred_at, id);
             INSERT INTO application_events (application_id, event_type, status, occurred_at, note)
             SELECT a.id, 'created', a.status, COALESCE(a.applied_at, a.created_at, datetime('now')), a.notes
             FROM applications a
             WHERE NOT EXISTS (
                 SELECT 1 FROM application_events e
                 WHERE e.application_id = a.id AND e.event_type = 'created'
             );",
        )?;
        Ok(())
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap()
    }

    // ---------- Users (account registry) ----------

    /// Register a new account. The user's data lives in its own isolated
    /// database file (see `user_db_for`), so accounts never share data.
    #[cfg(test)]
    pub fn register_user(
        &self,
        username: &str,
        password_hash: &str,
    ) -> Result<(), rusqlite::Error> {
        self.register_user_with_role(username, password_hash, "user")
    }

    #[cfg(test)]
    pub fn register_user_with_role(
        &self,
        username: &str,
        password_hash: &str,
        role: &str,
    ) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO users (username, password_hash, role) VALUES (?1, ?2, ?3)",
            params![username, password_hash, role],
        )?;
        Ok(())
    }

    pub fn register_user_with_bootstrap_role(
        &self,
        username: &str,
        password_hash: &str,
    ) -> Result<String, rusqlite::Error> {
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let user_count: i64 = tx.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
        let role = if user_count == 0 { "admin" } else { "user" };
        tx.execute(
            "INSERT INTO users (username, password_hash, role) VALUES (?1, ?2, ?3)",
            params![username, password_hash, role],
        )?;
        tx.commit()?;
        Ok(role.to_string())
    }

    pub fn promote_configured_admin_if_none(
        &self,
        username: &str,
    ) -> Result<AdminBootstrapOutcome, rusqlite::Error> {
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let admin_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM users WHERE role = 'admin'",
            [],
            |row| row.get(0),
        )?;
        let outcome = if admin_count > 0 {
            AdminBootstrapOutcome::AlreadyConfigured
        } else if tx.execute(
            "UPDATE users SET role = 'admin' WHERE username = ?1 COLLATE NOCASE",
            params![username],
        )? > 0
        {
            AdminBootstrapOutcome::Promoted
        } else {
            AdminBootstrapOutcome::UserNotFound
        };
        tx.commit()?;
        Ok(outcome)
    }

    pub fn change_password_and_rotate_sessions(
        &self,
        username: &str,
        expected_password_hash: &str,
        new_password_hash: &str,
        token: &str,
        created_at: i64,
    ) -> Result<bool, rusqlite::Error> {
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "UPDATE users SET password_hash = ?1 WHERE username = ?2 AND password_hash = ?3",
            params![new_password_hash, username, expected_password_hash],
        )?;
        if changed == 0 {
            return Ok(false);
        }
        tx.execute(
            "DELETE FROM sessions WHERE username = ?1",
            params![username],
        )?;
        tx.execute(
            "INSERT INTO sessions (token, username, created_at) VALUES (?1, ?2, ?3)",
            params![token, username, created_at],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn recover_password_and_rotate_sessions(
        &self,
        username: &str,
        expected_recovery_hash: &str,
        new_password_hash: &str,
        token: &str,
        created_at: i64,
        recovery_subject_hash: &str,
    ) -> Result<bool, rusqlite::Error> {
        self.ensure_auth_rate_limits_schema()?;
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "UPDATE users
             SET password_hash = ?1, recovery_key_hash = NULL
             WHERE username = ?2 AND recovery_key_hash = ?3",
            params![new_password_hash, username, expected_recovery_hash],
        )?;
        if changed == 0 {
            return Ok(false);
        }
        tx.execute(
            "DELETE FROM sessions WHERE username = ?1",
            params![username],
        )?;
        tx.execute(
            "DELETE FROM auth_failures WHERE scope = 'recovery' AND subject_hash = ?1",
            params![recovery_subject_hash],
        )?;
        tx.execute(
            "INSERT INTO sessions (token, username, created_at) VALUES (?1, ?2, ?3)",
            params![token, username, created_at],
        )?;
        tx.commit()?;
        Ok(true)
    }

    #[cfg(test)]
    pub fn count_auth_failures(
        &self,
        scope: &str,
        subject_hash: &str,
        cutoff: i64,
    ) -> Result<usize, rusqlite::Error> {
        self.ensure_auth_rate_limits_schema()?;
        let count: i64 = self.conn().query_row(
            "SELECT COUNT(*) FROM auth_failures
             WHERE scope = ?1 AND subject_hash = ?2 AND attempted_at >= ?3",
            params![scope, subject_hash, cutoff],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    pub fn try_begin_auth_attempt(
        &self,
        scope: &str,
        subject_hash: &str,
        attempted_at: i64,
        cutoff: i64,
        max_attempts: usize,
    ) -> Result<bool, rusqlite::Error> {
        self.ensure_auth_rate_limits_schema()?;
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "DELETE FROM auth_failures WHERE attempted_at < ?1",
            params![cutoff],
        )?;
        let count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM auth_failures
             WHERE scope = ?1 AND subject_hash = ?2 AND attempted_at >= ?3",
            params![scope, subject_hash, cutoff],
            |row| row.get(0),
        )?;
        if count as usize >= max_attempts {
            tx.commit()?;
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO auth_failures (scope, subject_hash, attempted_at)
             VALUES (?1, ?2, ?3)",
            params![scope, subject_hash, attempted_at],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn clear_auth_failures(
        &self,
        scope: &str,
        subject_hash: &str,
    ) -> Result<(), rusqlite::Error> {
        self.ensure_auth_rate_limits_schema()?;
        self.conn().execute(
            "DELETE FROM auth_failures WHERE scope = ?1 AND subject_hash = ?2",
            params![scope, subject_hash],
        )?;
        Ok(())
    }

    pub fn set_recovery_key_hash(
        &self,
        username: &str,
        recovery_hash: Option<&str>,
    ) -> Result<bool, rusqlite::Error> {
        let changed = self.conn().execute(
            "UPDATE users SET recovery_key_hash = ?1 WHERE username = ?2",
            params![recovery_hash, username],
        )?;
        Ok(changed > 0)
    }

    pub fn user_recovery_key_hash(&self, username: &str) -> Option<String> {
        self.conn()
            .query_row(
                "SELECT recovery_key_hash FROM users WHERE username = ?1",
                params![username],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn user_role(&self, username: &str) -> Option<String> {
        self.conn()
            .query_row(
                "SELECT role FROM users WHERE username = ?1",
                params![username],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn list_users_with_roles(&self) -> Result<Vec<serde_json::Value>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt =
            conn.prepare("SELECT username, role, created_at FROM users ORDER BY username ASC")?;
        let rows = stmt.query_map([], |r| {
            Ok(serde_json::json!({
                "username": r.get::<_, String>(0)?,
                "role": r.get::<_, String>(1)?,
                "created_at": r.get::<_, String>(2)?,
            }))
        })?;
        rows.collect()
    }

    pub fn set_user_role_preserving_admin(
        &self,
        username: &str,
        role: &str,
    ) -> Result<AdminUpdateOutcome, rusqlite::Error> {
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current_role: Option<String> = tx
            .query_row(
                "SELECT role FROM users WHERE username = ?1",
                params![username],
                |row| row.get(0),
            )
            .optional()?;
        let Some(current_role) = current_role else {
            return Ok(AdminUpdateOutcome::NotFound);
        };
        if current_role == "admin" && role != "admin" {
            let admin_count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM users WHERE role = 'admin'",
                [],
                |row| row.get(0),
            )?;
            if admin_count <= 1 {
                return Ok(AdminUpdateOutcome::LastAdmin);
            }
        }
        tx.execute(
            "UPDATE users SET role = ?1 WHERE username = ?2",
            params![role, username],
        )?;
        tx.commit()?;
        Ok(AdminUpdateOutcome::Updated)
    }

    pub fn delete_user_account_preserving_admin(
        &self,
        username: &str,
    ) -> Result<AdminUpdateOutcome, rusqlite::Error> {
        self.delete_user_account_preserving_admin_at(username, &user_db_path(username))
    }

    fn delete_user_account_preserving_admin_at(
        &self,
        username: &str,
        path: &Path,
    ) -> Result<AdminUpdateOutcome, rusqlite::Error> {
        let current_role: Option<String> = self
            .conn()
            .query_row(
                "SELECT role FROM users WHERE username = ?1",
                params![username],
                |row| row.get(0),
            )
            .optional()?;
        let Some(current_role) = current_role else {
            return Ok(AdminUpdateOutcome::NotFound);
        };
        if current_role == "admin" {
            let admin_count: i64 = self.conn().query_row(
                "SELECT COUNT(*) FROM users WHERE role = 'admin'",
                [],
                |row| row.get(0),
            )?;
            if admin_count <= 1 {
                return Ok(AdminUpdateOutcome::LastAdmin);
            }
        }

        let cached_db = retire_user_db(path);
        if let Err(cached_db) = wait_for_user_db_close(cached_db) {
            restore_retired_user_db(path, cached_db);
            return Err(archive_error(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "per-user database remained active; retry account deletion",
            )));
        }
        let archived = match archive_user_database(path) {
            Ok(archived) => archived,
            Err(failure) => {
                if !failure.recovery_failed {
                    release_user_db_retirement(path);
                }
                return Err(archive_error(failure.error));
            }
        };

        let deletion = (|| {
            let mut conn = self.conn();
            let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let current_role: Option<String> = tx
                .query_row(
                    "SELECT role FROM users WHERE username = ?1",
                    params![username],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(current_role) = current_role else {
                return Ok(AdminUpdateOutcome::NotFound);
            };
            if current_role == "admin" {
                let admin_count: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM users WHERE role = 'admin'",
                    [],
                    |row| row.get(0),
                )?;
                if admin_count <= 1 {
                    return Ok(AdminUpdateOutcome::LastAdmin);
                }
            }
            tx.execute("DELETE FROM users WHERE username = ?1", params![username])?;
            tx.commit()?;
            Ok(AdminUpdateOutcome::Updated)
        })();

        match deletion {
            Ok(AdminUpdateOutcome::Updated) => {
                release_user_db_retirement(path);
                Ok(AdminUpdateOutcome::Updated)
            }
            Ok(outcome) => {
                restore_user_database(path, archived).map_err(archive_error)?;
                Ok(outcome)
            }
            Err(error) => {
                restore_user_database(path, archived).map_err(archive_error)?;
                Err(error)
            }
        }
    }

    pub fn create_session_record(
        &self,
        token: &str,
        username: &str,
        created_at: i64,
    ) -> Result<(), rusqlite::Error> {
        self.conn().execute(
            "INSERT INTO sessions (token, username, created_at) VALUES (?1, ?2, ?3)",
            params![token, username, created_at],
        )?;
        Ok(())
    }

    pub fn session_username(&self, token: &str) -> Option<(String, i64)> {
        self.conn()
            .query_row(
                "SELECT username, created_at FROM sessions WHERE token = ?1",
                params![token],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn revoke_session_record(&self, token: &str) -> Result<(), rusqlite::Error> {
        self.conn()
            .execute("DELETE FROM sessions WHERE token = ?1", params![token])?;
        Ok(())
    }

    pub fn renew_session_record(
        &self,
        token: &str,
        created_at: i64,
    ) -> Result<(), rusqlite::Error> {
        self.conn().execute(
            "UPDATE sessions SET created_at = ?1 WHERE token = ?2",
            params![created_at, token],
        )?;
        Ok(())
    }

    pub fn purge_expired_sessions(&self, cutoff: i64) -> Result<(), rusqlite::Error> {
        self.conn().execute(
            "DELETE FROM sessions WHERE created_at < ?1",
            params![cutoff],
        )?;
        Ok(())
    }

    pub fn user_exists(&self, username: &str) -> bool {
        self.conn()
            .query_row(
                "SELECT 1 FROM users WHERE username = ?1",
                params![username],
                |_| Ok(()),
            )
            .optional()
            .map(|o| o.is_some())
            .unwrap_or(false)
    }

    /// Stored password hash for a username (None if the user does not exist).
    pub fn user_password_hash(&self, username: &str) -> Option<String> {
        self.conn()
            .query_row(
                "SELECT password_hash FROM users WHERE username = ?1",
                params![username],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    /// All registered usernames (used by the per-user auto-discovery worker).
    pub fn list_users(&self) -> Result<Vec<String>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT username FROM users ORDER BY username")?;
        let users = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(users)
    }

    // ---------- Leads ----------

    pub fn insert_lead(&self, l: &NewLead) -> Result<bool, rusqlite::Error> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "INSERT INTO leads (source, title, description, url, budget, budget_min, budget_max, currency, location, technologies, client_name, posted_date, score)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(url) DO NOTHING",
            params![
                l.source,
                l.title,
                l.description,
                l.url,
                l.budget,
                l.budget_min,
                l.budget_max,
                l.currency,
                l.location,
                l.technologies,
                l.client_name,
                l.posted_date,
                0,
            ],
        )?;
        if changed == 0 {
            tx.commit()?;
            return Ok(false);
        }
        if l.url.starts_with("http://") || l.url.starts_with("https://") {
            tx.execute(
                "INSERT INTO opportunity_metadata (lead_id, original_source_url)
                 VALUES (?1, ?2)",
                params![tx.last_insert_rowid(), l.url],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }

    pub fn list_leads(
        &self,
        source: Option<&str>,
        status: Option<&str>,
        query: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Lead>, rusqlite::Error> {
        self.list_leads_filtered(&LeadFilters {
            source,
            status,
            query,
            limit,
            ..Default::default()
        })
    }

    pub fn list_leads_filtered(&self, f: &LeadFilters<'_>) -> Result<Vec<Lead>, rusqlite::Error> {
        let conn = self.conn();
        let mut sql = String::from(
            "SELECT l.id, l.source, l.title, l.description, l.url, l.budget, l.budget_min, l.budget_max,
                    l.currency, l.location, l.technologies, l.client_name, l.posted_date, l.status,
                    l.score, l.notes, l.created_at
             FROM leads l
             LEFT JOIN opportunity_metadata m ON m.lead_id = l.id
             WHERE 1=1",
        );
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(s) = f.source {
            sql.push_str(" AND l.source = ?");
            args.push(Box::new(s.to_string()));
        }
        if let Some(st) = f.status {
            sql.push_str(" AND l.status = ?");
            args.push(Box::new(st.to_string()));
        }
        if let Some(q) = f.query {
            sql.push_str(" AND (l.title LIKE ? OR l.description LIKE ? OR l.technologies LIKE ? OR l.client_name LIKE ? OR l.location LIKE ?)");
            let pat = format!("%{}%", q);
            for _ in 0..5 {
                args.push(Box::new(pat.clone()));
            }
        }
        if let Some(loc) = f.location {
            sql.push_str(" AND LOWER(COALESCE(l.location, '')) LIKE ?");
            args.push(Box::new(format!("%{}%", loc.to_lowercase())));
        }
        if let Some(scope) = f.location_scope {
            match scope.to_lowercase().as_str() {
                "nepal" => {
                    sql.push_str(" AND (LOWER(COALESCE(m.location_scope, '')) = 'nepal' OR LOWER(COALESCE(l.location, '')) LIKE '%nepal%' OR LOWER(COALESCE(l.location, '')) LIKE '%kathmandu%' OR LOWER(COALESCE(l.location, '')) LIKE '%lalitpur%' OR LOWER(COALESCE(l.location, '')) LIKE '%bhaktapur%' OR LOWER(COALESCE(l.location, '')) LIKE '%pokhara%' OR LOWER(COALESCE(l.location, '')) LIKE '%biratnagar%')");
                }
                "remote" => {
                    sql.push_str(" AND (LOWER(COALESCE(m.location_scope, '')) = 'remote' OR LOWER(COALESCE(l.location, '')) LIKE '%remote%' OR LOWER(l.title) LIKE '%remote%')");
                }
                "international" => {
                    sql.push_str(" AND (LOWER(COALESCE(m.location_scope, '')) = 'international' OR (COALESCE(l.location, '') != '' AND LOWER(l.location) NOT LIKE '%nepal%' AND LOWER(l.location) NOT LIKE '%kathmandu%' AND LOWER(l.location) NOT LIKE '%lalitpur%' AND LOWER(l.location) NOT LIKE '%pokhara%' AND LOWER(l.location) NOT LIKE '%remote%'))");
                }
                _ => {}
            }
        }
        if let Some(emp) = f.employment_type {
            let norm = emp.to_lowercase().replace('_', " ");
            let hyphen = emp.to_lowercase().replace('_', "-");
            let under = emp.to_lowercase();
            sql.push_str(" AND (LOWER(COALESCE(m.employment_type, '')) = ? OR LOWER(l.title) LIKE ? OR LOWER(l.description) LIKE ?");
            args.push(Box::new(under.clone()));
            args.push(Box::new(format!("%{}%", norm)));
            args.push(Box::new(format!("%{}%", hyphen)));
            if under == "freelance" {
                sql.push_str(" OR l.source IN ('upwork', 'fiverr', 'freelancer')");
            } else if under == "entry_level" {
                sql.push_str(" OR LOWER(l.title) LIKE '%junior%' OR LOWER(l.title) LIKE '%entry%' OR LOWER(l.title) LIKE '%intern%'");
            }
            sql.push(')');
        }
        if let Some(ver) = f.verification_status {
            sql.push_str(" AND LOWER(COALESCE(m.verification_status, 'unverified')) = ?");
            args.push(Box::new(ver.to_lowercase()));
        }
        if let Some(min_score) = f.min_score {
            sql.push_str(" AND l.score >= ?");
            args.push(Box::new(min_score));
        }
        sql.push_str(" ORDER BY l.score DESC, l.created_at DESC LIMIT ?");
        args.push(Box::new(f.limit));

        let mut stmt = conn.prepare(&sql)?;
        let iter = {
            let params = rusqlite::params_from_iter(args.iter().map(|a| a.as_ref()));
            stmt.query_map(params, lead_from_row)?
        };
        let mut out = Vec::new();
        for row in iter {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn update_lead(&self, id: i64, u: &UpdateLead) -> Result<bool, rusqlite::Error> {
        let conn = self.conn();
        let changed = conn.execute(
            "UPDATE leads
             SET title = ?1, description = ?2, url = ?3, budget = ?4,
                 location = ?5, technologies = ?6, client_name = ?7, posted_date = ?8
             WHERE id = ?9",
            params![
                u.title,
                u.description,
                u.url,
                u.budget,
                u.location,
                u.technologies,
                u.client_name,
                u.posted_date,
                id
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn get_lead(&self, id: i64) -> Result<Option<Lead>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, source, title, description, url, budget, budget_min, budget_max, currency, location, technologies, client_name, posted_date, status, score, notes, created_at FROM leads WHERE id = ?1",
            params![id],
            lead_from_row,
        )
        .optional()
    }

    pub fn update_lead_status(&self, id: i64, status: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE leads SET status = ?1 WHERE id = ?2",
            params![status, id],
        )?;
        Ok(())
    }

    pub fn update_lead_notes(&self, id: i64, notes: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE leads SET notes = ?1 WHERE id = ?2",
            params![notes, id],
        )?;
        Ok(())
    }

    #[cfg(test)]
    pub fn update_lead_score(&self, id: i64, score: i64) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE leads SET score = ?1 WHERE id = ?2",
            params![score, id],
        )?;
        Ok(())
    }

    pub fn update_lead_scores_and_queue(
        &self,
        updates: &[(i64, i64, bool)],
    ) -> Result<usize, rusqlite::Error> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut changed = 0;
        {
            let mut stmt = tx.prepare("UPDATE leads SET score = ?1, queued = ?2 WHERE id = ?3")?;
            for (id, score, queued) in updates {
                changed += stmt.execute(params![score, *queued as i64, id])?;
            }
        }
        tx.commit()?;
        Ok(changed)
    }

    pub fn delete_lead(&self, id: i64) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute("DELETE FROM leads WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Look up a lead id by its unique source URL (used after an insert to
    /// score + queue the fresh lead without changing `insert_lead`'s contract).
    pub fn lead_id_by_url(&self, url: &str) -> Result<Option<i64>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row("SELECT id FROM leads WHERE url = ?1", params![url], |r| {
            r.get(0)
        })
        .optional()
    }

    /// Mark a lead as part of the high-fit auto-queue (0 = off, 1 = queued).
    #[cfg(test)]
    pub fn set_lead_queued(&self, id: i64, queued: bool) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "UPDATE leads SET queued = ?1 WHERE id = ?2",
            params![queued as i64, id],
        )?;
        Ok(())
    }

    /// High-fit auto-queue (leads auto-added from discovery with a strong
    /// profile fit), newest first.
    pub fn list_queued_leads(&self) -> Result<Vec<Lead>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, source, title, description, url, budget, budget_min, budget_max, currency, location, technologies, client_name, posted_date, status, score, notes, created_at
             FROM leads WHERE queued = 1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], lead_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Re-score every lead against the current profile + queue threshold and
    /// sync the `queued` flag. Called after each scrape so the Discover queue
    /// always reflects the latest profile/threshold, even for leads that were
    /// inserted earlier (e.g. when the user lowers the threshold).
    #[cfg(test)]
    pub fn recompute_queued(&self, profile: &crate::hunt::Profile, threshold: i64) {
        let leads: Vec<Lead> = {
            let conn = self.conn();
            let mut stmt = match conn.prepare(
                "SELECT id, source, title, description, url, budget, budget_min, budget_max, currency, location, technologies, client_name, posted_date, status, score, notes, created_at
                 FROM leads",
            ) {
                Ok(s) => s,
                Err(_) => return,
            };
            let rows = stmt.query_map([], lead_from_row);
            rows.map(|r| r.flatten().collect()).unwrap_or_default()
        };
        // Batch updates in a single transaction to avoid N separate lock+write cycles.
        let conn = self.conn();
        let tx = match conn.unchecked_transaction() {
            Ok(tx) => tx,
            Err(_) => return,
        };
        {
            let mut score_stmt = match tx.prepare("UPDATE leads SET score = ?1 WHERE id = ?2") {
                Ok(s) => s,
                Err(_) => return,
            };
            let mut queue_stmt = match tx.prepare("UPDATE leads SET queued = ?1 WHERE id = ?2") {
                Ok(s) => s,
                Err(_) => return,
            };
            for row in &leads {
                let score = crate::hunt::score_lead_against_profile(row, profile);
                let _ = score_stmt.execute(params![score, row.id]);
                let _ = queue_stmt.execute(params![score >= threshold, row.id]);
            }
        }
        let _ = tx.commit();
    }

    // ---------- Auto-discovery settings ----------

    pub fn auto_pull_enabled(&self) -> bool {
        self.get_setting("auto_pull_enabled")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false)
    }

    pub fn auto_pull_interval_mins(&self) -> u64 {
        self.get_setting("auto_pull_interval_mins")
            .and_then(|v| v.parse().ok())
            .unwrap_or(30)
    }

    pub fn auto_queue_threshold(&self) -> i64 {
        self.get_setting("auto_queue_threshold")
            .and_then(|v| v.parse().ok())
            .unwrap_or(75)
    }

    pub fn get_last_auto_pull(&self) -> Option<String> {
        self.get_setting("last_auto_pull")
    }

    pub fn set_last_auto_pull(&self, now_iso: &str) -> Result<(), rusqlite::Error> {
        self.set_setting("last_auto_pull", now_iso)
    }

    // ---------- Clients ----------

    pub fn insert_client(&self, c: &NewClient) -> Result<i64, rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO clients (lead_id, name, email, company, country, website, whatsapp, source, linkedin, past_work, preferences)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                c.lead_id,
                c.name,
                c.email,
                c.company,
                c.country,
                c.website,
                c.whatsapp,
                c.source,
                c.linkedin,
                c.past_work,
                c.preferences
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn client_from_lead(&self, lead_id: i64) -> Result<i64, rusqlite::Error> {
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM clients WHERE lead_id = ?1",
                params![lead_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            tx.execute(
                "UPDATE leads SET status = 'won' WHERE id = ?1",
                params![lead_id],
            )?;
            tx.commit()?;
            return Ok(id);
        }
        let lead = tx
            .query_row(
                "SELECT id, source, title, description, url, budget, budget_min, budget_max,
                        currency, location, technologies, client_name, posted_date, status,
                        score, notes, created_at
                 FROM leads WHERE id = ?1",
                params![lead_id],
                lead_from_row,
            )
            .optional()?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let name = lead
            .client_name
            .clone()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "Client from lead".to_string());
        tx.execute(
            "INSERT INTO clients (lead_id, name, company, source, notes, preferences)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                lead_id,
                name,
                lead.client_name,
                lead.source,
                lead.notes,
                lead.technologies
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "UPDATE leads SET status = 'won' WHERE id = ?1",
            params![lead_id],
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub fn list_clients(&self, status: Option<&str>) -> Result<Vec<Client>, rusqlite::Error> {
        let conn = self.conn();
        let mut sql = String::from("SELECT id, lead_id, name, email, company, country, website, whatsapp, source, linkedin, past_work, preferences, status, notes, created_at, updated_at FROM clients WHERE 1=1");
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(s) = status {
            sql.push_str(" AND status = ?");
            args.push(Box::new(s.to_string()));
        }
        sql.push_str(" ORDER BY updated_at DESC");
        let mut stmt = conn.prepare(&sql)?;
        let iter = {
            let params = rusqlite::params_from_iter(args.iter().map(|a| a.as_ref()));
            stmt.query_map(params, client_from_row)?
        };
        let mut out = Vec::new();
        for row in iter {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_client(&self, id: i64) -> Result<Option<Client>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, lead_id, name, email, company, country, website, whatsapp, source, linkedin, past_work, preferences, status, notes, created_at, updated_at FROM clients WHERE id = ?1",
            params![id],
            client_from_row,
        )
        .optional()
    }

    pub fn update_client(&self, c: &Client) -> Result<bool, rusqlite::Error> {
        let conn = self.conn();
        let changed = conn.execute(
            "UPDATE clients SET name=?1, email=?2, company=?3, country=?4, website=?5, whatsapp=?6, source=?7, linkedin=?8, past_work=?9, preferences=?10, status=?11, notes=?12, updated_at=datetime('now') WHERE id=?13",
            params![
                c.name,
                c.email,
                c.company,
                c.country,
                c.website,
                c.whatsapp,
                c.source,
                c.linkedin,
                c.past_work,
                c.preferences,
                c.status,
                c.notes,
                c.id
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn delete_client(&self, id: i64) -> Result<bool, rusqlite::Error> {
        let conn = self.conn();
        let changed = conn.execute("DELETE FROM clients WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }

    // ---------- Applications ----------

    pub fn add_application(&self, a: &NewApplication) -> Result<i64, rusqlite::Error> {
        let status = a.status.as_deref().unwrap_or("saved");
        if !valid_application_status(status) {
            return Err(rusqlite::Error::InvalidParameterName(
                "invalid application status".into(),
            ));
        }
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM applications WHERE lead_id = ?1",
                params![a.lead_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            tx.commit()?;
            return Ok(id);
        }
        tx.execute(
            "INSERT INTO applications (lead_id, client_id, status, company, contact, notes, resume_id, draft_cover_letter, draft_proposal)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                a.lead_id,
                a.client_id,
                status,
                a.company,
                a.contact,
                a.notes,
                a.resume_id,
                a.draft_cover_letter,
                a.draft_proposal
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "UPDATE leads SET status = ?1 WHERE id = ?2",
            params![lead_status_for_application(status), a.lead_id],
        )?;
        tx.execute(
            "INSERT INTO application_events (application_id, event_type, status, occurred_at, note)
             VALUES (?1, 'created', ?2, ?3, ?4)",
            params![
                id,
                status,
                chrono::Utc::now().naive_utc().to_string(),
                a.notes.as_deref()
            ],
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub fn list_applications(&self) -> Result<Vec<Application>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT a.id, a.lead_id, a.client_id, a.status, a.applied_at, a.replied_at,
                    a.interviewed_at, a.offered_at, a.hired_at, a.company, a.contact,
                    a.next_scheduled, a.follow_up_count, a.last_follow_up, a.notes, a.created_at,
                    l.title, l.url, l.source,
                    a.interview_date, a.outcome, a.resume_id, a.draft_cover_letter, a.draft_proposal
             FROM applications a LEFT JOIN leads l ON l.id = a.lead_id
             ORDER BY COALESCE(a.applied_at, a.created_at) DESC",
        )?;
        let rows = stmt.query_map([], app_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_application(&self, id: i64) -> Result<Option<Application>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT a.id, a.lead_id, a.client_id, a.status, a.applied_at, a.replied_at,
                    a.interviewed_at, a.offered_at, a.hired_at, a.company, a.contact,
                    a.next_scheduled, a.follow_up_count, a.last_follow_up, a.notes, a.created_at,
                    l.title, l.url, l.source,
                    a.interview_date, a.outcome, a.resume_id, a.draft_cover_letter, a.draft_proposal
             FROM applications a LEFT JOIN leads l ON l.id = a.lead_id WHERE a.id = ?1",
            params![id],
            app_from_row,
        )
        .optional()
    }

    pub fn list_application_history(
        &self,
        application_id: i64,
    ) -> Result<Vec<ApplicationHistoryEvent>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, application_id, event_type, status, occurred_at, note
             FROM application_events
             WHERE application_id = ?1
             ORDER BY occurred_at, id",
        )?;
        let rows = stmt.query_map(params![application_id], |row| {
            Ok(ApplicationHistoryEvent {
                id: row.get(0)?,
                application_id: row.get(1)?,
                event_type: row.get(2)?,
                status: row.get(3)?,
                occurred_at: row.get(4)?,
                note: row.get(5)?,
            })
        })?;
        rows.collect()
    }

    /// Applications in the live pipeline that are due for a follow-up.
    pub fn list_applications_due(&self) -> Result<Vec<Application>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT a.id, a.lead_id, a.client_id, a.status, a.applied_at, a.replied_at,
                    a.interviewed_at, a.offered_at, a.hired_at, a.company, a.contact,
                    a.next_scheduled, a.follow_up_count, a.last_follow_up, a.notes, a.created_at,
                    l.title, l.url, l.source,
                    a.interview_date, a.outcome, a.resume_id, a.draft_cover_letter, a.draft_proposal
             FROM applications a LEFT JOIN leads l ON l.id = a.lead_id
             WHERE a.status IN ('applied','shortlisted','replied','interview','interviewed','offer','offered')
               AND a.hired_at IS NULL
               AND (
                    (a.next_scheduled IS NOT NULL AND trim(a.next_scheduled) != ''
                     AND datetime(a.next_scheduled) IS NOT NULL
                     AND datetime(a.next_scheduled) <= datetime('now'))
                 OR ((a.next_scheduled IS NULL OR trim(a.next_scheduled) = '')
                     AND COALESCE(a.last_follow_up, a.applied_at, a.created_at) <= datetime('now','-4 days'))
               )
             ORDER BY COALESCE(a.next_scheduled, a.applied_at, a.created_at) ASC",
        )?;
        let rows = stmt.query_map([], app_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---------- Resume files ----------

    pub fn insert_resume(
        &self,
        filename: &str,
        mime_type: &str,
        content: &[u8],
        extracted_text: &str,
        extracted_json: &serde_json::Value,
    ) -> Result<i64, rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO resumes
                (filename, mime_type, size, content, status, extracted_text, extracted_json)
             VALUES (?1, ?2, ?3, ?4, 'extracted', ?5, ?6)",
            params![
                filename,
                mime_type,
                content.len() as i64,
                content,
                extracted_text,
                extracted_json.to_string(),
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_resumes(&self) -> Result<Vec<Resume>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, filename, mime_type, size, status, extracted_text, extracted_json, created_at
             FROM resumes ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], resume_from_row)?;
        rows.collect()
    }

    pub fn resolve_duplicate(
        &self,
        dup_id: i64,
        review_status: &str,
    ) -> Result<bool, rusqlite::Error> {
        if !matches!(review_status, "confirmed_duplicate" | "dismissed") {
            return Err(rusqlite::Error::InvalidParameterName(
                "invalid duplicate review status".into(),
            ));
        }
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let pair: Option<(i64, i64)> = tx
            .query_row(
                "SELECT lead_id, duplicate_lead_id FROM opportunity_duplicates WHERE id = ?1",
                params![dup_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((lead_id, duplicate_lead_id)) = pair else {
            return Ok(false);
        };
        tx.execute(
            "UPDATE opportunity_duplicates SET review_status = ?1 WHERE id = ?2",
            params![review_status, dup_id],
        )?;
        if review_status == "confirmed_duplicate" {
            tx.execute(
                "INSERT INTO opportunity_metadata (lead_id, duplicate_of, review_status)
                 VALUES (?1, ?2, 'duplicate')
                 ON CONFLICT(lead_id) DO UPDATE SET
                    duplicate_of = excluded.duplicate_of,
                    review_status = 'duplicate'",
                params![duplicate_lead_id, lead_id],
            )?;
        } else if review_status == "dismissed" {
            tx.execute(
                "UPDATE opportunity_metadata SET duplicate_of = NULL, review_status = 'active'
                 WHERE lead_id = ?1 AND duplicate_of = ?2",
                params![duplicate_lead_id, lead_id],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }

    pub fn update_freshness_check(
        &self,
        lead_id: i64,
        availability_status: &str,
    ) -> Result<(), rusqlite::Error> {
        let now = chrono::Utc::now().naive_utc().to_string();
        self.conn().execute(
            "INSERT INTO opportunity_metadata (lead_id, last_checked_at, availability_override)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(lead_id) DO UPDATE SET
                last_checked_at = excluded.last_checked_at,
                availability_override = excluded.availability_override",
            params![lead_id, now, availability_status],
        )?;
        Ok(())
    }

    pub fn list_opportunity_freshness(&self) -> Result<Vec<OpportunityFreshness>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT l.id, l.title, l.source, l.url, m.expiry_date, m.last_checked_at,
                    COALESCE(m.verification_status, 'unverified'),
                   m.availability_override
             FROM leads l
             LEFT JOIN opportunity_metadata m ON m.lead_id = l.id
             ORDER BY l.created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let expiry_date: Option<String> = row.get(4)?;
            let last_checked_at: Option<String> = row.get(5)?;
            let verification_status: String = row.get(6)?;
            let availability_override: Option<String> = row.get(7)?;
            let availability_status = crate::hunt::opportunity_availability_status_with_override(
                expiry_date.as_deref(),
                last_checked_at.as_deref(),
                &verification_status,
                availability_override.as_deref(),
                chrono::Utc::now().naive_utc(),
            );
            Ok(OpportunityFreshness {
                lead_id: row.get(0)?,
                title: row.get(1)?,
                source: row.get(2)?,
                url: row.get(3)?,
                expiry_date,
                last_checked_at,
                verification_status,
                availability_status: availability_status.to_string(),
            })
        })?;
        rows.collect()
    }

    pub fn get_resume(&self, id: i64) -> Result<Option<Resume>, rusqlite::Error> {
        let conn = self.conn();
        conn.query_row(
            "SELECT id, filename, mime_type, size, status, extracted_text, extracted_json, created_at
             FROM resumes WHERE id = ?1",
            params![id],
            resume_from_row,
        )
        .optional()
    }

    pub fn update_resume_review(
        &self,
        id: i64,
        status: &str,
        extracted_json: &serde_json::Value,
    ) -> Result<bool, rusqlite::Error> {
        let conn = self.conn();
        let changed = conn.execute(
            "UPDATE resumes SET status = ?1, extracted_json = ?2 WHERE id = ?3",
            params![status, extracted_json.to_string(), id],
        )?;
        Ok(changed > 0)
    }

    pub fn delete_resume(&self, id: i64) -> Result<bool, rusqlite::Error> {
        let conn = self.conn();
        let changed = conn.execute("DELETE FROM resumes WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }

    pub fn get_opportunity_metadata_record(&self, lead_id: i64) -> Option<OpportunityMetadata> {
        let conn = self.conn();
        conn.query_row(
            "SELECT lead_id, employment_type, location_scope, expiry_date, last_checked_at,
                    verification_status, original_source_url, duplicate_of, review_status,
                    availability_override
             FROM opportunity_metadata WHERE lead_id = ?1",
            params![lead_id],
            |r| {
                Ok(OpportunityMetadata {
                    lead_id: r.get(0)?,
                    employment_type: r.get(1)?,
                    location_scope: r.get(2)?,
                    expiry_date: r.get(3)?,
                    last_checked_at: r.get(4)?,
                    verification_status: r.get(5)?,
                    original_source_url: r.get(6)?,
                    duplicate_of: r.get(7)?,
                    review_status: r.get(8)?,
                    availability_override: r.get(9)?,
                })
            },
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn get_opportunity_metadata(
        &self,
        lead_id: i64,
    ) -> Result<serde_json::Value, rusqlite::Error> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT lead_id, employment_type, location_scope, expiry_date, last_checked_at,
                        verification_status, original_source_url, duplicate_of, review_status,
                        availability_override
                 FROM opportunity_metadata WHERE lead_id = ?1",
                params![lead_id],
                |r| {
                    Ok(serde_json::json!({
                        "lead_id": r.get::<_, i64>(0)?,
                        "employment_type": r.get::<_, Option<String>>(1)?,
                        "location_scope": r.get::<_, Option<String>>(2)?,
                        "expiry_date": r.get::<_, Option<String>>(3)?,
                        "last_checked_at": r.get::<_, Option<String>>(4)?,
                        "verification_status": r.get::<_, String>(5)?,
                        "original_source_url": r.get::<_, Option<String>>(6)?,
                        "duplicate_of": r.get::<_, Option<i64>>(7)?,
                        "review_status": r.get::<_, String>(8)?,
                        "availability_override": r.get::<_, Option<String>>(9)?
                    }))
                },
            )
            .optional()?;
        Ok(row.unwrap_or_else(|| {
            serde_json::json!({
                "lead_id": lead_id,
                "employment_type": null,
                "location_scope": null,
                "expiry_date": null,
                "last_checked_at": null,
                "verification_status": "unverified",
                "original_source_url": null,
                "duplicate_of": null,
                "review_status": "active",
                "availability_override": null
            })
        }))
    }

    pub fn set_opportunity_metadata(
        &self,
        lead_id: i64,
        employment_type: Option<&str>,
        location_scope: Option<&str>,
        expiry_date: Option<&str>,
        verification_status: &str,
        original_source_url: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        self.conn().execute(
            "INSERT INTO opportunity_metadata
                (lead_id, employment_type, location_scope, expiry_date,
                 verification_status, original_source_url)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(lead_id) DO UPDATE SET
                employment_type=excluded.employment_type,
                location_scope=excluded.location_scope,
                expiry_date=excluded.expiry_date,
                verification_status=excluded.verification_status,
                original_source_url=excluded.original_source_url",
            params![
                lead_id,
                employment_type,
                location_scope,
                expiry_date,
                verification_status,
                original_source_url,
            ],
        )?;
        Ok(())
    }

    pub fn detect_duplicates(&self) -> Result<usize, rusqlite::Error> {
        let leads = self.list_leads(None, None, None, 1000)?;
        let mut stored = 0usize;
        let conn = self.conn();
        for (index, lead) in leads.iter().enumerate() {
            for other in leads.iter().skip(index + 1) {
                let score = crate::hunt::opportunity_duplicate_score(lead, other);
                if score >= 0.70 {
                    let (low, high) = if lead.id < other.id {
                        (lead.id, other.id)
                    } else {
                        (other.id, lead.id)
                    };
                    let changed = conn.execute(
                        "INSERT INTO opportunity_duplicates
                            (lead_id, duplicate_lead_id, similarity)
                         VALUES (?1, ?2, ?3)
                         ON CONFLICT(lead_id, duplicate_lead_id) DO UPDATE SET
                            similarity=excluded.similarity",
                        params![low, high, score],
                    )?;
                    stored += changed as usize;
                }
            }
        }
        Ok(stored)
    }

    pub fn list_duplicates(&self) -> Result<Vec<serde_json::Value>, rusqlite::Error> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT d.id, d.lead_id, d.duplicate_lead_id, d.similarity, d.review_status,
                    d.created_at, a.title, b.title
             FROM opportunity_duplicates d
             JOIN leads a ON a.id = d.lead_id
             JOIN leads b ON b.id = d.duplicate_lead_id
             ORDER BY d.similarity DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?,
                "lead_id": r.get::<_, i64>(1)?,
                "duplicate_lead_id": r.get::<_, i64>(2)?,
                "similarity": r.get::<_, f64>(3)?,
                "review_status": r.get::<_, String>(4)?,
                "created_at": r.get::<_, String>(5)?,
                "lead_title": r.get::<_, String>(6)?,
                "duplicate_title": r.get::<_, String>(7)?,
            }))
        })?;
        rows.collect()
    }

    pub fn update_application(
        &self,
        id: i64,
        u: &ApplicationUpdate,
    ) -> Result<(), rusqlite::Error> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let cur = tx
            .query_row(
                "SELECT a.id, a.lead_id, a.client_id, a.status, a.applied_at, a.replied_at,
                        a.interviewed_at, a.offered_at, a.hired_at, a.company, a.contact,
                        a.next_scheduled, a.follow_up_count, a.last_follow_up, a.notes, a.created_at,
                        l.title, l.url, l.source,
                        a.interview_date, a.outcome, a.resume_id, a.draft_cover_letter, a.draft_proposal
                 FROM applications a LEFT JOIN leads l ON l.id = a.lead_id WHERE a.id = ?1",
                params![id],
                app_from_row,
            )
            .optional()?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let status = u.status.clone().unwrap_or_else(|| cur.status.clone());
        if !valid_application_status(&status) {
            return Err(rusqlite::Error::InvalidParameterName(
                "invalid application status".into(),
            ));
        }

        let field = |value: &Option<String>, current: Option<String>| match value {
            Some(value) if value.trim().is_empty() => None,
            Some(value) => Some(value.trim().to_string()),
            None => current,
        };
        let applied_at = field(&u.applied_at, cur.applied_at.clone());
        let replied_at = field(&u.replied_at, cur.replied_at.clone());
        let interviewed_at = field(&u.interviewed_at, cur.interviewed_at.clone());
        let offered_at = field(&u.offered_at, cur.offered_at.clone());
        let hired_at = field(&u.hired_at, cur.hired_at.clone());
        let company = field(&u.company, cur.company.clone());
        let contact = field(&u.contact, cur.contact.clone());
        let next_scheduled = field(&u.next_scheduled, cur.next_scheduled.clone());
        let notes = field(&u.notes, cur.notes.clone());

        // When moving to a pipeline stage, stamp the timestamp automatically.
        let now = chrono::Utc::now().naive_utc().to_string();
        let applied_at = if status == "applied" && applied_at.is_none() {
            Some(now.clone())
        } else {
            applied_at
        };
        let replied_at = if status == "replied" && replied_at.is_none() {
            Some(now.clone())
        } else {
            replied_at
        };
        let interviewed_at =
            if matches!(status.as_str(), "interview" | "interviewed") && interviewed_at.is_none() {
                Some(now.clone())
            } else {
                interviewed_at
            };
        let offered_at = if matches!(status.as_str(), "offer" | "offered") && offered_at.is_none() {
            Some(now.clone())
        } else {
            offered_at
        };
        let hired_at = if status == "hired" && hired_at.is_none() {
            Some(now.clone())
        } else {
            hired_at
        };

        let interview_date = field(&u.interview_date, cur.interview_date.clone());
        let outcome = field(&u.outcome, cur.outcome.clone());
        let resume_id = u.resume_id.or(cur.resume_id);
        let draft_cover_letter = field(&u.draft_cover_letter, cur.draft_cover_letter.clone());
        let draft_proposal = field(&u.draft_proposal, cur.draft_proposal.clone());

        let follow_up_count = if u.follow_up {
            cur.follow_up_count + 1
        } else {
            cur.follow_up_count
        };
        let last_follow_up = if u.follow_up {
            Some(now.clone())
        } else {
            cur.last_follow_up.clone()
        };

        tx.execute(
            "UPDATE applications SET status=?1, applied_at=?2, replied_at=?3, interviewed_at=?4,
                    offered_at=?5, hired_at=?6, company=?7, contact=?8, next_scheduled=?9,
                    notes=?10, follow_up_count=?11, last_follow_up=?12,
                    interview_date=?13, outcome=?14, resume_id=?15,
                    draft_cover_letter=?16, draft_proposal=?17
             WHERE id=?18",
            params![
                status,
                applied_at,
                replied_at,
                interviewed_at,
                offered_at,
                hired_at,
                company,
                contact,
                next_scheduled,
                notes,
                follow_up_count,
                last_follow_up,
                interview_date,
                outcome,
                resume_id,
                draft_cover_letter,
                draft_proposal,
                id
            ],
        )?;
        tx.execute(
            "UPDATE leads SET status = ?1 WHERE id = ?2",
            params![lead_status_for_application(&status), cur.lead_id],
        )?;
        if status != cur.status {
            tx.execute(
                "INSERT INTO application_events (application_id, event_type, status, occurred_at, note)
                 VALUES (?1, 'status_changed', ?2, ?3, ?4)",
                params![id, status, now, notes],
            )?;
        }
        if u.follow_up {
            tx.execute(
                "INSERT INTO application_events (application_id, event_type, status, occurred_at, note)
                 VALUES (?1, 'follow_up', ?2, ?3, ?4)",
                params![id, status, now, notes],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_application(&self, id: i64) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute("DELETE FROM applications WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ---------- Settings ----------

    pub fn get_setting(&self, key: &str) -> Option<String> {
        let conn = self.conn();
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .ok()
    }

    pub fn get_keywords(&self) -> Vec<String> {
        self.get_setting("keywords")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Fetch multiple settings keys in a single query. Returns a map of
    /// key → value for every key that exists.
    pub fn get_settings_batch(&self, keys: &[&str]) -> HashMap<String, Option<String>> {
        let conn = self.conn();
        let mut map = HashMap::new();
        for key in keys {
            map.insert(
                key.to_string(),
                conn.query_row(
                    "SELECT value FROM settings WHERE key = ?1",
                    params![key],
                    |r| r.get(0),
                )
                .ok(),
            );
        }
        map
    }

    /// Write multiple settings in a single transaction.
    pub fn set_settings_batch(&self, entries: &[(&str, &str)]) -> Result<(), rusqlite::Error> {
        let conn = self.conn();
        let tx = conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            for (key, value) in entries {
                stmt.execute(params![key, value])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    // ---------- Stats ----------

    pub fn stats(&self) -> Result<Stats, rusqlite::Error> {
        let conn = self.conn();
        let counts = conn.query_row(
            "SELECT
                (SELECT COUNT(*) FROM leads),
                (SELECT COUNT(*) FROM leads WHERE status = 'new'),
                (SELECT COUNT(*) FROM leads WHERE status IN ('applied','shortlisted','responded')),
                (SELECT COUNT(*) FROM leads WHERE status = 'won'),
                (SELECT COUNT(*) FROM clients),
                (SELECT COUNT(*) FROM clients WHERE status != 'archived'),
                (SELECT COUNT(*) FROM applications),
                (SELECT COUNT(*) FROM applications WHERE status IN ('interview','interviewed','offer','offered','hired')),
                (SELECT COUNT(*) FROM applications WHERE status = 'hired')",
            [],
            |r| Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, i64>(8)?,
            )),
        ).unwrap_or((0,0,0,0,0,0,0,0,0));
        let by_source: Vec<SourceCount> = {
            let mut stmt = conn.prepare(
                "SELECT source, COUNT(*) as c FROM leads GROUP BY source ORDER BY c DESC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(SourceCount {
                    source: r.get(0)?,
                    count: r.get(1)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let top_technologies: Vec<TechCount> = {
            // flatten comma-separated technologies column
            let mut stmt =
                conn.prepare("SELECT technologies FROM leads WHERE technologies IS NOT NULL")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            let mut map: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
            for tech in rows.flatten() {
                for t in tech.split(',').map(|s| s.trim()) {
                    if !t.is_empty() {
                        *map.entry(t.to_lowercase()).or_insert(0) += 1;
                    }
                }
            }
            let mut v: Vec<TechCount> = map
                .into_iter()
                .map(|(tech, count)| TechCount { tech, count })
                .collect();
            v.sort_by_key(|b| std::cmp::Reverse(b.count));
            v.truncate(10);
            v
        };
        let status_distribution: Vec<ApplicationStatusCount> = {
            let mut stmt = conn.prepare(
                "SELECT status, COUNT(*) FROM applications GROUP BY status ORDER BY COUNT(*) DESC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(ApplicationStatusCount {
                    status: r.get(0)?,
                    count: r.get(1)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let application_trend: Vec<ApplicationTrend> = {
            let mut stmt = conn.prepare(
                "SELECT substr(created_at, 1, 10) AS date, COUNT(*) AS count
                 FROM applications
                 WHERE created_at >= datetime('now', '-30 days')
                 GROUP BY substr(created_at, 1, 10)
                 ORDER BY date ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(ApplicationTrend {
                    date: r.get(0)?,
                    count: r.get(1)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        drop(conn);
        let due_applications = self.list_applications_due()?.len() as i64;
        Ok(Stats {
            total_leads: counts.0,
            new_leads: counts.1,
            applied_leads: counts.2,
            won_leads: counts.3,
            total_clients: counts.4,
            active_clients: counts.5,
            total_applications: counts.6,
            interviewed: counts.7,
            hired: counts.8,
            by_source,
            top_technologies,
            due_applications,
            status_distribution,
            application_trend,
        })
    }
}

fn lead_from_row(row: &rusqlite::Row) -> rusqlite::Result<Lead> {
    Ok(Lead {
        id: row.get(0)?,
        source: row.get(1)?,
        title: row.get(2)?,
        description: row.get(3)?,
        url: row.get(4)?,
        budget: row.get(5)?,
        budget_min: row.get(6)?,
        budget_max: row.get(7)?,
        currency: row.get(8)?,
        location: row.get(9)?,
        technologies: row.get(10)?,
        client_name: row.get(11)?,
        posted_date: row.get(12)?,
        status: row.get(13)?,
        score: row.get(14)?,
        notes: row.get(15)?,
        created_at: row.get(16)?,
    })
}

fn client_from_row(row: &rusqlite::Row) -> rusqlite::Result<Client> {
    Ok(Client {
        id: row.get(0)?,
        lead_id: row.get(1)?,
        name: row.get(2)?,
        email: row.get(3)?,
        company: row.get(4)?,
        country: row.get(5)?,
        website: row.get(6)?,
        whatsapp: row.get(7)?,
        source: row.get(8)?,
        linkedin: row.get(9)?,
        past_work: row.get(10)?,
        preferences: row.get(11)?,
        status: row.get(12)?,
        notes: row.get(13)?,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

fn valid_application_status(status: &str) -> bool {
    matches!(
        status,
        "saved"
            | "applied"
            | "replied"
            | "interviewed"
            | "offered"
            | "hired"
            | "rejected"
            | "closed"
    )
}

fn lead_status_for_application(status: &str) -> &'static str {
    match status {
        "saved" => "shortlisted",
        "applied" => "applied",
        "replied" | "interviewed" => "responded",
        "offered" | "hired" => "won",
        "rejected" | "closed" => "lost",
        _ => "new",
    }
}

fn app_from_row(row: &rusqlite::Row) -> rusqlite::Result<Application> {
    Ok(Application {
        id: row.get(0)?,
        lead_id: row.get(1)?,
        client_id: row.get(2)?,
        status: row.get(3)?,
        applied_at: row.get(4)?,
        replied_at: row.get(5)?,
        interviewed_at: row.get(6)?,
        offered_at: row.get(7)?,
        hired_at: row.get(8)?,
        company: row.get(9)?,
        contact: row.get(10)?,
        next_scheduled: row.get(11)?,
        follow_up_count: row.get(12)?,
        last_follow_up: row.get(13)?,
        notes: row.get(14)?,
        created_at: row.get(15)?,
        lead_title: row.get(16)?,
        lead_url: row.get(17)?,
        lead_source: row.get(18)?,
        interview_date: row.get(19)?,
        outcome: row.get(20)?,
        resume_id: row.get(21)?,
        draft_cover_letter: row.get(22)?,
        draft_proposal: row.get(23)?,
    })
}

fn resume_from_row(row: &rusqlite::Row) -> rusqlite::Result<Resume> {
    let extracted_json: Option<String> = row.get(6)?;
    Ok(Resume {
        id: row.get(0)?,
        filename: row.get(1)?,
        mime_type: row.get(2)?,
        size: row.get(3)?,
        status: row.get(4)?,
        extracted_text: row.get(5)?,
        extracted_json: extracted_json
            .as_deref()
            .and_then(|value| serde_json::from_str(value).ok()),
        created_at: row.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Db {
        Db::new(":memory:").expect("in-memory db")
    }

    fn temp_db_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "leadgen-{label}-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn schema_object_names(conn: &Connection, kind: &str) -> HashSet<String> {
        let mut stmt = conn
            .prepare(
                "SELECT name FROM sqlite_master
                 WHERE type = ?1 AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap();
        stmt.query_map(params![kind], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn foreign_key_targets(
        conn: &Connection,
        table: &str,
    ) -> HashSet<(String, String, String, String)> {
        let mut stmt = conn
            .prepare(&format!("PRAGMA foreign_key_list({table})"))
            .unwrap();
        stmt.query_map([], |row| {
            Ok((row.get(2)?, row.get(3)?, row.get(4)?, row.get(6)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    }

    fn sample_lead() -> NewLead {
        NewLead {
            source: "upwork".into(),
            title: "Build a react dashboard".into(),
            description: "Need a responsive dashboard".into(),
            url: "https://upwork.com/jobs/~test".into(),
            budget: Some("$500 - $1500".into()),
            budget_min: Some(500.0),
            budget_max: Some(1500.0),
            currency: Some("USD".into()),
            location: Some("USA".into()),
            technologies: Some("React".into()),
            client_name: Some("Acme".into()),
            posted_date: None,
        }
    }

    #[test]
    fn fresh_database_has_complete_repeatable_schema_and_relationships() {
        let dir = temp_db_dir("schema");
        let path = dir.join("fresh.db");
        let db = Db::new(path.to_str().unwrap()).unwrap();
        db.ensure_auth_rate_limits_schema().unwrap();
        db.ensure_auth_rate_limits_schema().unwrap();

        let (tables, indexes) = {
            let conn = db.conn();
            let foreign_keys_enabled: i64 = conn
                .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
                .unwrap();
            assert_eq!(foreign_keys_enabled, 1);
            assert_eq!(
                conn.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                    .unwrap(),
                "ok"
            );
            let violations = conn
                .prepare("PRAGMA foreign_key_check")
                .unwrap()
                .query_map([], |_| Ok(()))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            assert!(violations.is_empty());

            (
                schema_object_names(&conn, "table"),
                schema_object_names(&conn, "index"),
            )
        };
        let expected_tables: HashSet<String> = [
            "application_events",
            "applications",
            "auth_failures",
            "clients",
            "leads",
            "opportunity_duplicates",
            "opportunity_metadata",
            "resumes",
            "sessions",
            "settings",
            "users",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let expected_indexes: HashSet<String> = [
            "idx_application_events_app_time",
            "idx_app_lead",
            "idx_auth_failures_subject_time",
            "idx_auth_failures_time",
            "idx_leads_score",
            "idx_leads_source",
            "idx_leads_status",
            "idx_sessions_username",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        assert_eq!(tables, expected_tables);
        assert_eq!(indexes, expected_indexes);

        {
            let conn = db.conn();
            assert_eq!(
                foreign_key_targets(&conn, "sessions"),
                [(
                    "users".into(),
                    "username".into(),
                    "username".into(),
                    "CASCADE".into()
                )]
                .into_iter()
                .collect()
            );
            assert_eq!(
                foreign_key_targets(&conn, "clients"),
                [(
                    "leads".into(),
                    "lead_id".into(),
                    "id".into(),
                    "NO ACTION".into()
                )]
                .into_iter()
                .collect()
            );
            assert_eq!(
                foreign_key_targets(&conn, "applications"),
                [
                    (
                        "leads".into(),
                        "lead_id".into(),
                        "id".into(),
                        "NO ACTION".into()
                    ),
                    (
                        "clients".into(),
                        "client_id".into(),
                        "id".into(),
                        "NO ACTION".into()
                    ),
                    (
                        "resumes".into(),
                        "resume_id".into(),
                        "id".into(),
                        "SET NULL".into()
                    ),
                ]
                .into_iter()
                .collect()
            );
            assert_eq!(
                foreign_key_targets(&conn, "application_events"),
                [(
                    "applications".into(),
                    "application_id".into(),
                    "id".into(),
                    "CASCADE".into()
                )]
                .into_iter()
                .collect()
            );
            assert_eq!(
                foreign_key_targets(&conn, "opportunity_metadata"),
                [
                    (
                        "leads".into(),
                        "lead_id".into(),
                        "id".into(),
                        "CASCADE".into()
                    ),
                    (
                        "leads".into(),
                        "duplicate_of".into(),
                        "id".into(),
                        "SET NULL".into()
                    ),
                ]
                .into_iter()
                .collect()
            );
            assert_eq!(
                foreign_key_targets(&conn, "opportunity_duplicates"),
                [
                    (
                        "leads".into(),
                        "lead_id".into(),
                        "id".into(),
                        "CASCADE".into()
                    ),
                    (
                        "leads".into(),
                        "duplicate_lead_id".into(),
                        "id".into(),
                        "CASCADE".into()
                    ),
                ]
                .into_iter()
                .collect()
            );
        }
        assert!(db
            .conn()
            .execute(
                "INSERT INTO auth_failures (scope, subject_hash, attempted_at)
                 VALUES ('invalid-scope', 'subject', 1)",
                [],
            )
            .is_err());

        drop(db);
        let reopened = Db::new(path.to_str().unwrap()).unwrap();
        reopened.ensure_auth_rate_limits_schema().unwrap();
        let conn = reopened.conn();
        assert_eq!(schema_object_names(&conn, "table"), expected_tables);
        assert_eq!(schema_object_names(&conn, "index"), expected_indexes);
        drop(conn);
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_fresh_initialization_rolls_back_schema_changes() {
        let dir = temp_db_dir("failed-schema");
        let path = dir.join("legacy.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE contracts (id INTEGER PRIMARY KEY, title TEXT NOT NULL);
                 INSERT INTO contracts (title) VALUES ('keep for review');",
            )
            .unwrap();
        }

        assert!(Db::new(path.to_str().unwrap()).is_err());
        let conn = Connection::open(&path).unwrap();
        assert_eq!(
            schema_object_names(&conn, "table"),
            ["contracts".to_owned()].into_iter().collect()
        );
        assert_eq!(
            conn.query_row("SELECT title FROM contracts", [], |row| row
                .get::<_, String>(0))
                .unwrap(),
            "keep for review"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inserts_and_dedupes_leads_by_url() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        // Same URL -> not inserted again.
        assert!(!db.insert_lead(&sample_lead()).unwrap());
        assert_eq!(db.list_leads(None, None, None, 100).unwrap().len(), 1);
    }

    #[test]
    fn stats_releases_database_lock_before_counting_due_applications() {
        let db = test_db();
        let db_for_worker = db.clone();
        let (sender, receiver) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            let result = db_for_worker.stats().map(|stats| stats.total_leads);
            let _ = sender.send(result);
        });

        let total_leads = receiver
            .recv_timeout(std::time::Duration::from_secs(3))
            .expect("stats must not deadlock while counting due applications")
            .unwrap();
        assert_eq!(total_leads, 0);
    }

    #[test]
    fn new_leads_start_unscored_until_compared_with_a_profile() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        let lead_id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        assert_eq!(db.get_lead(lead_id).unwrap().unwrap().score, 0);
    }

    #[test]
    fn queue_flag_roundtrip_and_listing() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        let id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        // Not queued by default.
        assert!(db.list_queued_leads().unwrap().is_empty());
        db.set_lead_queued(id, true).unwrap();
        let q = db.list_queued_leads().unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].url, "https://upwork.com/jobs/~test");
        db.set_lead_queued(id, false).unwrap();
        assert!(db.list_queued_leads().unwrap().is_empty());
    }

    #[test]
    fn recompute_queued_resyncs_queue_for_threshold_changes() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        let id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        let profile = crate::hunt::Profile {
            name: None,
            title: None,
            email: None,
            location: None,
            rate: None,
            skills: vec![],
            experience: None,
            availability: None,
            bio: None,
            portfolio: None,
            linkedin: None,
            github: None,
            upwork: None,
            fiverr: None,
            freelancer: None,
            twitter: None,
            website: None,
            education: None,
            certifications: None,
            preferred_categories: vec![],
            preferred_employment_types: vec![],
            preferred_locations: vec![],
            remote_preference: None,
            entry_level_ok: false,
        };
        // High threshold -> not queued even after recompute.
        db.recompute_queued(&profile, 1000);
        assert!(db.list_queued_leads().unwrap().is_empty());
        // Threshold of 0 -> recompute queues the lead.
        db.recompute_queued(&profile, 0);
        let q = db.list_queued_leads().unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].id, id);
    }

    #[test]
    fn full_skill_fit_reaches_default_queue_threshold_and_rescoring_is_stable() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        let lead_id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        let profile = crate::hunt::Profile {
            name: None,
            title: None,
            email: None,
            location: None,
            rate: None,
            skills: vec!["React".into()],
            experience: None,
            availability: None,
            bio: None,
            portfolio: None,
            linkedin: None,
            github: None,
            upwork: None,
            fiverr: None,
            freelancer: None,
            twitter: None,
            website: None,
            education: None,
            certifications: None,
            preferred_categories: vec![],
            preferred_employment_types: vec![],
            preferred_locations: vec![],
            remote_preference: None,
            entry_level_ok: false,
        };

        db.recompute_queued(&profile, 75);
        assert_eq!(db.get_lead(lead_id).unwrap().unwrap().score, 75);
        assert_eq!(db.list_queued_leads().unwrap()[0].id, lead_id);

        db.recompute_queued(&profile, 75);
        assert_eq!(db.get_lead(lead_id).unwrap().unwrap().score, 75);
        assert_eq!(db.list_queued_leads().unwrap()[0].id, lead_id);
    }

    #[test]
    fn applications_due_includes_overdue_and_excludes_hired() {
        let db = test_db();
        assert!(db.insert_lead(&sample_lead()).unwrap());
        let lead_id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        let app_id = db
            .add_application(&NewApplication {
                lead_id,
                client_id: None,
                company: Some("Acme".into()),
                contact: None,
                notes: None,
                status: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            })
            .unwrap();
        // Move it to "applied" with an overdue follow-up window.
        let five_days_ago = chrono::Utc::now()
            .checked_sub_signed(chrono::Duration::days(5))
            .unwrap()
            .naive_utc()
            .to_string();
        db.update_application(
            app_id,
            &ApplicationUpdate {
                status: Some("applied".into()),
                applied_at: Some(five_days_ago.clone()),
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: None,
                company: None,
                contact: None,
                next_scheduled: Some(five_days_ago.clone()),
                notes: None,
                follow_up: false,
                interview_date: None,
                outcome: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            },
        )
        .unwrap();
        let due = db.list_applications_due().unwrap();
        assert!(
            due.iter().any(|a| a.id == app_id),
            "overdue app should be due"
        );

        // Marking it hired removes it from the due set.
        db.update_application(
            app_id,
            &ApplicationUpdate {
                status: Some("hired".into()),
                applied_at: Some(five_days_ago.clone()),
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: Some(chrono::Utc::now().naive_utc().to_string()),
                company: None,
                contact: None,
                next_scheduled: None,
                notes: None,
                follow_up: false,
                interview_date: None,
                outcome: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            },
        )
        .unwrap();
        let due_after = db.list_applications_due().unwrap();
        assert!(
            !due_after.iter().any(|a| a.id == app_id),
            "hired app should not be due"
        );
    }

    #[test]
    fn due_filter_ignores_unparseable_free_text_schedule_values() {
        let db = test_db();
        db.insert_lead(&sample_lead()).unwrap();
        let lead_id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        let app_id = db
            .add_application(&NewApplication {
                lead_id,
                client_id: None,
                company: None,
                contact: None,
                notes: None,
                status: Some("applied".into()),
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            })
            .unwrap();
        let five_days_ago = chrono::Utc::now()
            .checked_sub_signed(chrono::Duration::days(5))
            .unwrap()
            .naive_utc()
            .to_string();
        db.update_application(
            app_id,
            &ApplicationUpdate {
                status: None,
                applied_at: Some(five_days_ago),
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: None,
                company: None,
                contact: None,
                next_scheduled: Some("Wed after 10am".into()),
                notes: None,
                follow_up: false,
                interview_date: None,
                outcome: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            },
        )
        .unwrap();
        assert!(db.list_applications_due().unwrap().is_empty());
    }

    #[test]
    fn future_scheduled_follow_up_suppresses_the_default_overdue_fallback() {
        let db = test_db();
        db.insert_lead(&sample_lead()).unwrap();
        let lead_id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        let app_id = db
            .add_application(&NewApplication {
                lead_id,
                client_id: None,
                company: None,
                contact: None,
                notes: None,
                status: Some("applied".into()),
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            })
            .unwrap();
        let five_days_ago = chrono::Utc::now()
            .checked_sub_signed(chrono::Duration::days(5))
            .unwrap()
            .naive_utc()
            .to_string();
        let tomorrow = chrono::Utc::now()
            .checked_add_signed(chrono::Duration::days(1))
            .unwrap()
            .naive_utc()
            .to_string();
        db.update_application(
            app_id,
            &ApplicationUpdate {
                status: None,
                applied_at: Some(five_days_ago),
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: None,
                company: None,
                contact: None,
                next_scheduled: Some(tomorrow),
                notes: None,
                follow_up: false,
                interview_date: None,
                outcome: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            },
        )
        .unwrap();
        assert!(db.list_applications_due().unwrap().is_empty());
    }

    #[test]
    fn application_updates_record_history_and_allow_clearing_fields() {
        let db = test_db();
        db.insert_lead(&sample_lead()).unwrap();
        let lead_id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        let app_id = db
            .add_application(&NewApplication {
                lead_id,
                client_id: None,
                company: Some("Acme".into()),
                contact: None,
                notes: None,
                status: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            })
            .unwrap();
        db.update_application(
            app_id,
            &ApplicationUpdate {
                status: Some("applied".into()),
                applied_at: None,
                replied_at: None,
                interviewed_at: None,
                offered_at: None,
                hired_at: None,
                company: Some(String::new()),
                contact: None,
                next_scheduled: None,
                notes: Some("Submitted application".into()),
                follow_up: true,
                interview_date: None,
                outcome: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            },
        )
        .unwrap();

        let app = db.get_application(app_id).unwrap().unwrap();
        assert_eq!(app.status, "applied");
        assert!(app.company.is_none());
        assert_eq!(app.notes.as_deref(), Some("Submitted application"));
        let history = db.list_application_history(app_id).unwrap();
        assert_eq!(history.len(), 3);
        assert_eq!(history[0].event_type, "created");
        assert_eq!(history[1].event_type, "status_changed");
        assert_eq!(history[2].event_type, "follow_up");
        assert!(db
            .update_application(
                app_id,
                &ApplicationUpdate {
                    status: Some("unknown".into()),
                    applied_at: None,
                    replied_at: None,
                    interviewed_at: None,
                    offered_at: None,
                    hired_at: None,
                    company: None,
                    contact: None,
                    next_scheduled: None,
                    notes: None,
                    follow_up: false,
                    interview_date: None,
                    outcome: None,
                    resume_id: None,
                    draft_cover_letter: None,
                    draft_proposal: None,
                }
            )
            .is_err());
    }

    #[test]
    fn fresh_registration_and_application_lifecycle_use_isolated_persistent_databases() {
        let dir = temp_db_dir("registration");
        let central_path = dir.join("central.db");
        let central = Db::new(central_path.to_str().unwrap()).unwrap();
        central.ensure_auth_rate_limits_schema().unwrap();
        central
            .set_setting("keywords", "rust, embedded systems")
            .unwrap();

        assert_eq!(
            central
                .register_user_with_bootstrap_role("local-candidate", "$hash")
                .unwrap(),
            "admin"
        );
        let primary_path = dir.join(format!("user_{}.db", username_file_key("local-candidate")));
        central.create_user_data_at(&primary_path).unwrap();
        let primary = Db::new(primary_path.to_str().unwrap()).unwrap();
        assert_eq!(
            primary.get_setting("keywords").as_deref(),
            Some("rust, embedded systems")
        );
        assert_eq!(
            central.get_setting("keywords").as_deref(),
            Some("rust, embedded systems")
        );

        assert_eq!(
            central
                .register_user_with_bootstrap_role("second-candidate", "$hash")
                .unwrap(),
            "user"
        );
        let second_path = dir.join(format!("user_{}.db", username_file_key("second-candidate")));
        central.create_user_data_at(&second_path).unwrap();
        let second = Db::new(second_path.to_str().unwrap()).unwrap();
        assert!(second.list_leads(None, None, None, 100).unwrap().is_empty());

        primary.insert_lead(&sample_lead()).unwrap();
        let lead_id = primary
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        let application_id = primary
            .add_application(&NewApplication {
                lead_id,
                client_id: None,
                company: Some("Acme".into()),
                contact: None,
                notes: Some("Created from a fresh database".into()),
                status: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            })
            .unwrap();
        let created_history = primary.list_application_history(application_id).unwrap();
        assert_eq!(created_history.len(), 1);
        assert_eq!(created_history[0].event_type, "created");
        assert_eq!(created_history[0].status, "saved");

        primary
            .update_application(
                application_id,
                &ApplicationUpdate {
                    status: Some("applied".into()),
                    applied_at: None,
                    replied_at: None,
                    interviewed_at: None,
                    offered_at: None,
                    hired_at: None,
                    company: None,
                    contact: None,
                    next_scheduled: None,
                    notes: Some("Submitted".into()),
                    follow_up: true,
                    interview_date: None,
                    outcome: None,
                    resume_id: None,
                    draft_cover_letter: None,
                    draft_proposal: None,
                },
            )
            .unwrap();
        assert_eq!(
            primary
                .list_application_history(application_id)
                .unwrap()
                .len(),
            3
        );
        assert!(second.list_applications().unwrap().is_empty());
        drop(primary);

        let reopened = Db::new(primary_path.to_str().unwrap()).unwrap();
        let history = reopened.list_application_history(application_id).unwrap();
        assert_eq!(
            history
                .iter()
                .map(|event| event.event_type.as_str())
                .collect::<Vec<_>>(),
            vec!["created", "status_changed", "follow_up"]
        );
        assert_eq!(
            reopened
                .get_application(application_id)
                .unwrap()
                .unwrap()
                .status,
            "applied"
        );
        reopened.delete_application(application_id).unwrap();
        assert!(reopened
            .list_application_history(application_id)
            .unwrap()
            .is_empty());

        drop(reopened);
        drop(second);
        drop(central);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn application_history_migration_backfills_existing_rows_once() {
        let db = test_db();
        db.insert_lead(&sample_lead()).unwrap();
        let lead_id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        let app_id = db
            .add_application(&NewApplication {
                lead_id,
                client_id: None,
                company: None,
                contact: None,
                notes: None,
                status: None,
                resume_id: None,
                draft_cover_letter: None,
                draft_proposal: None,
            })
            .unwrap();
        db.conn()
            .execute(
                "DELETE FROM application_events WHERE application_id = ?1",
                params![app_id],
            )
            .unwrap();
        {
            let conn = db.conn();
            Db::migrate(&conn).unwrap();
            Db::migrate(&conn).unwrap();
        }
        let history = db.list_application_history(app_id).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].event_type, "created");
        assert_eq!(history[0].status, "saved");
    }

    #[test]
    fn duplicate_resolution_updates_pair_and_metadata_together() {
        let db = test_db();
        db.insert_lead(&sample_lead()).unwrap();
        let mut duplicate = sample_lead();
        duplicate.url = "https://upwork.com/jobs/~duplicate".into();
        db.insert_lead(&duplicate).unwrap();
        assert_eq!(db.detect_duplicates().unwrap(), 1);
        let pairs = db.list_duplicates().unwrap();
        let id = pairs[0]["id"].as_i64().unwrap();
        assert!(db.resolve_duplicate(id, "confirmed_duplicate").unwrap());
        let metadata = db.get_opportunity_metadata_record(2).unwrap();
        assert_eq!(metadata.duplicate_of, Some(1));
        assert!(db.resolve_duplicate(id, "dismissed").unwrap());
        let metadata = db.get_opportunity_metadata_record(2).unwrap();
        assert_eq!(metadata.duplicate_of, None);
        assert!(db.resolve_duplicate(id, "invalid").is_err());
    }

    #[test]
    fn freshness_updates_refresh_status_without_changing_duplicate_review() {
        let db = test_db();
        db.insert_lead(&sample_lead()).unwrap();
        let lead_id = db
            .lead_id_by_url("https://upwork.com/jobs/~test")
            .unwrap()
            .unwrap();
        let mut duplicate = sample_lead();
        duplicate.url = "https://upwork.com/jobs/~duplicate-freshness".into();
        db.insert_lead(&duplicate).unwrap();
        assert_eq!(db.detect_duplicates().unwrap(), 1);
        let duplicate_id = db.list_duplicates().unwrap()[0]["id"].as_i64().unwrap();
        db.resolve_duplicate(duplicate_id, "confirmed_duplicate")
            .unwrap();
        let duplicate_lead_id = db.lead_id_by_url(&duplicate.url).unwrap().unwrap();
        db.set_opportunity_metadata(duplicate_lead_id, None, None, None, "source_verified", None)
            .unwrap();
        db.update_freshness_check(duplicate_lead_id, "active")
            .unwrap();
        let metadata = db
            .get_opportunity_metadata_record(duplicate_lead_id)
            .unwrap();
        assert_eq!(metadata.verification_status, "source_verified");
        assert_eq!(metadata.review_status, "duplicate");
        assert_eq!(metadata.duplicate_of, Some(lead_id));
        assert_eq!(metadata.availability_override.as_deref(), Some("active"));
        assert_eq!(
            db.list_opportunity_freshness()
                .unwrap()
                .into_iter()
                .find(|freshness| freshness.lead_id == duplicate_lead_id)
                .unwrap()
                .availability_status,
            "active"
        );
        let old_check = chrono::Utc::now()
            .checked_sub_signed(chrono::Duration::days(20))
            .unwrap()
            .naive_utc()
            .to_string();
        db.conn()
            .execute(
                "UPDATE opportunity_metadata SET last_checked_at = ?1 WHERE lead_id = ?2",
                params![old_check, duplicate_lead_id],
            )
            .unwrap();
        assert_eq!(
            db.list_opportunity_freshness()
                .unwrap()
                .into_iter()
                .find(|freshness| freshness.lead_id == duplicate_lead_id)
                .unwrap()
                .availability_status,
            "stale"
        );
    }

    #[test]
    fn legacy_opportunity_metadata_gets_availability_override_column() {
        let db = test_db();
        {
            let conn = db.conn();
            conn.execute(
                "ALTER TABLE opportunity_metadata DROP COLUMN availability_override",
                [],
            )
            .unwrap();
            Db::migrate(&conn).unwrap();
        }
        let conn = db.conn();
        let has_column: bool = conn
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM pragma_table_info('opportunity_metadata')
                    WHERE name = 'availability_override'
                )",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(has_column);
    }

    #[test]
    fn resume_roundtrip_is_per_user_and_deletes_cleanly() {
        let db = test_db();
        let extracted = serde_json::json!({
            "skills": ["Rust", "React"],
            "education": [],
            "experience": [],
            "certifications": [],
            "projects": [],
            "summary": "Software developer",
            "review_required": true
        });
        let id = db
            .insert_resume(
                "candidate.docx",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                b"stored-docx-content",
                "Candidate has Rust and React experience.",
                &extracted,
            )
            .unwrap();
        let resume = db.get_resume(id).unwrap().unwrap();
        assert_eq!(resume.filename, "candidate.docx");
        assert_eq!(
            resume.extracted_json.unwrap()["skills"][0].as_str(),
            Some("Rust")
        );
        assert!(db.delete_resume(id).unwrap());
        assert!(db.get_resume(id).unwrap().is_none());
    }

    #[test]
    fn migration_drops_empty_contracts_table_and_preserves_career_data() {
        let db = test_db();
        let conn = db.conn();
        conn.execute_batch(
            "INSERT INTO leads (source, title) VALUES ('manual', 'Opportunity');
             INSERT INTO clients (name) VALUES ('Alice');
             INSERT INTO applications (lead_id) VALUES (1);
             CREATE TABLE contracts (
                 id INTEGER PRIMARY KEY,
                 client_id INTEGER NOT NULL REFERENCES clients(id),
                 title TEXT NOT NULL,
                 amount_wei TEXT
             );
             UPDATE settings
                 SET value = 'web development, react, rust, python, blockchain, solidity'
                 WHERE key = 'keywords';",
        )
        .unwrap();

        Db::migrate(&conn).unwrap();

        let contracts_table_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'contracts'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(contracts_table_count, 0);
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM leads", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM clients", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM applications", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row(
                "SELECT value FROM settings WHERE key = 'keywords'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap(),
            "web development, react, rust, python"
        );
    }

    #[test]
    fn migration_refuses_to_drop_nonempty_contracts_table() {
        let db = test_db();
        let conn = db.conn();
        conn.execute_batch(
            "CREATE TABLE contracts (
                 id INTEGER PRIMARY KEY,
                 title TEXT NOT NULL
             );
             INSERT INTO contracts (title) VALUES ('Legacy record');
             UPDATE settings
                 SET value = 'web development, react, rust, python, blockchain, solidity'
                 WHERE key = 'keywords';",
        )
        .unwrap();

        assert!(Db::migrate(&conn).is_err());
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM contracts", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row(
                "SELECT value FROM settings WHERE key = 'keywords'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap(),
            "web development, react, rust, python, blockchain, solidity"
        );
    }

    #[test]
    fn settings_roundtrip_and_defaults() {
        let db = test_db();
        assert!(!db.get_keywords().is_empty());
        assert!(!db
            .get_keywords()
            .iter()
            .any(|keyword| keyword == "blockchain" || keyword == "solidity"));
        db.set_setting("keywords", "rust, react").unwrap();
        assert_eq!(
            db.get_keywords(),
            vec!["rust".to_string(), "react".to_string()]
        );
    }

    #[test]
    fn migration_preserves_custom_keyword_settings() {
        let db = test_db();
        db.set_setting("keywords", "blockchain jobs, rust").unwrap();
        Db::migrate(&db.conn()).unwrap();
        assert_eq!(
            db.get_keywords(),
            vec!["blockchain jobs".to_string(), "rust".to_string()]
        );
    }

    #[test]
    fn register_user_and_retrieve_hash() {
        let db = test_db();
        assert!(!db.user_exists("alice"));
        db.register_user("alice", "$hash").unwrap();
        assert!(db.user_exists("alice"));
        assert_eq!(db.user_password_hash("alice").as_deref(), Some("$hash"));
        assert_eq!(db.user_password_hash("nobody"), None);
    }

    #[test]
    fn duplicate_username_rejected() {
        let db = test_db();
        db.register_user("bob", "$h1").unwrap();
        assert!(db.register_user("bob", "$h2").is_err());
    }

    #[test]
    fn list_users_returns_registered_accounts() {
        let db = test_db();
        assert!(db.list_users().unwrap().is_empty());
        db.register_user("zeta", "$h").unwrap();
        db.register_user("alpha", "$h").unwrap();
        assert_eq!(
            db.list_users().unwrap(),
            vec!["alpha".to_string(), "zeta".to_string()]
        );
    }

    #[test]
    fn concurrent_registration_bootstraps_only_one_admin() {
        let path = std::env::temp_dir().join(format!(
            "leadgen-admin-bootstrap-{}-{}.db",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let db_a = Db::new(path.to_str().unwrap()).unwrap();
        let db_b = Db::new(path.to_str().unwrap()).unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let first = {
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                db_a.register_user_with_bootstrap_role("first", "$hash")
                    .unwrap()
            })
        };
        let second = {
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                db_b.register_user_with_bootstrap_role("second", "$hash")
                    .unwrap()
            })
        };
        let roles = [first.join().unwrap(), second.join().unwrap()];
        assert_eq!(
            roles.iter().filter(|role| role.as_str() == "admin").count(),
            1
        );
        drop(roles);
        let db = Db::new(path.to_str().unwrap()).unwrap();
        let admin_count: i64 = db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM users WHERE role = 'admin'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(admin_count, 1);
        drop(db);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn admin_cannot_be_removed_as_the_last_admin_and_can_be_recovered() {
        let db = test_db();
        db.register_user_with_role("admin", "$hash", "admin")
            .unwrap();
        db.register_user_with_role("member", "$hash", "user")
            .unwrap();
        assert_eq!(
            db.set_user_role_preserving_admin("admin", "user").unwrap(),
            AdminUpdateOutcome::LastAdmin
        );
        assert_eq!(
            db.delete_user_account_preserving_admin("admin").unwrap(),
            AdminUpdateOutcome::LastAdmin
        );
        assert_eq!(
            db.promote_configured_admin_if_none("member").unwrap(),
            AdminBootstrapOutcome::AlreadyConfigured
        );

        assert_eq!(
            db.set_user_role_preserving_admin("member", "admin")
                .unwrap(),
            AdminUpdateOutcome::Updated
        );
        assert_eq!(
            db.set_user_role_preserving_admin("admin", "user").unwrap(),
            AdminUpdateOutcome::Updated
        );
        assert_eq!(db.user_role("member").as_deref(), Some("admin"));
        assert_eq!(db.user_role("admin").as_deref(), Some("user"));
    }

    #[test]
    fn deleting_account_then_registering_same_username_uses_fresh_database() {
        let dir = std::env::temp_dir().join(format!(
            "leadgen-delete-recreate-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let central = test_db();
        central
            .register_user_with_role("admin", "$hash", "admin")
            .unwrap();
        central
            .register_user_with_role("reused-name", "$hash", "user")
            .unwrap();

        let user_path = dir.join(format!("user_{}.db", username_file_key("reused-name")));
        let user_db = Db::new(user_path.to_str().unwrap()).unwrap();
        user_db
            .set_setting("private_marker", "old-account-data")
            .unwrap();
        drop(user_db);

        let cached = user_db_for_path("reused-name", &user_path);
        assert_eq!(
            cached.get_setting("private_marker").as_deref(),
            Some("old-account-data")
        );
        drop(cached);

        assert_eq!(
            central
                .delete_user_account_preserving_admin_at("reused-name", &user_path)
                .unwrap(),
            AdminUpdateOutcome::Updated
        );
        assert!(!user_path.exists());
        assert_eq!(central.user_role("reused-name"), None);

        let archive_root = dir.join("deleted-user-data");
        let archive_dir = std::fs::read_dir(&archive_root)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.is_dir())
            .expect("the old per-user database must be retained in the archive");
        let archived_path =
            archive_dir.join(format!("user_{}.db", username_file_key("reused-name")));
        let archived =
            Connection::open_with_flags(&archived_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        assert_eq!(
            archived
                .query_row(
                    "SELECT value FROM settings WHERE key = 'private_marker'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
            "old-account-data"
        );
        drop(archived);

        central
            .register_user_with_role("reused-name", "$new-hash", "user")
            .unwrap();
        let recreated = user_db_for_path("reused-name", &user_path);
        assert_eq!(recreated.get_setting("private_marker"), None);

        drop(recreated);
        let cached = retire_user_db(&user_path);
        assert!(wait_for_user_db_close(cached).is_ok());
        release_user_db_retirement(&user_path);
        drop(central);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn configured_admin_can_recover_when_no_admin_exists() {
        let db = test_db();
        db.register_user("owner", "$hash").unwrap();
        assert_eq!(
            db.promote_configured_admin_if_none("OWNER").unwrap(),
            AdminBootstrapOutcome::Promoted
        );
        assert_eq!(db.user_role("owner").as_deref(), Some("admin"));
        assert_eq!(
            db.promote_configured_admin_if_none("missing").unwrap(),
            AdminBootstrapOutcome::AlreadyConfigured
        );
    }

    #[test]
    fn legacy_user_database_migration_preserves_data_and_source() {
        let dir = std::env::temp_dir().join(format!(
            "leadgen-user-db-migration-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let central = Db::new(dir.join("central.db").to_str().unwrap()).unwrap();
        central.register_user("candidate.name", "$hash").unwrap();
        let legacy_path = legacy_user_db_path(&dir, "candidate.name");
        let legacy = Db::new(legacy_path.to_str().unwrap()).unwrap();
        legacy.set_setting("migration_test", "preserved").unwrap();
        legacy.insert_lead(&sample_lead()).unwrap();

        assert_eq!(central.migrate_user_data_files_with_dir(&dir).unwrap(), 1);
        let target_path = dir.join(format!("user_{}.db", username_file_key("candidate.name")));
        let migrated = Db::new(target_path.to_str().unwrap()).unwrap();
        assert_eq!(
            migrated.get_setting("migration_test").as_deref(),
            Some("preserved")
        );
        assert_eq!(migrated.list_leads(None, None, None, 100).unwrap().len(), 1);
        assert!(legacy_path.exists());
        assert_eq!(
            database_table_row_counts(&legacy.conn()).unwrap(),
            database_table_row_counts(&migrated.conn()).unwrap()
        );
        assert_eq!(
            central.get_setting("user_db_layout_version").as_deref(),
            Some("2")
        );
        central.register_user("candidate_name", "$hash").unwrap();
        let new_account_path = dir.join(format!("user_{}.db", username_file_key("candidate_name")));
        Db::new(new_account_path.to_str().unwrap()).unwrap();
        assert_eq!(central.migrate_user_data_files_with_dir(&dir).unwrap(), 0);

        drop(migrated);
        drop(legacy);
        drop(central);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_database_collision_aborts_migration_without_copying() {
        let dir = std::env::temp_dir().join(format!(
            "leadgen-user-db-collision-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let central = Db::new(dir.join("central.db").to_str().unwrap()).unwrap();
        central.register_user("candidate.name", "$hash").unwrap();
        central.register_user("candidate_name", "$hash").unwrap();
        let legacy_path = legacy_user_db_path(&dir, "candidate.name");
        let legacy = Db::new(legacy_path.to_str().unwrap()).unwrap();
        legacy.set_setting("migration_test", "preserved").unwrap();

        assert!(central.migrate_user_data_files_with_dir(&dir).is_err());
        assert!(legacy_path.exists());
        assert!(!dir
            .join(format!("user_{}.db", username_file_key("candidate.name")))
            .exists());
        assert!(!dir
            .join(format!("user_{}.db", username_file_key("candidate_name")))
            .exists());

        drop(legacy);
        drop(central);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn per_user_data_is_isolated() {
        // Unique temp dir so parallel test runs don't collide.
        let dir = std::env::temp_dir().join(format!("leadgen_iso_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        set_user_data_dir(&dir.to_string_lossy());

        let reg = test_db();
        reg.create_user_data("alice").unwrap();
        reg.create_user_data("bob").unwrap();

        let alice = user_db_for("alice");
        let bob = user_db_for("bob");

        // Settings defaults are seeded per user.
        assert!(!alice.get_keywords().is_empty());
        assert!(!bob.get_keywords().is_empty());

        // Insert a lead into Alice's DB only.
        alice.insert_lead(&sample_lead()).unwrap();
        assert_eq!(alice.list_leads(None, None, None, 100).unwrap().len(), 1);
        // Bob never sees Alice's lead.
        assert_eq!(bob.list_leads(None, None, None, 100).unwrap().len(), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
