//! Voice dump: speak it, it lands in the plan.
//!
//! Pipeline: audio file -> local transcriber -> transcript -> brain-dump
//! parser -> plan item + ledger. Transcription is pluggable and local:
//!   1. `crewdiary voice config --transcribe-cmd "mytool {file}"`
//!      (or CREWDIARY_TRANSCRIBE_CMD env) — command prints transcript.
//!   2. Auto-detect whisper / whisper-cpp / vosk-transcriber on PATH.
//!
//! No cloud transcription, ever. Phone flow: record voice note, drop
//! it in a synced folder (iCloud/Drive/Syncthing), and
//! `crewdiary voice watch <folder>` picks it up; processed files move
//! to processed/.

use crate::{db, dump, paint};
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

const AUDIO_EXTS: [&str; 8] = ["m4a", "mp3", "wav", "ogg", "opus", "aac", "flac", "webm"];

fn on_path(bin: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|d| {
                let p = d.join(bin);
                p.is_file()
            })
        })
        .unwrap_or(false)
}

/// Resolve the transcriber command template, if any.
pub fn transcriber(conn: &Connection) -> Option<(String, String)> {
    if let Ok(cmd) = std::env::var("CREWDIARY_TRANSCRIBE_CMD") {
        if !cmd.trim().is_empty() {
            return Some((cmd, "CREWDIARY_TRANSCRIBE_CMD".into()));
        }
    }
    if let Some(cmd) = db::setting(conn, "transcribe_cmd") {
        if !cmd.trim().is_empty() {
            return Some((cmd, "saved config".into()));
        }
    }
    // Known local tools; {file} placeholder, transcript on stdout.
    for (bin, template) in [
        (
            "whisper",
            "whisper {file} --output_format txt --output_dir /tmp --fp16 False",
        ),
        ("whisper-cpp", "whisper-cpp -f {file} -nt"),
        ("vosk-transcriber", "vosk-transcriber -i {file}"),
    ] {
        if on_path(bin) {
            return Some((template.to_string(), format!("detected {bin}")));
        }
    }
    None
}

pub fn status(conn: &Connection) -> Result<()> {
    match transcriber(conn) {
        Some((cmd, src)) => {
            println!("{} transcriber ready ({src}): {cmd}", paint("32", "🎙"));
        }
        None => {
            println!("No local transcriber found (whisper / whisper-cpp / vosk).");
            println!("Set one up (local only, no cloud):");
            println!("  pip install openai-whisper        # or: brew install whisper-cpp");
            println!("  crewdiary voice config --transcribe-cmd \"whisper {{file}} --output_format txt\"");
            println!("Any command that prints the transcript works, e.g. a stub for testing.");
        }
    }
    let (pending, done, failed): (i64, i64, i64) = conn.query_row(
        "SELECT
           COALESCE(SUM(status='pending'),0),
           COALESCE(SUM(status='done'),0),
           COALESCE(SUM(status='failed'),0)
         FROM voice_notes",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    println!("voice notes: {done} done · {pending} pending · {failed} failed");
    println!("Use:  crewdiary dump --voice note.m4a");
    println!("      crewdiary voice watch ~/voice-notes   (phone synced folder)");
    Ok(())
}

pub fn config(conn: &Connection, cmd: Option<String>) -> Result<()> {
    match cmd {
        Some(c) => {
            if !c.contains("{file}") {
                bail!("transcribe command must contain {{file}} placeholder, e.g. \"whisper {{file}} --output_format txt\"");
            }
            db::set_setting(conn, "transcribe_cmd", &c)?;
            println!("{} transcribe command saved: {c}", paint("32", "✓"));
            println!("  It runs locally on your audio. Nothing is uploaded.");
        }
        None => status(conn)?,
    }
    Ok(())
}

/// Split a transcriber template into argv, honouring single/double
/// quotes and backslash escapes so program/model paths containing
/// spaces work (audit L3): `"/opt/my tool/transcribe" {file}`.
/// No shell is involved, so the audio filename can never inject
/// commands; `{file}` is substituted inside its token as one argv.
fn parse_template(template: &str, file: &Path) -> Result<Vec<String>> {
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if in_token {
                    tokens.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            '\'' | '"' => {
                in_token = true;
                let quote = c;
                let mut closed = false;
                while let Some(c) = chars.next() {
                    if c == quote {
                        closed = true;
                        break;
                    }
                    // Inside double quotes, \" and \\ are escapes;
                    // other backslashes (Windows paths) stay literal.
                    if quote == '"' && c == '\\' {
                        match chars.peek() {
                            Some('"') | Some('\\') => {
                                cur.push(chars.next().expect("peeked"));
                                continue;
                            }
                            _ => {}
                        }
                    }
                    cur.push(c);
                }
                if !closed {
                    bail!("transcribe command has an unclosed {quote} quote: {template}");
                }
            }
            '\\' => {
                in_token = true;
                match chars.next() {
                    Some(next) => cur.push(next),
                    None => cur.push('\\'),
                }
            }
            _ => {
                in_token = true;
                cur.push(c);
            }
        }
    }
    if in_token {
        tokens.push(cur);
    }
    let file = file.to_string_lossy();
    Ok(tokens.iter().map(|t| t.replace("{file}", &file)).collect())
}

