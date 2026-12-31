//! Sky Glass dashboard (Mock A, selected 2026-12-25).
//! Single-file, offline, read-only. Sky gradient + orange cloud glow,
//! frosted-glass panels, glass sidebar with live counts (phone: top chips),
//! greeting hero + Day Score card, command pill, decision cards beside
//! "Crew tonight", week strip, pinboard + rhythm (Ledger Pixels + garden).
//! Agent text is untrusted: everything interpolated goes through `esc`.

use crate::brief::Brief;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Stable avatar colour per agent name (atmosphere only, never status).
fn avatar_class(name: &str) -> &'static str {
    const CLASSES: [&str; 5] = ["av-blue", "av-violet", "av-teal", "av-rose", "av-amber"];
    let h: usize = name.bytes().map(|b| b as usize).sum();
    CLASSES[h % CLASSES.len()]
}

/// One consistent inline-SVG icon set: 24 viewBox, 1.8 stroke, round caps.
/// Replaces mixed emoji in navigation/chrome (intentional emoji stay only
/// where they ARE the content: garden blooms, streak flame, all-clear sky).
fn icon(name: &str) -> &'static str {
    match name {
        "home" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M4 11.5 12 4l8 7.5'/><path d='M6.5 10v9h11v-9'/></svg>",
        "inbox" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M4 5h16v11h-5l-1.6 2.4h-2.8L9 16H4z'/><path d='M4 12h5l1.6 2.4h2.8L15 12h5'/></svg>",
        "users" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><circle cx='9' cy='8.5' r='3.2'/><path d='M3.5 19.5c.7-3 2.8-4.5 5.5-4.5s4.8 1.5 5.5 4.5'/><path d='M15.5 5.8a3.2 3.2 0 0 1 0 5.9M17.8 15.3c1.5.7 2.4 2 2.8 4.2'/></svg>",
        "check" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><circle cx='12' cy='12' r='8.5'/><path d='m8.5 12.4 2.4 2.4 4.6-5'/></svg>",
        "calendar" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><rect x='4' y='5.5' width='16' height='14.5' rx='2.5'/><path d='M4 10h16M8.5 3.8v3.4M15.5 3.8v3.4'/></svg>",
        "book" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M6 3.8h12.5v16.4H6z'/><path d='M9.5 8h6M9.5 11.5h6'/></svg>",
        "pin" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M12 21s-6.5-5.3-6.5-10.4a6.5 6.5 0 0 1 13 0C18.5 15.7 12 21 12 21z'/><circle cx='12' cy='10.5' r='2.3'/></svg>",
        "chart" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M4.5 4v15.5h15'/><path d='M8.5 15.5v-4M12.5 15.5v-7M16.5 15.5v-2.5'/></svg>",
        "spark" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M12 3.5 13.8 10 20.5 12l-6.7 2L12 20.5 10.2 14 3.5 12l6.7-2z'/></svg>",
        "moon" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M20 14.8A8.2 8.2 0 1 1 9.2 4a6.6 6.6 0 0 0 10.8 10.8z'/></svg>",
        "arrow" => "<svg class='ic' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M12 19V5M6 11l6-6 6 6'/></svg>",
        _ => "",
    }
}

