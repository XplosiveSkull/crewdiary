//! Team / multi-user (local only).
//!
//! Single-boss is the default and stays unchanged: with no users in the
//! DB, every local CLI call is the boss. Once the boss adds people,
//! identity comes from CREWDIARY_USER (+ CREWDIARY_USER_TOKEN when the
//! user was given a token). Roles:
//!   boss   — everything, incl. team management
//!   admin  — approve decisions, manage agents/tasks, not team roles
//!   member — assign/manage own agents' tasks, own schedule/dumps
//!   viewer — read-only
//! Every consequential action is audit-logged with the actor.

use crate::db;
use crate::paint;
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};

#[derive(Debug, Clone)]
pub struct Actor {
    pub id: Option<i64>,
    pub name: String,
    pub role: String, // boss|admin|member|viewer
}

impl Actor {
    pub fn is_boss(&self) -> bool {
        self.role == "boss"
    }
    pub fn can_approve(&self) -> bool {
        matches!(self.role.as_str(), "boss" | "admin")
    }
    pub fn can_write(&self) -> bool {
        self.role != "viewer"
    }
}

pub fn valid_role(s: &str) -> Result<()> {
    match s {
        "boss" | "admin" | "member" | "viewer" => Ok(()),
        _ => bail!("role must be boss, admin, member, or viewer (got '{s}')"),
    }
}

fn user_count(conn: &Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM users WHERE disabled=0", [], |r| {
        r.get(0)
    })
    .unwrap_or(0)
}