fn run_transcriber(template: &str, file: &Path) -> Result<String> {
    let parts = parse_template(template, file)?;
    let (prog, args) = parts
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("empty transcribe command"))?;
    let out = std::process::Command::new(prog)
        .args(args)
        .output()
        .with_context(|| format!("running transcriber '{prog}' (is it installed?)"))?;
    if !out.status.success() {
        bail!(
            "transcriber failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        // whisper writes <name>.txt next to output dir; check beside file + /tmp.
        if let Some(stem) = file.file_stem().and_then(|s| s.to_str()) {
            for cand in [
                file.with_file_name(format!("{stem}.txt")),
                PathBuf::from("/tmp").join(format!("{stem}.txt")),
            ] {
                if let Ok(t) = std::fs::read_to_string(&cand) {
                    let t = t.trim().to_string();
                    if !t.is_empty() {
                        return Ok(t);
                    }
                }
            }
        }
        bail!("transcriber produced no transcript");
    }
    Ok(text)
}

/// Transcribe one audio file and capture it into the plan.
pub fn add(conn: &Connection, file: &str) -> Result<()> {
    let path = Path::new(file);
    if !path.is_file() {
        bail!("no audio file at {file}");
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !AUDIO_EXTS.contains(&ext.as_str()) {
        bail!(
            "'{file}' doesn't look like audio (expected {})",
            AUDIO_EXTS.join("/")
        );
    }
    conn.execute(
        "INSERT INTO voice_notes(path,status,created_at) VALUES(?1,'pending',?2)",
        params![file, db::ts(db::now_local())],
    )?;
    let note_id = conn.last_insert_rowid();
    let Some((template, _src)) = transcriber(conn) else {
        conn.execute(
            "UPDATE voice_notes SET status='failed', error='no transcriber configured', processed_at=?1 WHERE id=?2",
            params![db::ts(db::now_local()), note_id],
        )?;
        bail!(
            "no local transcriber configured — voice note saved as pending #{note_id}. \
             Set one up: crewdiary voice status"
        );
    };
    match run_transcriber(&template, path).and_then(|t| {
        let captured = dump::capture(conn, &t, "voice")?;
        Ok((t, captured))
    }) {
        Ok((transcript, captured)) => {
            conn.execute(
                "UPDATE voice_notes SET status='done', transcript=?1, item_id=?2, processed_at=?3 WHERE id=?4",
                params![transcript, captured.id, db::ts(db::now_local()), note_id],
            )?;
            println!(
                "{} heard: \"{}\"",
                paint("32", "🎙"),
                db::clean_line(&transcript)
            );
            println!(
                "{} captured → plan #{} · {}{} · {}",
                paint("32", "🧠"),
                captured.id,
                captured.date,
                captured
                    .time
                    .as_ref()
                    .map(|t| format!(" {t}"))
                    .unwrap_or_default(),
                db::clean_line(&captured.title)
            );
            Ok(())
        }
        Err(e) => {
            conn.execute(
                "UPDATE voice_notes SET status='failed', error=?1, processed_at=?2 WHERE id=?3",
                params![format!("{e:#}"), db::ts(db::now_local()), note_id],
            )?;
            Err(e)
        }
    }
}

fn audio_files(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .and_then(|e| e.to_str())
                            .map(|e| AUDIO_EXTS.contains(&e.to_lowercase().as_str()))
                            .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// Watch a folder (phone voice notes via synced folder). Processed
/// files move to processed/, failures to failed/ — never deleted.
pub fn watch(conn: &Connection, folder: &str, once: bool, interval: u64) -> Result<()> {
    let dir = Path::new(folder);
    if !dir.is_dir() {
        bail!("no folder at {folder} — create it and sync phone voice notes there");
    }
    if transcriber(conn).is_none() {
        bail!("no local transcriber configured — run `crewdiary voice status` first");
    }
    println!("🎙 watching {folder} for voice notes (processed/ + failed/ subfolders)");
    loop {
        let files = audio_files(dir);
        for f in files {
            let name = f
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            match add(conn, &f.to_string_lossy()) {
                Ok(()) => {
                    let dest_dir = dir.join("processed");
                    let _ = std::fs::create_dir_all(&dest_dir);
                    let _ = std::fs::rename(&f, dest_dir.join(&name));
                }
                Err(e) => {
                    eprintln!("voice note {name} failed: {e:#}");
                    let dest_dir = dir.join("failed");
                    let _ = std::fs::create_dir_all(&dest_dir);
                    let _ = std::fs::rename(&f, dest_dir.join(&name));
                }
            }
        }
        if once {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(interval.max(2)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_paths_with_spaces_stay_one_argv() {
        let file = Path::new("/tmp/my notes/note 1.m4a");
        let parts = parse_template(
            "\"/opt/my tool/transcribe\" {file} --model '/models/big model.bin'",
            file,
        )
        .unwrap();
        assert_eq!(
            parts,
            vec![
                "/opt/my tool/transcribe",
                "/tmp/my notes/note 1.m4a",
                "--model",
                "/models/big model.bin"
            ]
        );
        // Escaped spaces and embedded {file} also work.
        let parts = parse_template(r"my\ tool --input={file}", file).unwrap();
        assert_eq!(parts, vec!["my tool", "--input=/tmp/my notes/note 1.m4a"]);
        // Plain templates unchanged; unclosed quote is an error.
        assert_eq!(
            parse_template("whisper {file} --fp16 False", file).unwrap(),
            vec!["whisper", "/tmp/my notes/note 1.m4a", "--fp16", "False"]
        );
        assert!(parse_template("\"unclosed {file}", file).is_err());
    }
}