/// Thousands separators for every displayed count (tabular figures in CSS).
fn num(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

fn initial(name: &str) -> String {
    esc(&name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string())
}

pub fn render(b: &Brief) -> String {
    // ---- Decisions needing your call ----
    let mut decisions = String::new();
    if b.waiting.is_empty() {
        decisions.push_str(
            "<div class=\"clear\"><span class=\"big\">🌤️</span>\
             <strong>All clear.</strong> Your crew is unblocked — nothing needs you right now.</div>",
        );
    } else {
        for d in &b.waiting {
            let pill = match d.urgency.as_str() {
                "high" => "<span class=\"pill pill-red\">● Needs you</span>",
                "low" => "<span class=\"pill pill-dim\">Low urgency</span>",
                _ => "<span class=\"pill pill-amber\">Needs you · Today</span>",
            };
            let opts = if d.options.is_empty() {
                String::new()
            } else {
                format!(
                    "<div class=\"opts\">{}</div>",
                    esc(&d.options.join("  ·  "))
                )
            };
            decisions.push_str(&format!(
                "<article class=\"dcard\">
                   <div class=\"row\"><span class=\"avatar {av}\">{init}</span>
                     <strong class=\"aname\">{agent}</strong>{pill}</div>
                   <div class=\"dtitle\">{title}</div>
                   <p class=\"muted clamp\">{context}</p>{opts}
                   <div class=\"row foot\"><span class=\"muted\">#{id} · waiting {waiting}</span></div>
                   <code>crewdiary decide {id} approve</code>
                 </article>",
                av = avatar_class(&d.agent),
                init = initial(&d.agent),
                agent = esc(&d.agent),
                pill = pill,
                title = esc(&d.title),
                context = esc(&d.context),
                opts = opts,
                id = d.id,
                waiting = esc(&d.waiting),
            ));
        }
    }

    // ---- Boss view: every agent's brief in one place ----
    let mut crew_tonight = String::new();
    if !b.boss.is_empty() {
        for row in &b.boss {
            let (label, pc) = if row.doing.is_some() {
                ("Working".to_string(), "pill-green")
            } else if row.blocked > 0 {
                (format!("⛔ {} blocked", row.blocked), "pill-red")
            } else if row.waiting_on_you > 0 {
                (
                    format!("⏳ {} waiting on you", row.waiting_on_you),
                    "pill-amber",
                )
            } else {
                ("Resting".to_string(), "pill-dim")
            };
            let detail = row
                .doing
                .clone()
                .or_else(|| row.next_task.clone().map(|t| format!("next: {t}")))
                .or_else(|| row.last_summary.clone())
                .unwrap_or_else(|| "no work logged yet".into());
            crew_tonight.push_str(&format!(
                "<div class=\"crewrow\">\
                   <span class=\"avatar {av}\">{init}</span>\
                   <div class=\"grow\"><strong>{agent}</strong>\
                     <div class=\"muted clamp1\">{detail}</div>\
                     <div class=\"muted\">did {did} today · {open} open task(s) · {autonomy}</div></div>\
                   <span class=\"pill {pc}\">{label}</span>\
                 </div>",
                av = avatar_class(&row.agent),
                init = initial(&row.agent),
                agent = esc(&row.agent),
                detail = esc(&detail),
                did = row.did_today,
                open = row.open_tasks,
                autonomy = esc(&row.autonomy),
                pc = pc,
                label = esc(&label),
            ));
        }
    } else if !b.running.is_empty() {
        for r in &b.running {
            crew_tonight.push_str(&format!(
                "<div class=\"crewrow\">
                   <span class=\"avatar {av}\">{init}</span>
                   <div class=\"grow\"><strong>{agent}</strong>
                     <div class=\"muted clamp1\">{title}</div>
                     <div class=\"bar\"><div class=\"fill{warn}\" style=\"width:{w}%\"></div></div></div>
                   <span class=\"pill {pc}\">{label}</span>
                 </div>",
                av = avatar_class(&r.agent),
                init = initial(&r.agent),
                agent = esc(&r.agent),
                title = esc(&r.title),
                warn = if r.stale { " warn" } else { "" },
                w = if r.stale { 92 } else { 62 },
                pc = if r.stale { "pill-red" } else { "pill-green" },
                label = if r.stale {
                    format!("⚠ stale · {}", esc(&r.elapsed))
                } else {
                    format!("Working · {}", esc(&r.elapsed))
                },
            ));
        }
    } else if !b.crew.is_empty() {
        for c in &b.crew {
            crew_tonight.push_str(&format!(
                "<div class=\"crewrow\">
                   <span class=\"avatar {av}\">{init}</span>
                   <div class=\"grow\"><strong>{agent}</strong>
                     <div class=\"muted\">{runs} runs · {pct}% success</div>
                     <div class=\"bar\"><div class=\"fill\" style=\"width:{pct}%\"></div></div></div>
                   <span class=\"pill pill-dim\">Resting</span>
                 </div>",
                av = avatar_class(&c.agent),
                init = initial(&c.agent),
                agent = esc(&c.agent),
                runs = c.runs,
                pct = c.success_pct,
            ));
        }
    } else {
        crew_tonight.push_str(
            "<p class=\"empty\">No crew yet — <code class=\"inline\">crewdiary agent add muse</code></p>",
        );
    }

    // ---- Sidebar crew status ----
    let mut crew_status = String::new();
    for c in &b.crew {
        let working = b.running.iter().any(|r| r.agent == c.agent);
        crew_status.push_str(&format!(
            "<div class=\"statusrow\"><span class=\"avatar sm {av}\">{init}</span>
               <span class=\"grow\">{agent}</span>
               <span class=\"sdot{on}\"></span><span class=\"muted\">{label}</span></div>",
            av = avatar_class(&c.agent),
            init = initial(&c.agent),
            agent = esc(&c.agent),
            on = if working { " on" } else { "" },
            label = if working { "Working" } else { "Resting" },
        ));
    }
    if crew_status.is_empty() {
        crew_status.push_str("<p class=\"muted small\">No agents yet.</p>");
    }

    // ---- Today ----
    let mut today = String::new();
    if b.today.is_empty() {
        today.push_str(
            "<p class=\"empty\">Nothing planned yet — <code class=\"inline\">crewdiary dump \"...\"</code> captures it in plain words.</p>",
        );
    } else {
        for p in &b.today {
            today.push_str(&format!(
                "<div class=\"row item{done}\"><span class=\"time\">{time}</span>
                   <span class=\"grow\">{title}</span><span class=\"chip\">{who}</span></div>",
                done = if p.done { " done" } else { "" },
                time = esc(p.time.as_deref().unwrap_or("--:--")),
                title = esc(&p.title),
                who = esc(&p.who),
            ));
        }
    }
    let plan_done = b.today.iter().filter(|p| p.done).count();
    let plan_total = b.today.len();

    // ---- Week strip ----
    let mut week = String::new();
    for d in &b.week {
        let note = if d.is_today {
            format!("Today · {}%", b.score)
        } else if d.events > 0 {
            format!("● {} events", d.events)
        } else {
            "○ Open".to_string()
        };
        week.push_str(&format!(
            "<div class=\"day{today}\"><span>{label}</span><b>{day}</b>
               <small class=\"{cls}\">{note}</small></div>",
            today = if d.is_today { " today" } else { "" },
            label = esc(&d.label),
            day = esc(&d.day),
            cls = if d.is_today { "amber" } else { "muted" },
            note = esc(&note),
        ));
    }

    // ---- Pinboard ----
    let mut pins = String::new();
    for (i, p) in b.pins.iter().take(6).enumerate() {
        pins.push_str(&format!(
            "<div class=\"pin c{}\"><span class=\"tape\"></span>{}</div>",
            i % 4,
            esc(p)
        ));
    }
    if pins.is_empty() {
        pins.push_str(
            "<p class=\"empty\">No pins yet — <code class=\"inline\">crewdiary dump \"...\"</code> pins a thought here.</p>",
        );
    }

    // ---- Rhythm: Ledger Pixels + Decision garden ----
    let mut pixels = String::new();
    for v in &b.heatmap {
        pixels.push_str(&format!("<i class=\"px p{}\"></i>", v.clamp(&0, &4)));
    }
    let blooms = "🌸".repeat((b.blooms.max(0) as usize).min(24));
    let blooms = if blooms.is_empty() {
        "<span class=\"muted\">Your first decision plants the first flower.</span>".to_string()
    } else {
        blooms
    };

    // ---- Budgets ----
    let mut budgets = String::new();
    for w in &b.budgets {
        let pct = match w.cap_tokens {
            Some(cap) if cap > 0 => ((w.used_tokens as f64 / cap as f64) * 100.0).min(100.0),
            _ => 0.0,
        };
        let cap_label = match w.cap_tokens {
            Some(cap) => format!("{} / {} tokens", num(w.used_tokens), num(cap)),
            None => format!("{} tokens · no cap", num(w.used_tokens)),
        };
        budgets.push_str(&format!(
            "<div class=\"budget\"><div class=\"row\">
               <span class=\"avatar sm {av}\">{init}</span><strong>{agent}</strong>
               <span class=\"chip\">{autonomy}</span>
               <span class=\"muted grow right\">{cap} · ${money:.2} today</span></div>
             <div class=\"bar\"><div class=\"fill{warn}\" style=\"width:{pct:.0}%\"></div></div></div>",
            av = avatar_class(&w.agent),
            init = initial(&w.agent),
            agent = esc(&w.agent),
            autonomy = esc(&w.autonomy),
            cap = esc(&cap_label),
            money = w.used_money,
            warn = if w.warn { " warn" } else { "" },
            pct = pct,
        ));
    }
    if budgets.is_empty() {
        budgets.push_str("<p class=\"empty\">No agents yet.</p>");
    }

    let ring = 2.0 * std::f64::consts::PI * 52.0;
    let ring_off = ring * (1.0 - b.score.clamp(0, 100) as f64 / 100.0);
    let score_word = match b.score {
        80..=100 => "Steady & kind",
        50..=79 => "Finding its rhythm",
        25..=49 => "A few calls left",
        _ => "Gently does it",
    };
    let y = &b.yesterday;

    format!(
        r##"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Crewdiary — Morning Brief</title>
<style>
  /* ===== Sky Glass design tokens (final overhaul 2026-12-25) =====
     Type scale: 11 / 12.5 / 13.5 / 15 / 17 / 20 / 25 / 36 / 52
     Spacing: 4pt base — 4 8 12 16 20 24 32. Radius: 12 16 20 24 pill.
     Colour = meaning only: amber waiting, red urgent/stale, green healthy. */
  :root{{--ink:#fff;--dim:rgba(255,255,255,.88);--faint:rgba(255,255,255,.70);
        --glass:rgba(255,255,255,.14);--glass2:rgba(255,255,255,.22);
        --stroke:rgba(255,255,255,.30);--amber:#ffb454;--amber-ink:#ffe7c7;
        --red:#ff9a8a;--red-ink:#ffe0da;--green:#7be3a8;--green-ink:#dcffea;
        --shadow:0 22px 50px rgba(3,26,64,.34);--shadow-sm:0 12px 28px rgba(3,26,64,.24);
        --r-panel:24px;--r-card:20px;--r-inner:16px;--r-chip:12px;
        --ease:cubic-bezier(.22,.8,.32,1)}}
  *{{box-sizing:border-box}}
  html{{scroll-behavior:smooth}}
  body{{margin:0;color:var(--ink);min-height:100vh;
       font:400 15px/1.55 -apple-system,BlinkMacSystemFont,"SF Pro Text","Segoe UI",Roboto,"Helvetica Neue",Arial,sans-serif;
       -webkit-font-smoothing:antialiased;text-rendering:optimizeLegibility;
       font-variant-numeric:tabular-nums;
       background:
         radial-gradient(720px 460px at 92% 18%,rgba(255,166,88,.95),rgba(255,122,54,.55) 42%,transparent 68%),
         radial-gradient(520px 360px at 80% 34%,rgba(255,196,128,.85),rgba(255,150,80,.35) 50%,transparent 72%),
         radial-gradient(900px 600px at 55% 110%,rgba(64,156,255,.45),transparent 65%),
         linear-gradient(160deg,#06265e 0%,#0b3d91 30%,#1468c9 58%,#2f9be8 82%,#79c4f2 100%);
       background-attachment:fixed}}
  body.night{{background:
         radial-gradient(720px 460px at 92% 18%,rgba(150,110,230,.45),transparent 65%),
         radial-gradient(520px 360px at 80% 34%,rgba(255,150,80,.30),transparent 70%),
         linear-gradient(160deg,#030a26 0%,#081c4d 42%,#0f3577 78%,#17579f 100%)}}
  ::selection{{background:rgba(255,180,84,.55);color:#fff}}
  :focus-visible{{outline:2px solid var(--amber);outline-offset:3px;border-radius:8px}}
  .ic{{width:18px;height:18px;flex:none;vertical-align:-3px}}
  .aname{{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:100%}}
  .shell{{display:grid;grid-template-columns:252px minmax(0,1fr);gap:24px;
          max-width:1440px;margin:0 auto;padding:24px}}
  .glass{{background:var(--glass);border:1px solid var(--stroke);border-radius:var(--r-panel);
          backdrop-filter:blur(20px) saturate(1.45);-webkit-backdrop-filter:blur(20px) saturate(1.45);
          box-shadow:var(--shadow)}}
  /* ---------- sidebar ---------- */
  aside{{padding:24px 16px;height:fit-content;position:sticky;top:24px;
         background:linear-gradient(180deg,rgba(6,32,84,.58),rgba(8,44,110,.40))}}
  .brand{{display:flex;align-items:center;gap:10px;font-size:21px;font-weight:750;letter-spacing:-.015em;padding:0 8px;line-height:1.2}}
  .brand .mark{{width:30px;height:30px;border-radius:50%;flex:none;
       background:radial-gradient(circle at 32% 30%,#ffe3b3,#ff9a4d 45%,#2f9be8 78%,#0b3d91);
       box-shadow:0 6px 18px rgba(255,150,70,.5)}}
  .tagline{{font-size:10.5px;font-weight:600;letter-spacing:.15em;text-transform:uppercase;color:var(--faint);padding:8px 8px 20px;line-height:1.5}}
  nav{{display:flex;flex-direction:column;gap:2px}}
  nav a{{display:flex;align-items:center;gap:11px;color:var(--dim);text-decoration:none;
         padding:9px 12px;border-radius:13px;font-size:14.5px;line-height:1.35;
         transition:background .18s var(--ease),color .18s var(--ease)}}
  nav a .ic{{opacity:.85}}
  nav a.active{{background:var(--glass2);color:var(--ink);font-weight:650;
                box-shadow:inset 0 1px 0 rgba(255,255,255,.35)}}
  nav a.active .ic{{opacity:1}}
  nav a:hover{{background:rgba(255,255,255,.13);color:var(--ink)}}
  nav .count{{margin-left:auto;font-size:12px;font-weight:650;background:rgba(255,255,255,.18);
              padding:1px 8px;border-radius:999px;min-width:24px;text-align:center}}
  nav .count.hot{{background:rgba(255,150,60,.50);color:#fff3e2}}
  .sidecard{{margin-top:20px;background:rgba(255,255,255,.09);border:1px solid var(--stroke);
             border-radius:18px;padding:16px}}
  .sidecard h3{{margin:0 0 8px;font-size:11px;font-weight:700;letter-spacing:.16em;text-transform:uppercase;color:var(--faint)}}
  .statusrow{{display:flex;align-items:center;gap:9px;padding:6px 0;font-size:14px}}
  .sdot{{width:8px;height:8px;border-radius:50%;background:rgba(255,255,255,.38);flex:none;margin-left:auto}}
  .sdot.on{{background:var(--green);box-shadow:0 0 9px var(--green)}}
  .quote{{margin-top:16px;font-size:13.5px;color:var(--dim);line-height:1.55;padding:0 4px}}
  .whoami{{display:flex;align-items:center;gap:10px;margin-top:20px;padding-top:16px;
           border-top:1px solid rgba(255,255,255,.18)}}
  .whoami small{{display:block;color:var(--faint);font-size:12.5px;margin-top:1px}}
  /* ---------- main / hero ---------- */
  main{{min-width:0;padding:4px 0 8px}}
  .topbar{{display:flex;align-items:center;gap:12px;color:var(--dim);font-size:13.5px;flex-wrap:wrap}}
  .winddown{{display:inline-flex;align-items:center;gap:7px;border:1px solid var(--stroke);
             border-radius:999px;padding:4px 12px;background:rgba(255,255,255,.10);font-weight:600}}
  .winddown .ic{{width:14px;height:14px}}
  .toggle{{margin-left:auto;display:inline-flex;align-items:center;gap:7px;background:var(--glass);
           border:1px solid var(--stroke);color:var(--ink);border-radius:999px;padding:7px 14px;
           cursor:pointer;font:600 13px/1 inherit;transition:background .18s var(--ease)}}
  .toggle .ic{{width:15px;height:15px}}
  .toggle:hover{{background:var(--glass2)}}
  .toggle:active{{transform:translateY(1px)}}
  .hero{{display:grid;grid-template-columns:minmax(0,1fr) 348px;gap:24px;align-items:center;margin-top:16px}}
  h1{{font-size:52px;font-weight:720;letter-spacing:-.028em;line-height:1.06;margin:0;
      text-shadow:0 3px 30px rgba(3,26,64,.4);text-wrap:balance}}
  .affirm{{color:#ffdfae;font-style:italic;font-size:16.5px;line-height:1.45;margin:12px 0 4px}}
  .sub{{color:var(--dim);margin:4px 0 0;font-size:16px;line-height:1.55;max-width:52ch;text-wrap:pretty}}
  .scorecard{{display:flex;gap:20px;align-items:center;padding:22px 24px}}
  .ringwrap{{position:relative;width:124px;height:124px;flex:none}}
  .ringwrap svg{{transform:rotate(-90deg);display:block}}
  .ringwrap .pct{{position:absolute;inset:0;display:grid;place-items:center;padding-bottom:16px;
                  font-size:31px;font-weight:800;letter-spacing:-.02em}}
  .ringwrap .lbl{{position:absolute;left:0;right:0;bottom:22px;text-align:center;
                  font-size:11px;font-weight:600;letter-spacing:.04em;color:var(--dim)}}
  .scorecard h3{{margin:0 0 6px;font-size:16px;letter-spacing:-.01em}}
  .scorecard p{{margin:3px 0;color:var(--dim);font-size:13.5px;line-height:1.5}}
  .command{{display:flex;align-items:center;gap:12px;margin-top:24px;padding:10px 10px 10px 20px;
            border-radius:var(--r-card);background:rgba(255,255,255,.17);border:1px solid var(--stroke);
            backdrop-filter:blur(16px);-webkit-backdrop-filter:blur(16px);
            box-shadow:0 16px 38px rgba(3,26,64,.28)}}
  .cmdic{{display:grid;place-items:center;color:#ffdfae}}
  .command .prompt{{flex:1;color:var(--dim);min-width:0;line-height:1.5;overflow-wrap:anywhere}}
  .command .prompt code{{color:var(--ink)}}
  .kbd{{font-size:12px;font-weight:600;border:1px solid var(--stroke);border-radius:9px;
        padding:5px 10px;color:var(--dim);white-space:nowrap;background:rgba(255,255,255,.07)}}
  .go{{width:40px;height:40px;border-radius:50%;flex:none;display:grid;place-items:center;
       color:#fff;background:linear-gradient(140deg,#b18cff,#5f8dff);
       box-shadow:0 8px 20px rgba(95,141,255,.55)}}
  .go .ic{{width:19px;height:19px}}
  .tryline{{color:var(--dim);font-size:13.5px;margin:10px 4px 0}}
  .numbers{{display:flex;gap:10px;flex-wrap:wrap;margin:16px 0 0}}
  .numbers .n{{background:var(--glass);border:1px solid var(--stroke);border-radius:var(--r-inner);
               padding:10px 18px;text-align:center;min-width:112px;
               backdrop-filter:blur(14px);-webkit-backdrop-filter:blur(14px)}}
  .numbers .n b{{display:block;font-size:20px;font-weight:750;letter-spacing:-.015em;line-height:1.25}}
  .numbers .n span{{font-size:11px;font-weight:600;text-transform:uppercase;letter-spacing:.08em;color:var(--dim)}}
  /* ---------- panels & components ---------- */
  .panel{{padding:24px;margin-top:20px;scroll-margin-top:24px}}
  .panelhead{{display:flex;align-items:baseline;gap:12px;flex-wrap:wrap;margin-bottom:4px}}
  .panelhead h2{{margin:0;font-size:20px;font-weight:700;letter-spacing:-.015em;line-height:1.3}}
  .panelhead .sub2{{color:var(--dim);font-size:13.5px}}
  .split{{display:grid;grid-template-columns:minmax(0,1fr) 364px;gap:20px;align-items:start}}
  .split2{{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:20px;align-items:start}}
  .dcards{{display:grid;grid-template-columns:repeat(auto-fit,minmax(238px,1fr));gap:14px;margin-top:16px}}
  .dcard{{display:flex;flex-direction:column;background:rgba(255,255,255,.15);
          border:1px solid var(--stroke);border-radius:var(--r-card);padding:18px;
          box-shadow:inset 0 1px 0 rgba(255,255,255,.30),var(--shadow-sm);
          transition:transform .18s var(--ease),background .18s var(--ease)}}
  .dcard:hover{{transform:translateY(-2px);background:rgba(255,255,255,.22)}}
  .dcard code{{margin-top:auto}}
  .dtitle{{font-size:17px;font-weight:680;line-height:1.38;letter-spacing:-.008em;margin:12px 0 6px;overflow-wrap:anywhere}}
  .clamp{{display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden;margin:0;line-height:1.55}}
  .clamp1{{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}
  .opts{{margin-top:10px;color:#ffdfae;font-weight:650;overflow-wrap:anywhere}}
  .foot{{margin:14px 0 12px;font-size:13px}}
  .avatar{{width:34px;height:34px;border-radius:11px;flex:none;display:grid;place-items:center;
           font-weight:800;font-size:15px;color:#fff;box-shadow:0 6px 16px rgba(3,26,64,.35)}}
  .avatar.sm{{width:26px;height:26px;border-radius:8px;font-size:13px}}
  .av-blue{{background:linear-gradient(140deg,#4da3ff,#1663d9)}}
  .av-violet{{background:linear-gradient(140deg,#b18cff,#6d3df0)}}
  .av-teal{{background:linear-gradient(140deg,#2fd4b5,#0a8f74)}}
  .av-rose{{background:linear-gradient(140deg,#ff9fb6,#e0527a)}}
  .av-amber{{background:linear-gradient(140deg,#ffc46b,#e07f1f)}}
  .pill{{margin-left:auto;font-size:11.5px;font-weight:700;letter-spacing:.01em;
         padding:4px 11px;border-radius:999px;white-space:nowrap;line-height:1.35}}
  .pill-amber{{background:rgba(255,160,50,.38);color:var(--amber-ink)}}
  .pill-red{{background:rgba(255,110,90,.40);color:var(--red-ink)}}
  .pill-green{{background:rgba(80,220,150,.34);color:var(--green-ink)}}
  .pill-dim{{background:rgba(255,255,255,.18);color:var(--dim)}}
  .crewrow{{display:flex;gap:12px;align-items:flex-start;padding:14px 0;border-bottom:1px solid rgba(255,255,255,.14)}}
  .crewrow:first-of-type{{padding-top:10px}}
  .crewrow:last-child{{border-bottom:0;padding-bottom:2px}}
  .bar{{height:7px;background:rgba(255,255,255,.20);border-radius:999px;overflow:hidden;margin-top:9px}}
  .fill{{height:100%;background:linear-gradient(90deg,#7be3a8,#b8f2cd);border-radius:999px}}
  .fill.warn{{background:linear-gradient(90deg,#ffb454,#ffd9a0)}}
  .row{{display:flex;align-items:center;gap:10px}}
  .grow{{flex:1;min-width:0}} .right{{text-align:right}}
  .muted{{color:var(--dim)}} .small{{font-size:13px}}
  .amber{{color:#ffdfae;font-weight:700}}
  .empty{{color:var(--dim);background:rgba(255,255,255,.09);border:1px dashed var(--stroke);
          border-radius:var(--r-inner);padding:16px 18px;margin:16px 0 0;line-height:1.6}}
  .clear{{text-align:center;padding:32px 18px;font-size:16.5px;margin-top:16px;line-height:1.6;
          background:rgba(255,255,255,.13);border:1px solid var(--stroke);border-radius:var(--r-card)}}
  .clear .big{{font-size:36px;display:block;margin-bottom:8px;line-height:1.2}}
  code{{display:block;background:rgba(4,30,72,.55);border:1px solid rgba(255,255,255,.18);
        border-radius:var(--r-chip);padding:9px 12px;
        font:12.5px/1.5 ui-monospace,"SF Mono",SFMono-Regular,Menlo,Consolas,monospace;
        color:#dcefff;overflow-x:auto;white-space:nowrap}}
  code.inline{{display:inline;padding:2px 8px;white-space:normal;overflow-wrap:anywhere}}
  .chip{{font-size:12px;font-weight:600;background:rgba(255,255,255,.16);border:1px solid var(--stroke);
         padding:2px 10px;border-radius:999px;color:var(--dim);white-space:nowrap;line-height:1.45}}
  .item{{padding:12px 2px;border-bottom:1px solid rgba(255,255,255,.14)}}
  .item:last-child{{border-bottom:0;padding-bottom:2px}}
  .item.done{{opacity:.55}}
  .item.done .grow{{text-decoration:line-through}}
  .item .grow{{overflow-wrap:anywhere}}
  .time{{color:var(--dim);font-weight:600;width:54px;flex:none}}
  .week{{display:grid;grid-template-columns:repeat(7,1fr);gap:10px;margin-top:16px}}
  .day{{display:flex;flex-direction:column;background:rgba(255,255,255,.12);
        border:1px solid var(--stroke);border-radius:17px;padding:14px;min-height:96px}}
  .day span{{font-size:12.5px;font-weight:600;color:var(--dim)}}
  .day b{{font-size:21px;font-weight:750;letter-spacing:-.015em;line-height:1.3}}
  .day small{{margin-top:auto;padding-top:14px;font-size:12.5px;line-height:1.4}}
  .day.today{{background:rgba(255,255,255,.24);outline:2px solid rgba(255,190,110,.9);outline-offset:-2px;
              box-shadow:var(--shadow-sm)}}
  .pins{{display:grid;grid-template-columns:repeat(auto-fill,minmax(168px,1fr));gap:16px;margin-top:20px}}
  .pin{{position:relative;border-radius:5px 5px 16px 16px;padding:24px 16px 16px;color:#3a2c12;
        font-weight:620;line-height:1.5;overflow-wrap:anywhere;
        box-shadow:0 14px 26px rgba(3,26,64,.32);transform:rotate(-1.3deg);
        transition:transform .18s var(--ease)}}
  .pin:hover{{transform:rotate(0) translateY(-2px)}}
  .pin .tape{{position:absolute;top:-9px;left:50%;transform:translateX(-50%) rotate(-2deg);
              width:64px;height:18px;background:rgba(255,244,200,.78);border-radius:3px;
              box-shadow:0 2px 6px rgba(3,26,64,.2)}}
  .pin.c0{{background:linear-gradient(180deg,#ffedb0,#ffd970)}}
  .pin.c1{{background:linear-gradient(180deg,#ffd3de,#ff9fb6);transform:rotate(1.2deg)}}
  .pin.c2{{background:linear-gradient(180deg,#c2f5d4,#7be3a8)}}
  .pin.c3{{background:linear-gradient(180deg,#cfeaff,#8ec9f5);transform:rotate(-.6deg)}}
  .pixels{{display:grid;grid-template-columns:repeat(28,1fr);gap:4px;margin-top:16px}}
  .px{{aspect-ratio:1;border-radius:3px;background:rgba(255,255,255,.16)}}
  .px.p1{{background:rgba(140,200,255,.58)}} .px.p2{{background:rgba(80,160,255,.78)}}
  .px.p3{{background:rgba(50,125,240,.92)}} .px.p4{{background:#ffb454;box-shadow:0 0 7px rgba(255,180,84,.85)}}
  .legend{{display:flex;align-items:center;gap:6px;color:var(--dim);font-size:12.5px;margin-top:12px;flex-wrap:wrap}}
  .legend .px{{width:12px;height:12px}}
  .legend .sp{{flex:1}}
  .garden{{font-size:21px;letter-spacing:4px;line-height:1.6;margin-top:16px;overflow-wrap:anywhere;
           border-top:1px solid rgba(255,255,255,.16);padding-top:14px}}
  .garden .small{{letter-spacing:0;margin-top:6px}}
  .stats{{display:grid;grid-template-columns:repeat(auto-fit,minmax(104px,1fr));gap:10px;margin-top:16px}}
  .stat{{background:rgba(255,255,255,.12);border:1px solid var(--stroke);border-radius:17px;
         padding:16px 8px;text-align:center}}
  .stat b{{display:block;font-size:25px;font-weight:750;letter-spacing:-.02em;line-height:1.25;overflow-wrap:anywhere}}
  .stat span{{color:var(--dim);font-size:11.5px;font-weight:600;text-transform:uppercase;letter-spacing:.07em}}
  .budget{{margin-top:16px}}
  .budget .row{{flex-wrap:wrap}}
  .budget .right{{min-width:180px}}
  footer{{margin:28px 4px 8px;color:var(--dim);font-size:13px;line-height:1.65}}
  /* ---------- responsive: desktop → tablet → phone ---------- */
  @media (max-width:1180px){{
    .hero{{grid-template-columns:minmax(0,1fr) 320px}}
    .split{{grid-template-columns:minmax(0,1fr) 320px}}
  }}
  @media (max-width:1020px){{
    .hero{{grid-template-columns:1fr}} .split,.split2{{grid-template-columns:1fr}}
    .scorecard{{max-width:460px}}
  }}
  @media (max-width:760px){{
    .shell{{grid-template-columns:1fr;padding:14px;gap:14px}}
    aside{{position:static;padding:18px 14px}}
    nav{{flex-direction:row;flex-wrap:wrap;gap:6px;margin-top:4px}}
    nav a{{padding:7px 12px;border:1px solid var(--stroke);border-radius:999px;font-size:13.5px}}
    nav a .ic{{width:16px;height:16px}}
    nav .count{{margin-left:4px}}
    .sidecard,.quote,.whoami{{display:none}}
    .tagline{{padding-bottom:12px}}
    h1{{font-size:36px}} .panel{{padding:18px;margin-top:14px}}
    .hero{{gap:16px}} .scorecard{{padding:18px;gap:16px}}
    .week{{grid-template-columns:repeat(4,1fr)}}
    .pixels{{grid-template-columns:repeat(14,1fr)}}
    .kbd{{display:none}}
    .numbers .n{{flex:1 1 40%}}
    .budget .right{{text-align:left;min-width:0;flex-basis:100%}}
  }}
  @media (max-width:430px){{
    .week{{grid-template-columns:repeat(2,1fr)}}
    .day{{min-height:84px}}
    .stats{{grid-template-columns:repeat(3,1fr)}}
    .command{{padding-left:16px}}
    .tryline{{display:none}}
  }}
  @media (prefers-reduced-motion:reduce){{
    html{{scroll-behavior:auto}}
    *,*::before,*::after{{transition:none!important;animation:none!important}}
    .pin,.pin.c1,.pin.c3{{transform:none}}
  }}
</style></head><body>
<div class="shell">
<aside class="glass">
  <div class="brand"><span class="mark"></span>Crewdiary</div>
  <div class="tagline">A calm planner for you + your AI crew</div>
  <nav>
    <a class="active" href="#waiting">{ic_home} Dashboard</a>
    <a href="#waiting">{ic_inbox} Inbox <span class="count{hot}">{waiting_count}</span></a>
    <a href="#crew">{ic_users} My Agents <span class="count">{crew_count}</span></a>
    <a href="#waiting">{ic_check} Decisions <span class="count{hot}">{waiting_count}</span></a>
    <a href="#today">{ic_cal} Schedule <span class="count">{today_count}</span></a>
    <a href="#yesterday">{ic_book} Diary</a>
    <a href="#pins">{ic_pin} Pinboard</a>
    <a href="#rhythm">{ic_chart} Insights</a>
  </nav>
  <div class="sidecard"><h3>Crew status</h3>{crew_status}</div>
  <div class="quote">“Small steps, held kindly, still move the whole crew forward.”</div>
  <div class="whoami"><span class="avatar av-violet">Y</span>
    <div><strong>You</strong><small>Human · Crew lead</small></div></div>
</aside>

<main>
  <div class="topbar"><span>{date}</span>
    <span class="winddown">{ic_spark} {phase}</span>
    <button class="toggle" onclick="document.body.classList.toggle('night')" title="Night sky" aria-label="Toggle night sky">{ic_moon} Night</button></div>

  <div class="hero">
    <div>
      <h1>{greeting}.</h1>
      <p class="affirm">“{affirmation}”</p>
      <p class="sub">You've done enough for today — let your crew carry the rest, and rest well.</p>
    </div>
    <div class="glass scorecard">
      <div class="ringwrap"><svg width="124" height="124" viewBox="0 0 124 124">
        <circle cx="62" cy="62" r="52" fill="none" stroke="rgba(255,255,255,.28)" stroke-width="11"/>
        <circle cx="62" cy="62" r="52" fill="none" stroke="#ffb454" stroke-width="11" stroke-linecap="round"
          stroke-dasharray="{ring:.1}" stroke-dashoffset="{ring_off:.1}"/></svg>
        <div class="pct">{score}%</div><div class="lbl">Day score</div></div>
      <div><h3>{score_word}</h3>
        <p>{plan_done} of {plan_total} plan items closed</p>
        <p>🔥 {streak} day streak</p>
        <p>{waiting_count} decision(s) waiting on you</p></div>
    </div>
  </div>

  <div class="command"><span class="cmdic">{ic_spark}</span>
    <div class="prompt">Clear your head — type it like you'd say it<br>
      <code class="inline">crewdiary dump "movie night saturday 8pm"</code></div>
    <span class="kbd">⌘ K</span><span class="kbd">↩ to capture</span><div class="go" aria-hidden="true">{ic_arrow}</div></div>
  <p class="tryline">Try: “call studio tomorrow 18:30” or “remind the crew about the pricing page” →</p>

  <div class="numbers">
    <div class="n"><b>{total_runs}</b><span>crew runs</span></div>
    <div class="n"><b>{total_decisions}</b><span>decisions made</span></div>
    <div class="n"><b>{journal_days}</b><span>journal days</span></div>
    <div class="n"><b>{streak}</b><span>day streak</span></div>
  </div>

  <div class="split">
    <section class="glass panel" id="waiting">
      <div class="panelhead"><h2>Decisions needing your call</h2>
        <span class="sub2">Your crew paused for a moment of human judgment</span></div>
      <div class="dcards">{decisions}</div>
    </section>
    <section class="glass panel" id="crew">
      <div class="panelhead"><h2>Boss view — your crew</h2>
        <span class="sub2">Live quietly in the background</span></div>
      {crew_tonight}
    </section>
  </div>

  <section class="glass panel" id="week">
    <div class="panelhead"><h2>This week</h2><span class="sub2">{date}</span></div>
    <div class="week">{week}</div>
  </section>

  <div class="split2">
    <section class="glass panel" id="pins">
      <div class="panelhead"><h2>Pinboard</h2><span class="sub2">Notes to hold lightly</span></div>
      <div class="pins">{pins}</div>
    </section>
    <section class="glass panel" id="rhythm">
      <div class="panelhead"><h2>Your rhythm</h2>
        <span class="sub2">Pixel diary · Last 12 weeks</span></div>
      <div class="pixels">{pixels}</div>
      <div class="legend">Less <i class="px"></i><i class="px p1"></i><i class="px p2"></i><i class="px p3"></i><i class="px p4"></i> More
        <span class="sp"></span><span>🔥 {streak} day streak</span></div>
      <div class="garden">{blooms}<div class="muted small">Small blooms, tended daily — a flower for every call you made.</div></div>
    </section>
  </div>

  <div class="split2">
    <section class="glass panel" id="today">
      <div class="panelhead"><h2>Today</h2><span class="sub2">{today_count} planned</span></div>
      {today}
    </section>
    <section class="glass panel" id="yesterday">
      <div class="panelhead"><h2>Yesterday</h2><span class="sub2">Journal: {journal}</span></div>
      <div class="stats">
        <div class="stat"><b>{done}</b><span>done</span></div>
        <div class="stat"><b>{failed}</b><span>failed</span></div>
        <div class="stat"><b>{blocked}</b><span>blocked</span></div>
        <div class="stat"><b>{tokens}</b><span>tokens</span></div>
        <div class="stat"><b>${cost:.2}</b><span>cost</span></div>
        <div class="stat"><b>{decisions_made}</b><span>decisions</span></div>
      </div>
    </section>
  </div>

  <section class="glass panel" id="budgets">
    <div class="panelhead"><h2>Budget health</h2><span class="sub2">Today · agents can't raise their own caps</span></div>
    {budgets}
  </section>

  <footer>Crewdiary — the crew's diary, maintained by your agents. Read-only brief;
  nothing was modified. All data stays on your machine. Zero network.
  <code class="inline">cargo install crewdiary</code></footer>
</main>
</div>
<script>
// Sky follows your day: night sky after 19:00 / before 06:00, 🌙 toggles any time.
(function(){{var h=new Date().getHours();if(h>=19||h<6)document.body.classList.add('night');}})();
</script>
</body></html>"##,
        ic_home = icon("home"),
        ic_inbox = icon("inbox"),
        ic_users = icon("users"),
        ic_check = icon("check"),
        ic_cal = icon("calendar"),
        ic_book = icon("book"),
        ic_pin = icon("pin"),
        ic_chart = icon("chart"),
        ic_spark = icon("spark"),
        ic_moon = icon("moon"),
        ic_arrow = icon("arrow"),
        hot = if b.waiting.is_empty() { "" } else { " hot" },
        waiting_count = b.waiting.len(),
        crew_count = b.crew.len(),
        today_count = b.today.len(),
        crew_status = crew_status,
        date = esc(&b.date),
        phase = esc(phase(&b.greeting)),
        greeting = esc(&b.greeting),
        affirmation = esc(&b.affirmation),
        score = b.score,
        score_word = score_word,
        plan_done = plan_done,
        plan_total = plan_total,
        streak = b.streak_days,
        ring = ring,
        ring_off = ring_off,
        total_runs = num(b.total_runs),
        total_decisions = num(b.total_decisions),
        journal_days = num(b.journal_days),
        decisions = decisions,
        crew_tonight = crew_tonight,
        week = week,
        pins = pins,
        pixels = pixels,
        blooms = blooms,
        today = today,
        journal = esc(&y.journal_status),
        done = y.runs_done,
        failed = y.runs_failed,
        blocked = y.runs_blocked,
        tokens = num(y.tokens),
        cost = y.cost,
        decisions_made = y.decisions_made,
        budgets = budgets,
    )
}

fn phase(greeting: &str) -> &'static str {
    match greeting {
        "Good morning" => "Morning brief",
        "Good afternoon" => "Afternoon check-in",
        "Good evening" => "Evening wind-down",
        _ => "Night watch",
    }
}