/// Who is running this CLI call?
/// - No team yet  -> implicit boss (original single-user behaviour).
/// - CREWDIARY_USER set -> that user; token checked if one was issued.
/// - Team exists but no identity -> refuse mutating identity: viewer,
///   so read commands work and writes explain themselves.
pub fn current_actor(conn: &Connection) -> Result<Actor> {
    if user_count(conn) == 0 {
        return Ok(Actor {
            id: None,
            name: "boss".into(),
            role: "boss".into(),
        });
    }
    let name = match std::env::var("CREWDIARY_USER") {
        Ok(n) if !n.trim().is_empty() => n.trim().to_string(),
        _ => {
            return Ok(Actor {
                id: None,
                name: "anonymous".into(),
                role: "viewer".into(),
            })
        }
    };
    let row: Option<(i64, String, Option<String>, i64)> = conn
        .query_row(
            "SELECT id, role, token_hash, disabled FROM users WHERE name=?1",
            params![name],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok();
    let (id, role, token_hash, disabled) =
        row.with_context(|| format!("no team user named '{name}' (crewdiary team list)"))?;
    if disabled == 1 {
        bail!("team user '{name}' is disabled");
    }
    if let Some(hash) = token_hash {
        let presented = std::env::var("CREWDIARY_USER_TOKEN").unwrap_or_default();
        if !db::hash_eq(&db::sha256_hex(presented.trim().as_bytes()), &hash) {
            bail!(
                "set CREWDIARY_USER_TOKEN for '{name}' (issued by `crewdiary team add`, boss can re-issue with `team token {name}`)"
            );
        }
    }
    Ok(Actor {
        id: Some(id),
        name,
        role,
    })
}

pub fn require_write(actor: &Actor, what: &str) -> Result<()> {
    if !actor.can_write() {
        bail!(
            "'{}' is {} — read-only. {what} needs member or above. \
             (Team mode: set CREWDIARY_USER to your name.)",
            actor.name,
            actor.role
        );
    }
    Ok(())
}

pub fn require_approve(actor: &Actor) -> Result<()> {
    if !actor.can_approve() {
        bail!(
            "'{}' ({}) cannot approve decisions — boss/admin only. \
             Agents never can, members ask the boss.",
            actor.name,
            actor.role
        );
    }
    Ok(())
}

/// Member may only touch agents they own (or unowned legacy agents are
/// boss/admin territory once a team exists).
pub fn require_agent_access(conn: &Connection, actor: &Actor, agent_id: i64) -> Result<()> {
    if actor.can_approve() {
        return Ok(());
    }
    require_write(actor, "Managing tasks")?;
    let owner: Option<i64> = conn
        .query_row(
            "SELECT owner_user_id FROM agents WHERE id=?1",
            params![agent_id],
            |r| r.get(0),
        )
        .unwrap_or(None);
    if owner.is_some() && owner == actor.id {
        return Ok(());
    }
    bail!(
        "'{}' can only assign/manage their own agents (this one belongs to someone else)",
        actor.name
    );
}

fn audit(conn: &Connection, actor: &Actor, kind: &str, payload: serde_json::Value) -> Result<()> {
    let mut p = payload;
    p["actor"] = serde_json::json!(actor.name);
    p["actor_role"] = serde_json::json!(actor.role);
    db::log_event(conn, kind, None, None, p)
}

pub fn add(conn: &Connection, name: &str, role: &str) -> Result<()> {
    valid_role(role)?;
    let name = name.trim();
    if name.is_empty() || name.chars().any(|c| c.is_control() || c == '/') {
        bail!("user name must be non-empty without control characters or '/'");
    }
    let actor = current_actor(conn)?;
    let first = user_count(conn) == 0;
    if !first && !actor.is_boss() {
        bail!("only the boss can add team members");
    }
    // First user added becomes the boss record (keeps single-boss
    // semantics explicit); later adds use the requested role.
    let role = if first { "boss" } else { role };
    let token = db::new_token("cu");
    conn.execute(
        "INSERT INTO users(name, role, token_hash, created_at) VALUES(?1,?2,?3,?4)",
        params![
            name,
            role,
            db::sha256_hex(token.as_bytes()),
            db::ts(db::now_local())
        ],
    )
    .with_context(|| format!("team user '{name}' already exists"))?;
    audit(
        conn,
        &actor,
        "team_user_added",
        serde_json::json!({"user": name, "role": role}),
    )?;
    println!(
        "{} team user '{}' added as {}",
        paint("32", "✓"),
        name,
        role
    );
    println!("  Their token (shown once, store it safely): {token}");
    println!("  They run:  CREWDIARY_USER={name} CREWDIARY_USER_TOKEN=<token> crewdiary brief");
    if first {
        println!("  (First user = boss. Add others: crewdiary team add <name> --role member|admin|viewer)");
    }
    Ok(())
}

pub fn list(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare(
        "SELECT u.name, u.role, u.disabled,
                (SELECT COUNT(*) FROM agents a WHERE a.owner_user_id=u.id)
         FROM users u ORDER BY CASE u.role WHEN 'boss' THEN 0 WHEN 'admin' THEN 1
                                       WHEN 'member' THEN 2 ELSE 3 END, u.name",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if rows.is_empty() {
        println!(
            "Single-boss mode (no team). Add people:  crewdiary team add <name> --role member"
        );
        println!("Roles: boss (everything) · admin (approve+manage) · member (own agents) · viewer (read-only)");
        return Ok(());
    }
    for (name, role, disabled, agents) in rows {
        println!(
            "  {:<20} {:<7} {} agent(s){}",
            name,
            role,
            agents,
            if disabled == 1 { "  [disabled]" } else { "" }
        );
    }
    Ok(())
}

pub fn set_role(conn: &Connection, name: &str, role: &str) -> Result<()> {
    valid_role(role)?;
    let actor = current_actor(conn)?;
    if !actor.is_boss() {
        bail!("only the boss can change roles");
    }
    // Never demote the last boss.
    if role != "boss" {
        let bosses: i64 = conn.query_row(
            "SELECT COUNT(*) FROM users WHERE role='boss' AND disabled=0 AND name!=?1",
            params![name],
            |r| r.get(0),
        )?;
        let is_boss: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM users WHERE name=?1 AND role='boss'",
                params![name],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if is_boss == 1 && bosses == 0 {
            bail!("'{name}' is the only boss — promote someone else first");
        }
    }
    let n = conn.execute(
        "UPDATE users SET role=?1 WHERE name=?2",
        params![role, name],
    )?;
    if n == 0 {
        bail!("no team user named '{name}'");
    }
    audit(
        conn,
        &actor,
        "team_role_changed",
        serde_json::json!({"user": name, "role": role}),
    )?;
    println!("{} {} is now {}", paint("32", "✓"), name, role);
    Ok(())
}

pub fn set_disabled(conn: &Connection, name: &str, disabled: bool) -> Result<()> {
    let actor = current_actor(conn)?;
    if !actor.is_boss() {
        bail!("only the boss can disable/enable team members");
    }
    if disabled {
        let bosses: i64 = conn.query_row(
            "SELECT COUNT(*) FROM users WHERE role='boss' AND disabled=0 AND name!=?1",
            params![name],
            |r| r.get(0),
        )?;
        let is_boss: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM users WHERE name=?1 AND role='boss'",
                params![name],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if is_boss == 1 && bosses == 0 {
            bail!("'{name}' is the only boss — cannot disable");
        }
    }
    let n = conn.execute(
        "UPDATE users SET disabled=?1 WHERE name=?2",
        params![disabled as i64, name],
    )?;
    if n == 0 {
        bail!("no team user named '{name}'");
    }
    audit(
        conn,
        &actor,
        if disabled {
            "team_user_disabled"
        } else {
            "team_user_enabled"
        },
        serde_json::json!({"user": name}),
    )?;
    println!(
        "{} {} {}",
        paint("32", "✓"),
        name,
        if disabled { "disabled" } else { "enabled" }
    );
    Ok(())
}

pub fn reissue_token(conn: &Connection, name: &str) -> Result<()> {
    let actor = current_actor(conn)?;
    if !actor.is_boss() && actor.name != name {
        bail!("only the boss (or the user themself) can re-issue a token");
    }
    let token = db::new_token("cu");
    let n = conn.execute(
        "UPDATE users SET token_hash=?1 WHERE name=?2",
        params![db::sha256_hex(token.as_bytes()), name],
    )?;
    if n == 0 {
        bail!("no team user named '{name}'");
    }
    audit(
        conn,
        &actor,
        "team_token_reissued",
        serde_json::json!({"user": name}),
    )?;
    println!(
        "{} new token for {} (shown once): {token}",
        paint("32", "✓"),
        name
    );
    Ok(())
}

/// Give an agent to a team member (boss/admin), so member permissions work.
pub fn own_agent(conn: &Connection, agent: &str, user: &str) -> Result<()> {
    let actor = current_actor(conn)?;
    if !actor.can_approve() {
        bail!("only boss/admin can assign agent ownership");
    }
    let aid = db::agent_id(conn, agent)?;
    let uid: i64 = conn
        .query_row("SELECT id FROM users WHERE name=?1", params![user], |r| {
            r.get(0)
        })
        .with_context(|| format!("no team user named '{user}'"))?;
    conn.execute(
        "UPDATE agents SET owner_user_id=?1 WHERE id=?2",
        params![uid, aid],
    )?;
    audit(
        conn,
        &actor,
        "agent_owner_set",
        serde_json::json!({"agent": agent, "owner": user}),
    )?;
    println!(
        "{} agent '{}' now belongs to {}",
        paint("32", "✓"),
        agent,
        user
    );
    Ok(())
}

pub fn whoami(conn: &Connection) -> Result<()> {
    let actor = current_actor(conn)?;
    println!("{} ({})", actor.name, actor.role);
    if user_count(conn) == 0 {
        println!("Single-boss mode — no team yet. crewdiary team add <name> --role member");
    }
    Ok(())
}
