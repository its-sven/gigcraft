//! Users and roles, kept in `<data>/users.toml`.
//!
//! Passwords are stored as argon2id hashes (PHC strings). The file is written
//! atomically and readable by its owner only.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The file in the data folder.
pub const USERS_FILE: &str = "users.toml";
/// Shortest password accepted.
pub const MIN_PASSWORD_CHARS: usize = 10;
/// Longest password accepted (bytes).
pub const MAX_PASSWORD_BYTES: usize = 1024;
/// Longest user name (the engine keeps note authors to 40 characters).
pub const MAX_NAME_CHARS: usize = 40;

/// What a user may do. Each role can do everything the one before can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// Read songs, setlists and charts, export and download.
    Viewer,
    /// A viewer who can also add, change and remove chart notes.
    Member,
    /// Runs every command: edits songs and setlists, imports, perform mode.
    Leader,
    /// A leader who also manages users.
    Admin,
}

impl Role {
    pub const ALL: [Role; 4] = [Role::Viewer, Role::Member, Role::Leader, Role::Admin];

    /// Exactly "viewer", "member", "leader" or "admin".
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "viewer" => Some(Self::Viewer),
            "member" => Some(Self::Member),
            "leader" => Some(Self::Leader),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Member => "member",
            Self::Leader => "leader",
            Self::Admin => "admin",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum UserError {
    #[error("{0}")]
    Io(String),
    #[error("users file: {0}")]
    Format(String),
    #[error(
        "a user name has 1 to {MAX_NAME_CHARS} characters: letters, digits, '.', '_', '-' or '@'"
    )]
    InvalidName,
    #[error("unknown role (use viewer, member, leader or admin)")]
    InvalidRole,
    #[error(
        "a password needs at least {MIN_PASSWORD_CHARS} characters (and at most {MAX_PASSWORD_BYTES} bytes)"
    )]
    WeakPassword,
    #[error("a new user needs a password")]
    PasswordRequired,
    #[error("no such user")]
    NotFound,
    #[error("the last admin cannot be removed or demoted")]
    LastAdmin,
    #[error("password hashing failed")]
    Hash,
}

/// A user as kept in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub role: Role,
    /// argon2id PHC string.
    pub hash: String,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct UsersFile {
    #[serde(default, rename = "user")]
    users: Vec<UserRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
struct UserRecord {
    name: String,
    role: String,
    hash: String,
}

/// What [`UserStore::set`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetOutcome {
    Created,
    Updated {
        role_changed: bool,
        password_changed: bool,
    },
}

/// Identity of the file on disk, to notice changes by the command line tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<std::time::SystemTime>,
    len: u64,
    inode: u64,
}

fn stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    #[cfg(unix)]
    let inode = std::os::unix::fs::MetadataExt::ino(&meta);
    #[cfg(not(unix))]
    let inode = 0;
    Some(Stamp {
        modified: meta.modified().ok(),
        len: meta.len(),
        inode,
    })
}

/// The users of one server.
#[derive(Debug, Clone)]
pub struct UserStore {
    path: PathBuf,
    users: Vec<User>,
    stamp: Option<Stamp>,
}

/// True for 1 to 40 characters of letters, digits, `.`, `_`, `-` and `@`.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    let n = name.chars().count();
    (1..=MAX_NAME_CHARS).contains(&n)
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@'))
}

/// Accepts a new password: at least 10 characters, at most 1024 bytes.
pub fn check_new_password(password: &str) -> Result<(), UserError> {
    if password.chars().count() < MIN_PASSWORD_CHARS || password.len() > MAX_PASSWORD_BYTES {
        return Err(UserError::WeakPassword);
    }
    Ok(())
}

/// An argon2id hash (default parameters, random salt) as a PHC string.
pub fn hash_password(password: &str) -> Result<String, UserError> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|_| UserError::Hash)?;
    let salt = SaltString::encode_b64(&salt).map_err(|_| UserError::Hash)?;
    argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| UserError::Hash)
}

/// Checks a password against a PHC hash (constant time inside argon2).
/// A hash that cannot be read never matches.
#[must_use]
pub fn verify_password(hash: &str, password: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => argon2::Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

impl UserStore {
    /// Load `<data>/users.toml`; a missing file means no users yet.
    pub fn open(data_dir: &Path) -> Result<Self, UserError> {
        let mut store = Self {
            path: data_dir.join(USERS_FILE),
            users: Vec::new(),
            stamp: None,
        };
        store.load()?;
        Ok(store)
    }

    fn load(&mut self) -> Result<(), UserError> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.users.clear();
                self.stamp = None;
                return Ok(());
            }
            Err(e) => return Err(UserError::Io(format!("cannot read the users file: {e}"))),
        };
        let file: UsersFile =
            toml::from_str(&text).map_err(|e| UserError::Format(e.to_string()))?;
        let mut users = Vec::with_capacity(file.users.len());
        for r in file.users {
            if !valid_name(&r.name) {
                return Err(UserError::Format(format!("bad user name {:?}", r.name)));
            }
            let role = Role::parse(&r.role)
                .ok_or_else(|| UserError::Format(format!("unknown role {:?}", r.role)))?;
            if users
                .iter()
                .any(|u: &User| u.name.eq_ignore_ascii_case(&r.name))
            {
                return Err(UserError::Format(format!("user {:?} twice", r.name)));
            }
            users.push(User {
                name: r.name,
                role,
                hash: r.hash,
            });
        }
        self.users = users;
        self.stamp = stamp(&self.path);
        Ok(())
    }

    /// Read the file again if it changed on disk (the command line tool edits
    /// it while the server runs). Returns the names of users that were
    /// removed or whose role or password changed.
    pub fn reload_if_changed(&mut self) -> Result<Vec<String>, UserError> {
        if stamp(&self.path) == self.stamp {
            return Ok(Vec::new());
        }
        let before = std::mem::take(&mut self.users);
        if let Err(e) = self.load() {
            self.users = before;
            return Err(e);
        }
        Ok(before
            .into_iter()
            .filter(|old| self.get(&old.name) != Some(old))
            .map(|old| old.name)
            .collect())
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn list(&self) -> &[User] {
        &self.users
    }

    /// A user by name (case ignored).
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&User> {
        self.users
            .iter()
            .find(|u| u.name.eq_ignore_ascii_case(name))
    }

    #[must_use]
    pub fn admins(&self) -> usize {
        self.users.iter().filter(|u| u.role == Role::Admin).count()
    }

    /// Create a user or change role and/or password hash. Creating needs a hash.
    pub fn set(
        &mut self,
        name: &str,
        role: Role,
        hash: Option<String>,
    ) -> Result<SetOutcome, UserError> {
        if !valid_name(name) {
            return Err(UserError::InvalidName);
        }
        let admins = self.admins();
        let before = self.users.clone();
        let outcome = match self
            .users
            .iter_mut()
            .find(|u| u.name.eq_ignore_ascii_case(name))
        {
            Some(user) => {
                if user.role == Role::Admin && role != Role::Admin && admins <= 1 {
                    return Err(UserError::LastAdmin);
                }
                let role_changed = user.role != role;
                user.role = role;
                let password_changed = hash.is_some();
                if let Some(h) = hash {
                    user.hash = h;
                }
                SetOutcome::Updated {
                    role_changed,
                    password_changed,
                }
            }
            None => {
                let hash = hash.ok_or(UserError::PasswordRequired)?;
                self.users.push(User {
                    name: name.to_string(),
                    role,
                    hash,
                });
                SetOutcome::Created
            }
        };
        self.commit(before)?;
        Ok(outcome)
    }

    /// Change a user's password hash.
    pub fn set_password(&mut self, name: &str, hash: String) -> Result<(), UserError> {
        let before = self.users.clone();
        let user = self
            .users
            .iter_mut()
            .find(|u| u.name.eq_ignore_ascii_case(name))
            .ok_or(UserError::NotFound)?;
        user.hash = hash;
        self.commit(before)
    }

    /// Save, or go back to `before` when the file cannot be written.
    fn commit(&mut self, before: Vec<User>) -> Result<(), UserError> {
        if let Err(e) = self.save() {
            self.users = before;
            return Err(e);
        }
        Ok(())
    }

    /// Remove a user; the last admin stays.
    pub fn remove(&mut self, name: &str) -> Result<User, UserError> {
        let i = self
            .users
            .iter()
            .position(|u| u.name.eq_ignore_ascii_case(name))
            .ok_or(UserError::NotFound)?;
        if self.users[i].role == Role::Admin && self.admins() <= 1 {
            return Err(UserError::LastAdmin);
        }
        let user = self.users.remove(i);
        if let Err(e) = self.save() {
            self.users.insert(i, user);
            return Err(e);
        }
        Ok(user)
    }

    /// Write the file atomically, readable by the owner only.
    fn save(&mut self) -> Result<(), UserError> {
        let file = UsersFile {
            users: self
                .users
                .iter()
                .map(|u| UserRecord {
                    name: u.name.clone(),
                    role: u.role.as_str().to_string(),
                    hash: u.hash.clone(),
                })
                .collect(),
        };
        let text = toml::to_string(&file).map_err(|e| UserError::Format(e.to_string()))?;
        let dir = self
            .path
            .parent()
            .ok_or_else(|| UserError::Io("the users file has no folder".into()))?;
        create_private_dir(dir)?;
        let io = |e: std::io::Error| UserError::Io(format!("cannot write the users file: {e}"));
        let mut tmp = tempfile::Builder::new()
            .prefix(".users-")
            .suffix(".tmp")
            .tempfile_in(dir)
            .map_err(io)?;
        {
            use std::io::Write;
            let f = tmp.as_file_mut();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                f.set_permissions(std::fs::Permissions::from_mode(0o600))
                    .map_err(io)?;
            }
            f.write_all(text.as_bytes()).map_err(io)?;
            f.sync_all().map_err(io)?;
        }
        tmp.persist(&self.path).map_err(|e| io(e.error))?;
        self.stamp = stamp(&self.path);
        Ok(())
    }
}

/// Create a folder (and parents) that only its owner can enter.
pub fn create_private_dir(dir: &Path) -> Result<(), UserError> {
    if dir.is_dir() {
        return Ok(());
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(dir)
        .map_err(|e| UserError::Io(format!("cannot create {}: {e}", dir.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_roles() {
        assert!(valid_name("anna"));
        assert!(valid_name("anna.b-1@band"));
        assert!(!valid_name(""));
        assert!(!valid_name("an na"));
        assert!(!valid_name("../x"));
        assert!(!valid_name(&"a".repeat(41)));
        assert_eq!(Role::parse("leader"), Some(Role::Leader));
        assert_eq!(Role::parse("Leader"), None);
        assert_eq!(Role::parse("root"), None);
        assert!(Role::Admin > Role::Leader && Role::Member > Role::Viewer);
    }

    #[test]
    fn hash_and_verify() {
        let h = hash_password("correct horse").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password(&h, "correct horse"));
        assert!(!verify_password(&h, "wrong horse!"));
        assert!(!verify_password("not a hash", "x"));
    }

    #[test]
    fn store_round_trip_and_last_admin() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = UserStore::open(dir.path()).unwrap();
        assert!(s.list().is_empty());
        assert!(matches!(
            s.set("anna", Role::Admin, None),
            Err(UserError::PasswordRequired)
        ));
        s.set("anna", Role::Admin, Some("h1".into())).unwrap();
        s.set("ben", Role::Viewer, Some("h2".into())).unwrap();
        assert!(matches!(s.remove("ANNA"), Err(UserError::LastAdmin)));
        assert!(matches!(
            s.set("anna", Role::Leader, None),
            Err(UserError::LastAdmin)
        ));
        let again = UserStore::open(dir.path()).unwrap();
        assert_eq!(again.list().len(), 2);
        assert_eq!(again.get("Ben").map(|u| u.role), Some(Role::Viewer));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(s.path()).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        s.remove("ben").unwrap();
        assert!(s.get("ben").is_none());
    }
}
