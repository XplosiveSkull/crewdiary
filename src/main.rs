use crewdiary::paint;
use crewdiary::{
    answered, app, brief, connect, daemon, db, demo, diet, dump, engine, features, hands, hook,
    html, journal, ledger, mcp, mobile, notify, precedent, proof, provider, scar, setup, shift,
    statusline, team, telegram, tunnel, voice, widget,
};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use rusqlite::params;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "crewdiary",
    version,
    about = "You don't manage tasks anymore. You manage a crew.\nLocal-first command centre for a human who works with AI agents.",
    long_about = "Crewdiary plans your day and tracks, guides, and remembers what your AI agents do.\n\
                  Morning Brief, Decision Inbox, Agent Ledger, auto-written journal.\n\
                  All data stays on your machine. Zero network.\n\n                  EXAMPLES:\n  crewdiary demo seed\n  crewdiary brief --html brief.html\n  \
                  crewdiary inbox\n  crewdiary decide 3 approve\n  crewdiary review\n  \
                  crewdiary job list --due"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Morning Brief: waiting on you, today, running now, yesterday
    Brief {
        /// Machine-readable JSON
        #[arg(long)]
        json: bool,
        /// Also write a single-file offline HTML dashboard to this path
        #[arg(long, value_name = "FILE")]
        html: Option<String>,
    },
    /// Decisions your agents are waiting on
    Inbox {
        /// Show decided history instead of pending
        #[arg(long)]
        history: bool,
        /// Filter history/pending by text
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Answer a pending decision (human-only)
    Decide {
        id: i64,
        #[command(subcommand)]
        action: DecideAction,
    },
    /// Manage agents (human-only: autonomy + budgets)
    Agent {
        #[command(subcommand)]
        action: AgentAction,
    },
    /// Agent-facing logging (the only surface agents should use)
    Log {
        #[command(subcommand)]
        action: LogAction,
    },
    /// Budget check for an agent (exit 2 if exceeded)
    Budget {
        #[command(subcommand)]
        action: BudgetAction,
    },
    /// Your plan for the day
    Plan {
        #[command(subcommand)]
        action: PlanAction,
    },
    /// Auto-written daily journal
    Journal {
        #[command(subcommand)]
        action: JournalAction,
    },
    /// Standing rules every agent reads
    Guidance {
        #[command(subcommand)]
        action: GuidanceAction,
    },
    /// Weekly review: what the crew did, spent, decided
    Review {
        #[arg(long, default_value_t = 7)]
        days: i64,
        #[arg(long)]
        json: bool,
    },
    /// Agent report card: success rate + cost per agent
    Report {
        #[arg(long, default_value_t = 30)]
        days: i64,
        #[arg(long)]
        json: bool,
    },
    /// Recurring agent jobs with guardrails
    Job {
        #[command(subcommand)]
        action: JobAction,
    },
    /// Brain dump: capture a thought in plain words, it lands in your plan
    /// (understands "tomorrow" and a time like 18:30 / 6:30pm)
    Dump {
        /// e.g. crewdiary dump "call the studio tomorrow 18:30"
        text: Vec<String>,
        /// Voice note audio file instead of text (local transcription)
        #[arg(long, value_name = "FILE")]
        voice: Option<String>,
    },
    /// Phone companion PWA: pair, serve, devices (read-only default)
    Mobile {
        #[command(subcommand)]
        action: MobileAction,
    },
    /// Cloud agents via your own tunnel (opt-in, off by default)
    Tunnel {
        #[command(subcommand)]
        action: TunnelAction,
    },
    /// Auto-log hook receiver: agent hook JSON on stdin → diary +
    /// gate (risky actions block for your verdict; exit 2 = blocked).
    /// Sources: claude-code | codex | opencode | generic
    Hook {
        source: String,
        /// Agent name in the diary (default: the source name)
        #[arg(long)]
        agent: Option<String>,
        /// Gate wait in seconds before fail-closed block (default 240)
        #[arg(long)]
        timeout: Option<u64>,
    },
    /// Gate settings: risky-action patterns + timeout (human-only)
    Gate {
        #[command(subcommand)]
        action: Option<GateAction>,
    },
    /// Voice notes: transcribe locally, land in plan
    Voice {
        #[command(subcommand)]
        action: VoiceAction,
    },
    /// Team / multi-user (local; single-boss default unchanged)
    Team {
        #[command(subcommand)]
        action: TeamAction,
    },
    /// Desktop notifications for daemon alerts (local, opt-in)
    Notify {
        #[command(subcommand)]
        action: NotifyAction,
    },
    /// Live widget card for taskbar/home screen (Sky Glass, auto-refresh)
    Widget {
        /// HTML file to write (pin this in a small app window / desktop widget)
        #[arg(long, value_name = "FILE", default_value = "widget.html")]
        out: String,
        /// Keep regenerating the file so the pinned card stays live
        #[arg(long)]
        watch: bool,
        /// Serve the widget on 127.0.0.1 instead (opt-in, this machine only)
        #[arg(long)]
        serve: bool,
        /// Port for --serve
        #[arg(long, default_value_t = 7878)]
        port: u16,
        /// Compact live terminal widget (q to quit) for tmux / small terminal
        #[arg(long)]
        term: bool,
        /// With --term: print one frame and exit
        #[arg(long)]
        once: bool,
        /// Refresh interval in seconds
        #[arg(long, default_value_t = 15)]
        interval: u64,
    },
    /// Connect your AI agents (Muse, Hermes, Codex, Claude Code, ...)
    Connect {
        #[command(subcommand)]
        action: Option<ConnectAction>,
    },
    /// Link your own things: calendar .ics, markdown todo, notes folder
    Link {
        #[command(subcommand)]
        action: LinkAction,
    },
    /// Background tracking: keeps watching even if app/widget closes
    Daemon {
        #[command(subcommand)]
        action: DaemonAction,
    },
    /// MCP stdio server for one agent (agent-safe tools only)
    Mcp {
        #[arg(long)]
        agent: String,
    },
    /// Assign a task to an agent (you're the boss; it sees it in its list)
    Assign {
        agent: String,
        /// Task title, e.g. crewdiary assign codex "Fix login bug"
        title: Vec<String>,
        /// Due date YYYY-MM-DD (default today)
        #[arg(long)]
        due: Option<String>,
        #[arg(long)]
        at: Option<String>,
        /// low | normal | high
        #[arg(long, default_value = "normal")]
        priority: String,
    },
    /// Manage all tasks in one place (reassign/reschedule/cancel)
    Task {
        #[command(subcommand)]
        action: TaskAction,
    },
    /// Your daily schedule — agents/daemon remind you
    Schedule {
        #[command(subcommand)]
        action: ScheduleAction,
    },
    /// Health check: integrity, stale runs, counts
    Doctor,
    /// Export a single-file JSON backup (ledger + journal + guidance)
    Export { file: String },
    /// Import a backup into an empty home
    Import { file: String },
    /// Glass app: installable desktop experience (opens in your browser, this machine only)
    App {
        #[arg(long, default_value_t = 7888)]
        port: u16,
        /// Do not auto-open the browser
        #[arg(long)]
        no_open: bool,
    },
    /// Panic Freeze: block every agent tool call until you unfreeze
    Freeze,
    /// Lift Panic Freeze
    Unfreeze,
    /// Boss-marked precedent rules (auto-answer soft gates, diary-stamped)
    Precedent {
        #[command(subcommand)]
        action: PrecedentAction,
    },
    /// Shareable report-card PNG of today's crew state
    ReportCard {
        #[arg(default_value = "crewdiary-report-card.png")]
        file: String,
    },
    /// Zip backup: export JSON + guidance + journal files
    Backup {
        #[arg(default_value = "crewdiary-backup.zip")]
        file: String,
    },
    /// Full-text search the diary ledger
    Search { query: String },
    /// Print the paste-ready setup prompt (your agent sets up its own boss)
    SetupPrompt,
    /// Connect every detected agent in one pass (backups + manifest + proof)
    Setup {
        /// Skip the one confirm (agent-driven setup-prompt flow)
        #[arg(long)]
        yes: bool,
        /// Reverse setup from the manifest/backups
        #[arg(long)]
        undo: bool,
    },
    /// Pair a phone / second machine by QR (report-only by default)
    Pair {
        #[arg(long, default_value = "phone")]
        label: String,
        /// report (default, safest) | decide (boss only)
        #[arg(long, default_value = "report")]
        scope: String,
        #[arg(long, default_value_t = 7880)]
        port: u16,
        #[command(subcommand)]
        action: Option<PairAction>,
    },
    /// Hands that ask the boss: click/type, risky moves wait for your verdict
    Hands {
        #[command(subcommand)]
        action: HandsAction,
    },
    /// Proof receipts: frozen criteria, mechanical checks, UNPROVEN done
    Proof {
        #[command(subcommand)]
        action: ProofAction,
    },
    /// One-line status segment for your terminal bar
    Statusline {
        #[arg(long)]
        width: Option<usize>,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Telegram verdict card for a pending decision (dry-run default safe)
    Telegram {
        #[arg(long)]
        decision: i64,
        #[arg(long)]
        dry_run: bool,
    },
    /// Already Answered: never ask the boss twice (check before asking)
    Answered {
        #[command(subcommand)]
        action: AnsweredAction,
    },
    /// ScarBook: correct once, never twice (corrections become traps)
    Scar {
        #[command(subcommand)]
        action: ScarAction,
    },
    /// Shift Change: judgement handoff packet + ack (no ack, no start)
    Shift {
        #[command(subcommand)]
        action: ShiftAction,
    },
    /// Context Diet: budget-capped world model instead of re-reading
    Diet {
        /// Project folder (default: current folder)
        #[arg(default_value = ".")]
        root: String,
        /// Model budget in characters
        #[arg(long, default_value_t = 6000)]
        budget: usize,
        /// Also write the model to this file
        #[arg(long, value_name = "FILE")]
        out: Option<String>,
    },
    /// Providers: switch tool provider — the switch that asks the boss
    Provider {
        #[command(subcommand)]
        action: ProviderAction,
    },
    /// Demo data so the first run feels alive
    Demo {
        #[command(subcommand)]
        action: DemoAction,
    },
}

#[derive(Subcommand)]
enum ProviderAction {
    /// Tools, current provider, saved providers, presets (keys masked)
    List {
        #[arg(long)]
        json: bool,
    },
    /// Import existing tool config as saved "default" (read-only)
    Import,
    /// Boss switch: diff preview, then apply (key via env, never argv)
    Switch {
        /// claude-code | codex | gemini | opencode
        tool: String,
        /// preset id, see `provider list`
        preset: String,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        endpoint: Option<String>,
        /// Show diff only, change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Agent request: lands in Decide, boss approves (never self-switch)
    Request {
        #[arg(long)]
        agent: String,
        tool: String,
        preset: String,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        endpoint: Option<String>,
        #[arg(long, default_value = "")]
        reason: String,
    },
    /// Boss undo: restore the backup taken before the last switch
    Undo { tool: String },
}

#[derive(Subcommand)]
enum AnsweredAction {
    /// Check before asking: exit 2 = already answered / stale, cite it
    Check {
        question: String,
        #[arg(long, default_value = "global")]
        scope: String,
        #[arg(long)]
        json: bool,
    },
    /// Capture the boss's answer into the ledger (exact words kept)
    Add {
        #[arg(long)]
        question: String,
        #[arg(long)]
        answer: String,
        #[arg(long, default_value = "global")]
        scope: String,
        /// The boss's exact words, any language
        #[arg(long, default_value = "")]
        words: String,
        /// Retire an older answer handle, e.g. decision:3 or event:9
        #[arg(long)]
        supersedes: Option<String>,
    },
    /// List captured + decided answers (superseded marked)
    List,
    /// PreToolUse ask-gate: hook JSON on stdin, exit 2 = blocked
    Hook {
        #[arg(long, default_value = "global")]
        scope: String,
    },
}

#[derive(Subcommand)]
enum ScarAction {
    /// Is this text a boss correction? (Tanglish included)
    Detect { text: String },
    /// Compile a correction into a trap that fires at the repeat
    Record {
        #[arg(long)]
        correction: String,
        /// The repeat pattern to block, e.g. "deploy to prod"
        #[arg(long)]
        pattern: String,
        #[arg(long, default_value = "")]
        words: String,
        /// Retire an older scar by its ledger id
        #[arg(long)]
        supersedes: Option<i64>,
    },
    /// Would this action repeat a scar? Exit 2 = SCAR BLOCKED
    Check { action: String },
    /// List scars (superseded marked)
    List,
}

#[derive(Subcommand)]
enum ShiftAction {
    /// Build a handoff packet from a JSON file (all fields required)
    Make {
        #[arg(long)]
        data: String,
        #[arg(long, default_value = "handoff.md")]
        out: String,
        #[arg(long, default_value_t = 24)]
        ttl_hours: i64,
    },
    /// Receiver readback ack: exit 2 = no ack, no start
    Ack {
        #[arg(long)]
        packet: String,
        #[arg(long)]
        readback: String,
    },
}

#[derive(Subcommand)]
enum ProofAction {
    /// Freeze acceptance criteria on a decision (boss only; --revise records a revision)
    Freeze {
        #[arg(long)]
        decision: i64,
        /// label|plain words, repeatable, e.g. --criterion "tests|all tests pass"
        #[arg(long = "criterion")]
        criteria: Vec<String>,
        #[arg(long)]
        revise: bool,
    },
    /// Run a check and record a receipt, e.g. proof capture --label tests --decision 3 -- cargo test
    Capture {
        #[arg(long)]
        label: String,
        #[arg(long)]
        decision: Option<i64>,
        #[arg(long)]
        run: Option<i64>,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Per-criterion PASS/FAIL/UNKNOWN for a decision (exit 2 if UNPROVEN)
    Check {
        #[arg(long)]
        decision: i64,
        /// Receipt freshness window in seconds
        #[arg(long, default_value_t = 3600)]
        max_age: i64,
    },
}

#[derive(Subcommand)]
enum HandsAction {
    /// Do something in an app, e.g. hands run "click Add to cart then click Pay now"
    /// (mock desktop in v0.14; risky moves stop in your Decision Inbox)
    Run {
        /// Plain-words instruction, in quotes
        instruction: String,
        /// Ask right here in the terminal instead of the Decision Inbox
        #[arg(long)]
        ask_here: bool,
        /// Seconds to wait for your verdict before blocking (fail-closed)
        #[arg(long, default_value_t = 240)]
        timeout: u64,
    },
    /// Guided demo: safe steps run, Pay stops for your verdict
    Demo {
        #[arg(long)]
        ask_here: bool,
    },
    /// Show the mock desktop hands can see
    Apps,
    /// Emergency stop: hands refuses to act
    Kill,
    /// Resume after kill
    Unkill,
    /// Append-only hands audit ledger
    Audit,
    /// Hands health check + honest limits
    Doctor,
    /// Snapshot the desktop: refs like @s1:e8, secrets redacted
    Snapshot {
        #[arg(long)]
        json: bool,
    },
    /// Guarded act by selector/ref; risky moves wait for your verdict
    Act {
        #[arg(long)]
        selector: Option<String>,
        #[arg(long = "ref")]
        ref_id: Option<String>,
        /// click | toggle | type | steal-focus
        #[arg(long, default_value = "click")]
        kind: String,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        ask_here: bool,
        #[arg(long, default_value_t = 240)]
        timeout: u64,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum PairAction {
    /// New pairing QR + URL + short code (report-only unless --scope decide)
    New {
        #[arg(long, default_value = "phone")]
        label: String,
        /// report (default, safest) | decide (boss only)
        #[arg(long, default_value = "report")]
        scope: String,
        #[arg(long, default_value_t = 7880)]
        port: u16,
    },
    /// List paired devices and their scopes
    List,
    /// Flip a device scope (boss only): pair scope <id> report|decide
    Scope { id: i64, scope: String },
    /// Revoke a device instantly (boss only)
    Revoke { id: i64 },
}

#[derive(Subcommand)]
enum MobileAction {
    /// Print a 6-digit pairing code (5 min, single use)
    Pair {
        #[arg(long, default_value = "phone")]
        label: String,
        /// Allow deciding from this phone (default read-only, safest)
        #[arg(long)]
        allow_decide: bool,
    },
    /// Serve the phone PWA (loopback; --lan for phone on same Wi-Fi)
    Serve {
        #[arg(long)]
        lan: bool,
        #[arg(long, default_value_t = 7880)]
        port: u16,
    },
    /// List paired phones
    Devices,
    /// Revoke a paired phone instantly
    Revoke { id: i64 },
}

#[derive(Subcommand)]
enum TunnelAction {
    /// Safest-route setup guide (Cloudflare Tunnel / Tailscale Funnel)
    Guide {
        #[arg(long, default_value_t = 7879)]
        port: u16,
    },
    Status,
    /// Run loopback webhook for your tunnel to relay (token required)
    Serve {
        #[arg(long, default_value_t = 7879)]
        port: u16,
    },
}

#[derive(Subcommand)]
enum GateAction {
    /// Show patterns, leash rules and timeout
    Show,
    /// Your extra risky patterns (prefix ! = hard, gated even for auto)
    Patterns {
        /// Add a pattern, e.g. --add "deploy to prod" or --add "!wipe"
        #[arg(long)]
        add: Option<String>,
        /// Clear your extra patterns (defaults stay)
        #[arg(long)]
        reset: bool,
    },
    /// Seconds a gate waits for your verdict before blocking
    Timeout { secs: u64 },
}

#[derive(Subcommand)]
enum VoiceAction {
    /// Transcribe one audio file into the plan
    Add {
        file: String,
    },
    /// Watch a folder for phone voice notes (synced folder)
    Watch {
        folder: String,
        /// Process what's there now and exit
        #[arg(long)]
        once: bool,
        #[arg(long, default_value_t = 10)]
        interval: u64,
    },
    /// Set/show local transcriber command, e.g. "whisper {file} ..."
    Config {
        #[arg(long)]
        transcribe_cmd: Option<String>,
    },
    Status,
}

#[derive(Subcommand)]
enum TeamAction {
    /// Add a person (first user becomes boss; token shown once)
    Add {
        name: String,
        /// boss | admin | member | viewer
        #[arg(long, default_value = "member")]
        role: String,
    },
    List,
    /// Change a role (boss only)
    Role {
        name: String,
        role: String,
    },
    Disable {
        name: String,
    },
    Enable {
        name: String,
    },
    /// Re-issue a user's token (boss or the user themself)
    Token {
        name: String,
    },
    /// Give an agent to a team member (boss/admin)
    Own {
        agent: String,
        user: String,
    },
    Whoami,
}

#[derive(Subcommand)]
enum NotifyAction {
    On,
    Off,
    Status,
    Test,
}

#[derive(Subcommand)]
enum ConnectAction {
    /// List connectable agents + what's detected/connected
    List,
    /// Connect an agent type: muse | hermes | claude-code | codex |
    /// opencode | cursor | gemini | mcp | generic | api-provider
    Add {
        tool: String,
        #[arg(long)]
        name: Option<String>,
        /// watch | ask | auto (default ask — safest)
        #[arg(long, default_value = "ask")]
        autonomy: String,
        #[arg(long)]
        budget_tokens: Option<i64>,
        #[arg(long)]
        budget_money: Option<f64>,
        /// Also append the instruction block into this folder's
        /// instruction file (explicit opt-in; never writes otherwise)
        #[arg(long, value_name = "DIR")]
        write_to: Option<String>,
        #[arg(long)]
        rotate_token: bool,
    },
    /// Round-trip test: log a run as the agent, verify in the diary
    Test { agent: String },
    /// Revoke an agent's token immediately (history kept)
    Revoke { agent: String },
    /// Print the paste-ready snippet for an agent type
    Snippet {
        tool: String,
        #[arg(long)]
        name: Option<String>,
    },
}

#[derive(Subcommand)]
enum PrecedentAction {
    List,
    /// Mark a pattern always approve/reject (soft gates only, never hard)
    Add {
        pattern: String,
        #[arg(long, default_value = "approve")]
        action: String,
        #[arg(long)]
        agent: Option<String>,
    },
    Revoke {
        id: i64,
    },
    /// Dry-run consolidation plan (supersede-never-delete proposals)
    Consolidate {
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum LinkAction {
    /// Link a thing: ics <file> | todo <file> | notes <folder>
    Add {
        kind: String,
        path: String,
    },
    List,
    /// Sync all linked things now (daemon does this automatically)
    Sync,
    Remove {
        id: i64,
    },
}

#[derive(Subcommand)]
enum DaemonAction {
    /// Start background tracking (survives app/widget/terminal close)
    Start {
        #[arg(long, default_value_t = 60)]
        interval: u64,
        /// Advanced: loopback webhook for remote agents (off by default)
        #[arg(long)]
        webhook: bool,
        #[arg(long, default_value_t = 7879)]
        webhook_port: u16,
    },
    Stop,
    Status,
    /// Run in foreground (for systemd/launchd/Task Scheduler)
    Run {
        #[arg(long, default_value_t = 60)]
        interval: u64,
        #[arg(long)]
        webhook: bool,
        #[arg(long, default_value_t = 7879)]
        webhook_port: u16,
    },
    /// Print auto-start snippets per OS
    InstallGuide,
}

#[derive(Subcommand)]
enum TaskAction {
    /// All open tasks across the crew (and yours)
    List {
        #[arg(long)]
        agent: Option<String>,
    },
    Reassign {
        id: i64,
        agent: String,
    },
    /// Reschedule: --date YYYY-MM-DD and/or --at HH:MM
    Reschedule {
        id: i64,
        #[arg(long)]
        date: Option<String>,
        #[arg(long)]
        at: Option<String>,
    },
    Priority {
        id: i64,
        level: String,
    },
    Cancel {
        id: i64,
    },
    Done {
        id: i64,
    },
    /// Live claim leases: who holds what, until when
    Claims,
    /// Force-release a stuck claim (boss only)
    ForceRelease {
        id: i64,
    },
    /// Show the latest handover packet for a task
    Handover {
        id: i64,
    },
    /// Mark a handover decided (boss only; delivered != seen != decided)
    HandoverDecide {
        id: i64,
    },
}

#[derive(Subcommand)]
enum ScheduleAction {
    /// e.g. crewdiary schedule add "09:00 dentist" or "dentist tomorrow 9am"
    Add { text: Vec<String> },
    List {
        #[arg(long)]
        date: Option<String>,
    },
}

#[derive(Subcommand)]
enum DecideAction {
    Approve,
    Reject,
    Answer { text: String },
}

#[derive(Subcommand)]
enum AgentAction {
    Add {
        name: String,
        /// watch | ask | auto (default ask)
        #[arg(long, default_value = "ask")]
        autonomy: String,
    },
    List,
    SetAutonomy {
        name: String,
        /// watch | ask | auto
        level: String,
    },
    SetBudget {
        name: String,
        #[arg(long)]
        tokens: Option<i64>,
        #[arg(long)]
        money: Option<f64>,
    },
}

#[derive(Subcommand)]
enum LogAction {
    RunStart {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        title: String,
    },
    RunEnd {
        #[arg(long)]
        run: i64,
        /// done | failed | blocked
        #[arg(long, default_value = "done")]
        status: String,
        #[arg(long, default_value = "")]
        summary: String,
        #[arg(long)]
        tokens: Option<i64>,
        #[arg(long)]
        cost: Option<f64>,
    },
    /// Add a task to the agent's OWN task list (it maintains it)
    TaskAdd {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        at: Option<String>,
        #[arg(long)]
        date: Option<String>,
    },
    /// Complete one of the agent's own tasks
    TaskDone {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        id: i64,
    },
    /// List the agent's own open tasks
    TaskList {
        #[arg(long)]
        agent: String,
    },
    Note {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        text: String,
        #[arg(long)]
        project: Option<String>,
    },
    Decision {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        title: String,
        #[arg(long, default_value = "")]
        context: String,
        /// Pipe-separated options, e.g. "ship it|wait|drop it"
        #[arg(long)]
        options: Option<String>,
        /// low | normal | high
        #[arg(long, default_value = "normal")]
        urgency: String,
        #[arg(long)]
        run: Option<i64>,
    },
    /// Claim a task with a lease (45 min default; first claim wins)
    Claim {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: i64,
        /// Lease seconds (default 2700 = 45 min)
        #[arg(long)]
        lease_secs: Option<i64>,
    },
    /// Heartbeat: extend your claim lease
    Continue {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: i64,
    },
    /// Release your claim (handover required)
    Release {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: i64,
        #[arg(long)]
        tried: Option<String>,
        #[arg(long)]
        failed: Option<String>,
        #[arg(long)]
        next: Option<String>,
    },
    /// Mark your claimed task stuck (handover required)
    Stuck {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: i64,
        #[arg(long)]
        tried: Option<String>,
        #[arg(long)]
        failed: Option<String>,
        #[arg(long)]
        next: Option<String>,
    },
    /// Finish your claimed task (handover optional)
    Done {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: i64,
        #[arg(long)]
        tried: Option<String>,
        #[arg(long)]
        failed: Option<String>,
        #[arg(long)]
        next: Option<String>,
    },
    /// Write a handover packet for a task you hold (tried/failed/next)
    Handover {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: i64,
        #[arg(long)]
        tried: String,
        #[arg(long)]
        failed: String,
        #[arg(long)]
        next: String,
    },
}

#[derive(Subcommand)]
enum BudgetAction {
    Check {
        #[arg(long)]
        agent: String,
    },
}

#[derive(Subcommand)]
enum PlanAction {
    Add {
        #[arg(long)]
        title: String,
        /// HH:MM (today)
        #[arg(long)]
        at: Option<String>,
        /// YYYY-MM-DD (default today)
        #[arg(long)]
        date: Option<String>,
        /// Assign to an agent instead of yourself
        #[arg(long)]
        agent: Option<String>,
    },
    List {
        #[arg(long)]
        date: Option<String>,
    },
    Done {
        id: i64,
    },
}

#[derive(Subcommand)]
enum JournalAction {
    /// Generate today's (or a date's) draft from the ledger
    Draft {
        /// YYYY-MM-DD (default today)
        date: Option<String>,
    },
    Show {
        date: Option<String>,
    },
    Approve {
        date: Option<String>,
    },
}

#[derive(Subcommand)]
enum GuidanceAction {
    Show {
        #[arg(long)]
        project: Option<String>,
    },
    Edit,
}

#[derive(Subcommand)]
enum JobAction {
    Add {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        title: String,
        /// daily | weekdays | weekly
        #[arg(long, default_value = "daily")]
        cadence: String,
        /// HH:MM
        #[arg(long)]
        at: Option<String>,
        #[arg(long)]
        budget_tokens: Option<i64>,
    },
    List {
        /// Only jobs due today or overdue
        #[arg(long)]
        due: bool,
    },
    Done {
        id: i64,
    },
    Disable {
        id: i64,
    },
    Enable {
        id: i64,
    },
}

#[derive(Subcommand)]
enum DemoAction {
    /// Seed a realistic demo story (refuses a non-empty home without --force)
    Seed {
        #[arg(long)]
        force: bool,
    },
}

fn valid_autonomy(s: &str) -> Result<()> {
    match s {
        "watch" | "ask" | "auto" => Ok(()),
        _ => bail!("autonomy must be watch, ask, or auto (got '{s}')"),
    }
}

fn non_empty(what: &str, s: &str) -> Result<String> {
    let t = s.trim();
    if t.is_empty() {
        bail!("{what} must not be empty");
    }
    if t.chars().count() > 500 {
        bail!("{what} is too long (max 500 chars)");
    }
    Ok(t.to_string())
}

fn check_non_negative(what: &str, tokens: Option<i64>, money: Option<f64>) -> Result<()> {
    if tokens.map(|t| t < 0).unwrap_or(false) {
        bail!("{what} tokens must not be negative");
    }
    if let Some(m) = money {
        if !m.is_finite() || m < 0.0 {
            bail!("{what} money must be a finite, non-negative number");
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    // Rust ignores SIGPIPE, so `crewdiary brief | head` panics on the
    // first write past the pipe closing. Restore the default handler:
    // the process dies quietly with SIGPIPE like every Unix filter.
    #[cfg(unix)]
    unsafe {
        extern "C" {
            fn signal(signum: i32, handler: usize) -> usize;
        }
        signal(13, 0); // SIGPIPE, SIG_DFL
    }
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{} {e:#}", paint("31", "error:"));
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let conn = db::open_db()?;
    // If a team identity is claimed, it must be real (token checked)
    // on every command, reads included.
    if std::env::var_os("CREWDIARY_USER").is_some() {
        team::current_actor(&conn)?;
    }
    // Fail-closed expiry: overdue asks become BLOCKED, never approved.
    let _ = ledger::sweep_expired(&conn);
    let cmd = cli.cmd.unwrap_or(Cmd::Brief {
        json: false,
        html: None,
    });

    match cmd {
        Cmd::Brief { json, html } => {
            let report = brief::build(&conn)?;
            if let Some(path) = &html {
                std::fs::write(path, html::render(&report))
                    .with_context(|| format!("writing {path}"))?;
                eprintln!("Dashboard written: {path}");
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print!("{}", brief::render_terminal(&report));
                let claims = setup::claim_map(&conn);
                if !claims.is_empty() {
                    println!("\n🔒 CLAIMED (lease + countdown)");
                    let mut ids: Vec<_> = claims.keys().collect();
                    ids.sort();
                    for id in ids {
                        let c = &claims[id];
                        println!(
                            "   task #{} — held by {} · {} left",
                            id,
                            c["holder"].as_str().unwrap_or(""),
                            c["countdown"].as_str().unwrap_or("")
                        );
                    }
                }
            }
        }
        Cmd::Inbox {
            history,
            search,
            json,
        } => brief::inbox(&conn, history, search.as_deref(), json)?,
        Cmd::Decide { id, action } => {
            let actor = team::current_actor(&conn)?;
            team::require_approve(&actor)?;
            let (status, answer) = match &action {
                DecideAction::Approve => ("approved", None),
                DecideAction::Reject => ("rejected", None),
                DecideAction::Answer { text } => ("answered", Some(text.clone())),
            };
            let (cur_status, title, agent_id, context): (String, String, i64, String) = conn
                .query_row(
                    "SELECT status, title, agent_id, context FROM decisions WHERE id=?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .with_context(|| {
                    format!("no decision #{id}. See pending ones:  crewdiary inbox")
                })?;
            if cur_status != "pending" {
                bail!(
                    "decision #{id} is already {cur_status} — decisions are permanent history and cannot be re-decided"
                );
            }
            // Provider switch request: approving executes the switch,
            // but the key is never stored — boss presents it via env
            // at approve time (or approves in the GUI sheet).
            if status == "approved" {
                if let Some(req) = provider::parse_request(&context) {
                    let key = std::env::var("CREWDIARY_PROVIDER_KEY").unwrap_or_default();
                    if key.trim().is_empty()
                        && !matches!(
                            req["preset"].as_str(),
                            Some("ollama" | "lmstudio" | "anthropic" | "openai" | "gemini")
                        )
                    {
                        bail!("provider switch needs the key at approve time (never stored): CREWDIARY_PROVIDER_KEY=… crewdiary decide {id} approve — or approve in the app Providers sheet");
                    }
                    provider::execute_switch(
                        &conn,
                        req["tool"].as_str().unwrap_or(""),
                        req["preset"].as_str().unwrap_or(""),
                        req["model"].as_str(),
                        req["endpoint"].as_str(),
                        &key,
                        &actor.name,
                    )?;
                }
            }
            let n = conn.execute(
                "UPDATE decisions SET status=?1, answer=?2, decided_at=?3, decided_by=?4 WHERE id=?5 AND status='pending'",
                params![status, answer, db::ts(db::now_local()), actor.name, id],
            )?;
            if n == 0 {
                bail!("decision #{id} was just decided by someone else — history is permanent");
            }
            db::log_event(
                &conn,
                "decision_decided",
                Some(agent_id),
                None,
                serde_json::json!({"decision_id": id, "status": status, "answer": answer, "actor": actor.name}),
            )?;
            println!("{} #{} {} — {}", paint("32", "✓"), id, status, title);
        }
        Cmd::Agent { action } => match action {
            AgentAction::Add { name, autonomy } => {
                let actor = team::current_actor(&conn)?;
                team::require_write(&actor, "Adding agents")?;
                let name = non_empty("agent name", &name)?;
                if name.chars().any(|c| c.is_control() || c == '/') {
                    bail!("agent name must not contain control characters or '/'");
                }
                valid_autonomy(&autonomy)?;
                conn.execute(
                    "INSERT INTO agents(name, autonomy, created_at, owner_user_id) VALUES (?1,?2,?3,?4)",
                    params![name, autonomy, db::ts(db::now_local()), actor.id],
                )
                .with_context(|| format!("agent '{name}' already exists"))?;
                let id = db::agent_id(&conn, &name)?;
                db::log_event(
                    &conn,
                    "agent_added",
                    Some(id),
                    None,
                    serde_json::json!({"name": name, "autonomy": autonomy}),
                )?;
                println!(
                    "{} agent '{}' added (autonomy: {})",
                    paint("32", "✓"),
                    name,
                    autonomy
                );
            }
            AgentAction::List => {
                let mut stmt = conn.prepare(
                    "SELECT name, autonomy, daily_budget_tokens, daily_budget_money FROM agents ORDER BY name",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                        r.get::<_, Option<f64>>(3)?,
                    ))
                })?;
                let mut any = false;
                for row in rows {
                    let (name, autonomy, bt, bm) = row?;
                    any = true;
                    let budget = match (bt, bm) {
                        (Some(t), Some(m)) => format!("{t} tokens/day, ${m:.2}/day"),
                        (Some(t), None) => format!("{t} tokens/day"),
                        (None, Some(m)) => format!("${m:.2}/day"),
                        (None, None) => "no budget cap".to_string(),
                    };
                    println!("  {:<20} autonomy {:<6} {}", name, autonomy, budget);
                }
                if !any {
                    println!("No agents yet. Add one:  crewdiary agent add claude-code");
                }
            }
            AgentAction::SetAutonomy { name, level } => {
                let actor = team::current_actor(&conn)?;
                if !actor.can_approve() {
                    bail!("only boss/admin can change autonomy");
                }
                valid_autonomy(&level)?;
                let id = db::agent_id(&conn, &name)?;
                conn.execute(
                    "UPDATE agents SET autonomy=?1 WHERE id=?2",
                    params![level, id],
                )?;
                db::log_event(
                    &conn,
                    "autonomy_changed",
                    Some(id),
                    None,
                    serde_json::json!({"level": level}),
                )?;
                println!("{} {} autonomy → {}", paint("32", "✓"), name, level);
            }
            AgentAction::SetBudget {
                name,
                tokens,
                money,
            } => {
                let actor = team::current_actor(&conn)?;
                if !actor.can_approve() {
                    bail!("only boss/admin can change budgets");
                }
                let id = db::agent_id(&conn, &name)?;
                check_non_negative("budget", tokens, money)?;
                if tokens.is_none() && money.is_none() {
                    bail!("give --tokens N and/or --money X");
                }
                if let Some(t) = tokens {
                    conn.execute(
                        "UPDATE agents SET daily_budget_tokens=?1 WHERE id=?2",
                        params![t, id],
                    )?;
                }
                if let Some(m) = money {
                    conn.execute(
                        "UPDATE agents SET daily_budget_money=?1 WHERE id=?2",
                        params![m, id],
                    )?;
                }
                db::log_event(
                    &conn,
                    "budget_changed",
                    Some(id),
                    None,
                    serde_json::json!({"tokens": tokens, "money": money}),
                )?;
                println!("{} budget updated for {}", paint("32", "✓"), name);
            }
        },
        Cmd::Log { action } => match action {
            LogAction::RunStart {
                agent,
                project,
                title,
            } => {
                let title = non_empty("run title", &title)?;
                let aid = db::agent_id(&conn, &agent)?;
                db::verify_agent_token(
                    &conn,
                    aid,
                    std::env::var("CREWDIARY_AGENT_TOKEN").ok().as_deref(),
                )?;
                conn.execute(
                    "INSERT INTO runs(agent_id, project, title, started_at) VALUES (?1,?2,?3,?4)",
                    params![aid, project, title, db::ts(db::now_local())],
                )?;
                let id = conn.last_insert_rowid();
                db::log_event(
                    &conn,
                    "run_started",
                    Some(aid),
                    project.as_deref(),
                    serde_json::json!({"run_id": id, "title": title}),
                )?;
                println!("{id}");
            }
            LogAction::RunEnd {
                run,
                status,
                summary,
                tokens,
                cost,
            } => {
                check_non_negative("run", tokens, cost)?;
                if !["done", "failed", "blocked"].contains(&status.as_str()) {
                    bail!("status must be done, failed, or blocked (got '{status}')");
                }
                let (aid, cur): (i64, String) = conn
                    .query_row(
                        "SELECT agent_id, status FROM runs WHERE id=?1",
                        params![run],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .with_context(|| format!("no run #{run}"))?;
                if cur != "running" {
                    bail!("run #{run} already ended with status '{cur}'");
                }
                let n = conn.execute(
                    "UPDATE runs SET ended_at=?1, status=?2, summary=?3, tokens=?4, cost=?5 WHERE id=?6 AND status='running'",
                    params![db::ts(db::now_local()), status, summary, tokens, cost, run],
                )?;
                if n == 0 {
                    bail!("run #{run} was just ended by someone else");
                }
                db::log_event(
                    &conn,
                    "run_ended",
                    Some(aid),
                    None,
                    serde_json::json!({"run_id": run, "status": status, "summary": summary, "tokens": tokens, "cost": cost}),
                )?;
                println!("{} run #{} {}", paint("32", "✓"), run, status);
            }
            LogAction::TaskAdd {
                agent,
                title,
                at,
                date,
            } => {
                let title = non_empty("task title", &title)?;
                if let Some(t) = &at {
                    features::valid_time(t)?;
                }
                let date = date.unwrap_or_else(|| db::today().format("%Y-%m-%d").to_string());
                chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                    .with_context(|| format!("date must be YYYY-MM-DD (got '{date}')"))?;
                let aid = db::agent_id(&conn, &agent)?;
                db::verify_agent_token(
                    &conn,
                    aid,
                    std::env::var("CREWDIARY_AGENT_TOKEN").ok().as_deref(),
                )?;
                conn.execute(
                    "INSERT INTO schedule_items(kind,title,date,time,agent_id,created_at)
                     VALUES ('agent_job',?1,?2,?3,?4,?5)",
                    params![title, date, at, aid, db::ts(db::now_local())],
                )?;
                let id = conn.last_insert_rowid();
                db::log_event(
                    &conn,
                    "agent_task_added",
                    Some(aid),
                    None,
                    serde_json::json!({"item_id": id, "title": title, "date": date}),
                )?;
                println!("{id}");
            }
            LogAction::TaskDone { agent, id } => {
                let aid = db::agent_id(&conn, &agent)?;
                db::verify_agent_token(
                    &conn,
                    aid,
                    std::env::var("CREWDIARY_AGENT_TOKEN").ok().as_deref(),
                )?;
                let n = conn.execute(
                    "UPDATE schedule_items SET done=1 WHERE id=?1 AND agent_id=?2 AND done=0",
                    params![id, aid],
                )?;
                if n == 0 {
                    bail!("task #{id} is not an open task owned by {agent}");
                }
                db::log_event(
                    &conn,
                    "agent_task_done",
                    Some(aid),
                    None,
                    serde_json::json!({"item_id": id}),
                )?;
                println!("{} task #{} done", paint("32", "✓"), id);
            }
            LogAction::TaskList { agent } => {
                let aid = db::agent_id(&conn, &agent)?;
                let mut stmt = conn.prepare(
                    "SELECT id, date, time, title FROM schedule_items
                     WHERE agent_id=?1 AND done=0 ORDER BY date, COALESCE(time,'99:99')",
                )?;
                let rows = stmt
                    .query_map(params![aid], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, String>(3)?,
                        ))
                    })?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                if rows.is_empty() {
                    println!("{agent}'s task list is clear.");
                }
                for (id, date, time, title) in rows {
                    println!(
                        "  #{} {} {} {}",
                        id,
                        date,
                        time.as_deref().unwrap_or("--:--"),
                        db::clean_line(&title)
                    );
                }
            }
            LogAction::Note {
                agent,
                text,
                project,
            } => {
                let aid = db::agent_id(&conn, &agent)?;
                db::verify_agent_token(
                    &conn,
                    aid,
                    std::env::var("CREWDIARY_AGENT_TOKEN").ok().as_deref(),
                )?;
                setup::guard_text(&conn, Some(aid), "note", &text)?;
                db::log_event(
                    &conn,
                    "note",
                    Some(aid),
                    project.as_deref(),
                    serde_json::json!({"text": text}),
                )?;
                println!("{} note logged for {}", paint("32", "✓"), agent);
            }
            LogAction::Decision {
                agent,
                title,
                context,
                options,
                urgency,
                run,
            } => {
                if !["low", "normal", "high"].contains(&urgency.as_str()) {
                    bail!("urgency must be low, normal, or high (got '{urgency}')");
                }
                let title = non_empty("decision title", &title)?;
                let aid = db::agent_id(&conn, &agent)?;
                db::verify_agent_token(
                    &conn,
                    aid,
                    std::env::var("CREWDIARY_AGENT_TOKEN").ok().as_deref(),
                )?;
                if let Some(rid) = run {
                    let exists: i64 = conn.query_row(
                        "SELECT COUNT(*) FROM runs WHERE id=?1",
                        params![rid],
                        |r| r.get(0),
                    )?;
                    if exists == 0 {
                        bail!("no run #{rid} to attach this decision to");
                    }
                }
                setup::guard_text(&conn, Some(aid), "decision title", &title)?;
                setup::guard_text(&conn, Some(aid), "decision context", &context)?;
                let opts: Vec<String> = options
                    .map(|o| {
                        o.split('|')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                conn.execute(
                    "INSERT INTO decisions(agent_id, run_id, title, context, options_json, urgency, created_at)
                     VALUES (?1,?2,?3,?4,?5,?6,?7)",
                    params![
                        aid,
                        run,
                        title,
                        context,
                        serde_json::to_string(&opts)?,
                        urgency,
                        db::ts(db::now_local())
                    ],
                )?;
                let id = conn.last_insert_rowid();
                db::log_event(
                    &conn,
                    "decision_requested",
                    Some(aid),
                    None,
                    serde_json::json!({"decision_id": id, "title": title, "urgency": urgency}),
                )?;
                println!("{id}");
            }
            LogAction::Claim {
                agent,
                task,
                lease_secs,
            } => {
                setup::claim(&conn, &agent, task, lease_secs)?;
            }
            LogAction::Continue { agent, task } => {
                setup::heartbeat(&conn, &agent, task)?;
            }
            LogAction::Release {
                agent,
                task,
                tried,
                failed,
                next,
            } => {
                setup::claim_end(
                    &conn,
                    &agent,
                    task,
                    "released",
                    tried.as_deref(),
                    failed.as_deref(),
                    next.as_deref(),
                )?;
            }
            LogAction::Stuck {
                agent,
                task,
                tried,
                failed,
                next,
            } => {
                setup::claim_end(
                    &conn,
                    &agent,
                    task,
                    "stuck",
                    tried.as_deref(),
                    failed.as_deref(),
                    next.as_deref(),
                )?;
            }
            LogAction::Done {
                agent,
                task,
                tried,
                failed,
                next,
            } => {
                setup::claim_end(
                    &conn,
                    &agent,
                    task,
                    "done",
                    tried.as_deref(),
                    failed.as_deref(),
                    next.as_deref(),
                )?;
            }
            LogAction::Handover {
                agent,
                task,
                tried,
                failed,
                next,
            } => {
                setup::handover(&conn, &agent, task, &tried, &failed, &next)?;
            }
        },
        Cmd::Budget { action } => match action {
            BudgetAction::Check { agent } => {
                let aid = db::agent_id(&conn, &agent)?;
                let (bt, bm): (Option<i64>, Option<f64>) = conn.query_row(
                    "SELECT daily_budget_tokens, daily_budget_money FROM agents WHERE id=?1",
                    params![aid],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                let (used_t, used_m) = db::spend_on(&conn, aid, db::today())?;
                let mut exceeded = false;
                match bt {
                    Some(cap) => {
                        println!(
                            "tokens: {used_t} / {cap} used today ({} remaining)",
                            cap - used_t
                        );
                        exceeded |= used_t > cap;
                    }
                    None => println!("tokens: {used_t} used today (no cap)"),
                }
                match bm {
                    Some(cap) => {
                        println!(
                            "money:  ${used_m:.2} / ${cap:.2} used today (${:.2} remaining)",
                            cap - used_m
                        );
                        exceeded |= used_m > cap;
                    }
                    None => println!("money:  ${used_m:.2} used today (no cap)"),
                }
                if exceeded {
                    eprintln!("{} {} is over budget for today", paint("31", "⚠"), agent);
                    return Ok(ExitCode::from(2));
                }
            }
        },
        Cmd::Plan { action } => match action {
            PlanAction::Add {
                title,
                at,
                date,
                agent,
            } => {
                let title = non_empty("plan title", &title)?;
                if let Some(t) = &at {
                    features::valid_time(t)?;
                }
                let date = date.unwrap_or_else(|| db::today().format("%Y-%m-%d").to_string());
                chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                    .with_context(|| format!("date must be YYYY-MM-DD (got '{date}')"))?;
                let (kind, aid) = match &agent {
                    Some(name) => ("agent_job", Some(db::agent_id(&conn, name)?)),
                    None => ("human", None),
                };
                conn.execute(
                    "INSERT INTO schedule_items(kind, title, date, time, agent_id, created_at)
                     VALUES (?1,?2,?3,?4,?5,?6)",
                    params![kind, title, date, at, aid, db::ts(db::now_local())],
                )?;
                let id = conn.last_insert_rowid();
                db::log_event(
                    &conn,
                    "plan_added",
                    aid,
                    None,
                    serde_json::json!({"item_id": id, "title": title, "date": date}),
                )?;
                println!("{} plan #{} added for {}", paint("32", "✓"), id, date);
            }
            PlanAction::List { date } => {
                let date = date.unwrap_or_else(|| db::today().format("%Y-%m-%d").to_string());
                let mut stmt = conn.prepare(
                    "SELECT id, kind, title, time, agent_id, done FROM schedule_items
                     WHERE date=?1 ORDER BY COALESCE(time,'99:99'), id",
                )?;
                let rows = stmt.query_map(params![date], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<i64>>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                })?;
                let mut any = false;
                for row in rows {
                    let (id, kind, title, time, aid, done) = row?;
                    any = true;
                    let who = match (kind.as_str(), aid) {
                        ("agent_job", Some(a)) => format!(" [{}]", db::agent_name(&conn, a)),
                        _ => String::new(),
                    };
                    println!(
                        "  {} #{:<3} {:<6} {}{}",
                        if done == 1 { "✓" } else { "○" },
                        id,
                        time.unwrap_or_else(|| "--:--".into()),
                        title,
                        who
                    );
                }
                if !any {
                    println!("Nothing planned for {date}. Add:  crewdiary plan add --title \"...\" --at 09:00");
                }
            }
            PlanAction::Done { id } => {
                let n = conn.execute(
                    "UPDATE schedule_items SET done=1 WHERE id=?1 AND done=0",
                    params![id],
                )?;
                if n == 0 {
                    bail!("no open plan item #{id} (missing or already done)");
                }
                db::log_event(
                    &conn,
                    "plan_done",
                    None,
                    None,
                    serde_json::json!({"item_id": id}),
                )?;
                println!("{} plan #{} done", paint("32", "✓"), id);
            }
        },
        Cmd::Journal { action } => match action {
            JournalAction::Draft { date } => journal::draft(&conn, date.as_deref())?,
            JournalAction::Show { date } => journal::show(&conn, date.as_deref())?,
            JournalAction::Approve { date } => journal::approve(&conn, date.as_deref())?,
        },
        Cmd::Guidance { action } => {
            let home = db::home_dir();
            let global = home.join("guidance.md");
            match action {
                GuidanceAction::Show { project } => {
                    let mut printed = false;
                    if global.exists() {
                        println!("# Guidance (global)\n");
                        print!("{}", std::fs::read_to_string(&global)?);
                        printed = true;
                    }
                    if let Some(p) = &project {
                        if p.is_empty()
                            || !p
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                        {
                            bail!("project name may only contain letters, numbers, '-' and '_'");
                        }
                        let pf = home.join(format!("guidance-{p}.md"));
                        if pf.exists() {
                            println!("\n# Guidance (project: {p})\n");
                            print!("{}", std::fs::read_to_string(&pf)?);
                            printed = true;
                        }
                    }
                    if !printed {
                        println!("No guidance yet. Write your standing rules once, every agent reads them:");
                        println!("  crewdiary guidance edit");
                    }
                }
                GuidanceAction::Edit => {
                    if !global.exists() {
                        std::fs::write(
                            &global,
                            "# Standing guidance\n\n\
                             Rules every agent must follow. Edit freely — agents read this at session start.\n\n\
                             - Ask before spending money or deleting anything.\n\
                             - Log every run and request a decision instead of guessing.\n",
                        )?;
                    }
                    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vi".to_string());
                    let mut parts = editor.split_whitespace();
                    let prog = parts.next().unwrap_or("vi");
                    let status = std::process::Command::new(prog)
                        .args(parts)
                        .arg(&global)
                        .status()
                        .with_context(|| format!("launching editor '{editor}'"))?;
                    if !status.success() {
                        bail!(
                            "editor exited with {status}; guidance file is at {}",
                            global.display()
                        );
                    }
                    println!("{} guidance saved: {}", paint("32", "✓"), global.display());
                }
            }
        }
        Cmd::Review { days, json } => features::review(&conn, days, json)?,
        Cmd::Report { days, json } => features::report(&conn, days, json)?,
        Cmd::Job { action } => match action {
            JobAction::Add {
                agent,
                title,
                cadence,
                at,
                budget_tokens,
            } => features::job_add(
                &conn,
                &agent,
                &title,
                &cadence,
                at.as_deref(),
                budget_tokens,
            )?,
            JobAction::List { due } => features::job_list(&conn, due)?,
            JobAction::Done { id } => features::job_done(&conn, id)?,
            JobAction::Disable { id } => features::job_set_enabled(&conn, id, false)?,
            JobAction::Enable { id } => features::job_set_enabled(&conn, id, true)?,
        },
        Cmd::Dump { text, voice } => {
            let actor = team::current_actor(&conn)?;
            team::require_write(&actor, "Brain dump")?;
            if let Some(file) = voice {
                voice::add(&conn, &file)?;
            } else {
                let raw = non_empty("brain dump", &text.join(" "))?;
                let c = dump::capture(&conn, &raw, "text")?;
                println!(
                    "{} captured → plan #{} · {}{} · {}",
                    paint("32", "🧠"),
                    c.id,
                    c.date,
                    c.time.map(|t| format!(" {t}")).unwrap_or_default(),
                    c.title
                );
            }
        }
        Cmd::Mobile { action } => match action {
            MobileAction::Pair {
                label,
                allow_decide,
            } => {
                let actor = team::current_actor(&conn)?;
                if !actor.can_approve() {
                    bail!("only boss/admin can pair a phone");
                }
                mobile::pair(&conn, &label, allow_decide)?
            }
            MobileAction::Serve { lan, port } => mobile::serve(mobile::MobileOpts {
                lan,
                port,
                once: false,
            })?,
            MobileAction::Devices => mobile::devices(&conn)?,
            MobileAction::Revoke { id } => {
                let actor = team::current_actor(&conn)?;
                if !actor.can_approve() {
                    bail!("only boss/admin can revoke a phone");
                }
                mobile::revoke(&conn, id)?
            }
        },
        Cmd::Tunnel { action } => match action {
            TunnelAction::Guide { port } => tunnel::guide(port),
            TunnelAction::Status => tunnel::status(&conn)?,
            TunnelAction::Serve { port } => tunnel::serve(port, false)?,
        },
        Cmd::Hook {
            source,
            agent,
            timeout,
        } => {
            let code = hook::run(&conn, &source, agent.as_deref(), timeout)?;
            return Ok(ExitCode::from(code as u8));
        }
        Cmd::Gate { action } => {
            // Human-only: an agent must not widen its own gate.
            let actor = team::current_actor(&conn)?;
            if !actor.can_approve() {
                bail!("only boss/admin can change gate settings");
            }
            match action {
                None | Some(GateAction::Show) => hook::gate_show(&conn)?,
                Some(GateAction::Patterns { add, reset }) => {
                    hook::gate_patterns(&conn, add.as_deref(), reset)?
                }
                Some(GateAction::Timeout { secs }) => hook::gate_set_timeout(&conn, secs)?,
            }
        }
        Cmd::Voice { action } => match action {
            VoiceAction::Add { file } => {
                let actor = team::current_actor(&conn)?;
                team::require_write(&actor, "Voice dump")?;
                voice::add(&conn, &file)?
            }
            VoiceAction::Watch {
                folder,
                once,
                interval,
            } => voice::watch(&conn, &folder, once, interval)?,
            VoiceAction::Config { transcribe_cmd } => voice::config(&conn, transcribe_cmd)?,
            VoiceAction::Status => voice::status(&conn)?,
        },
        Cmd::Team { action } => match action {
            TeamAction::Add { name, role } => team::add(&conn, &name, &role)?,
            TeamAction::List => team::list(&conn)?,
            TeamAction::Role { name, role } => team::set_role(&conn, &name, &role)?,
            TeamAction::Disable { name } => team::set_disabled(&conn, &name, true)?,
            TeamAction::Enable { name } => team::set_disabled(&conn, &name, false)?,
            TeamAction::Token { name } => team::reissue_token(&conn, &name)?,
            TeamAction::Own { agent, user } => team::own_agent(&conn, &agent, &user)?,
            TeamAction::Whoami => team::whoami(&conn)?,
        },
        Cmd::Notify { action } => match action {
            NotifyAction::On => notify::set_enabled(&conn, true)?,
            NotifyAction::Off => notify::set_enabled(&conn, false)?,
            NotifyAction::Status => notify::status(&conn),
            NotifyAction::Test => notify::test(&conn)?,
        },
        Cmd::Widget {
            out,
            watch,
            serve,
            port,
            term,
            once,
            interval,
        } => widget::run(
            &conn,
            widget::WidgetOpts {
                out,
                watch,
                serve,
                port,
                term,
                once,
                interval,
            },
        )?,
        Cmd::Connect { action } => match action {
            None => connect::wizard(&conn)?,
            Some(ConnectAction::List) => connect::list(&conn)?,
            Some(ConnectAction::Add {
                tool,
                name,
                autonomy,
                budget_tokens,
                budget_money,
                write_to,
                rotate_token,
            }) => connect::connect(
                &conn,
                &tool,
                connect::ConnectOpts {
                    name,
                    autonomy,
                    budget_tokens,
                    budget_money,
                    write_to,
                    rotate_token,
                },
            )?,
            Some(ConnectAction::Test { agent }) => connect::test(&conn, &agent)?,
            Some(ConnectAction::Revoke { agent }) => connect::revoke(&conn, &agent)?,
            Some(ConnectAction::Snippet { tool, name }) => {
                connect::snippet(&tool, name.as_deref())?
            }
        },
        Cmd::Link { action } => match action {
            LinkAction::Add { kind, path } => connect::link_add(&conn, &kind, &path)?,
            LinkAction::List => connect::link_list(&conn)?,
            LinkAction::Sync => {
                let n = connect::link_sync_all(&conn)?;
                println!("{} synced {n} item(s) from linked things", paint("32", "✓"));
            }
            LinkAction::Remove { id } => connect::link_remove(&conn, id)?,
        },
        Cmd::Daemon { action } => match action {
            DaemonAction::Start {
                interval,
                webhook,
                webhook_port,
            } => daemon::start(interval, webhook, webhook_port)?,
            DaemonAction::Stop => daemon::stop()?,
            DaemonAction::Status => daemon::status()?,
            DaemonAction::Run {
                interval,
                webhook,
                webhook_port,
            } => daemon::run(interval, webhook, webhook_port)?,
            DaemonAction::InstallGuide => daemon::install_guide(),
        },
        Cmd::Mcp { agent } => mcp::serve(&conn, &agent)?,
        Cmd::Assign {
            agent,
            title,
            due,
            at,
            priority,
        } => {
            let title = non_empty("task title", &title.join(" "))?;
            if !["low", "normal", "high"].contains(&priority.as_str()) {
                bail!("priority must be low, normal, or high");
            }
            if let Some(t) = &at {
                features::valid_time(t)?;
            }
            let date = due.unwrap_or_else(|| db::today().format("%Y-%m-%d").to_string());
            chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                .with_context(|| format!("due must be YYYY-MM-DD (got '{date}')"))?;
            let aid = db::agent_id(&conn, &agent)?;
            let actor = team::current_actor(&conn)?;
            team::require_agent_access(&conn, &actor, aid)?;
            conn.execute(
                "INSERT INTO schedule_items(kind,title,date,time,agent_id,created_at,priority,assigned_by,status)
                 VALUES ('agent_job',?1,?2,?3,?4,?5,?6,'boss','open')",
                params![title, date, at, aid, db::ts(db::now_local()), priority],
            )?;
            let id = conn.last_insert_rowid();
            db::log_event(
                &conn,
                "task_assigned",
                Some(aid),
                None,
                serde_json::json!({"item_id": id, "title": title, "date": date, "priority": priority}),
            )?;
            println!(
                "{} assigned #{} to {} ({}, {}): {}",
                paint("32", "✓"),
                id,
                agent,
                date,
                priority,
                db::clean_line(&title)
            );
            println!("  {agent} sees it in its task list at session start.");
        }
        Cmd::Task { action } => match action {
            TaskAction::List { agent } => {
                let filter = match &agent {
                    Some(name) => Some(db::agent_id(&conn, name)?),
                    None => None,
                };
                let mut stmt = conn.prepare(
                    "SELECT s.id, s.date, s.time, s.title, s.priority, s.agent_id, s.assigned_by
                     FROM schedule_items s
                     WHERE s.done=0 AND s.status!='cancelled'
                       AND (?1 IS NULL OR s.agent_id=?1)
                     ORDER BY CASE s.priority WHEN 'high' THEN 0 WHEN 'normal' THEN 1 ELSE 2 END,
                              s.date, COALESCE(s.time,'99:99')",
                )?;
                let rows = stmt
                    .query_map(params![filter], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, String>(4)?,
                            r.get::<_, Option<i64>>(5)?,
                            r.get::<_, Option<String>>(6)?,
                        ))
                    })?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                if rows.is_empty() {
                    println!("No open tasks. Assign:  crewdiary assign <agent> \"task\"");
                }
                for (id, date, time, title, priority, aid, by) in rows {
                    let who = aid
                        .map(|a| db::agent_name(&conn, a))
                        .unwrap_or_else(|| "you".into());
                    println!(
                        "  #{} {:<14} {} {} [{}{}] {}",
                        id,
                        who,
                        date,
                        time.as_deref().unwrap_or("--:--"),
                        priority,
                        if by.as_deref() == Some("boss") {
                            " · assigned"
                        } else {
                            ""
                        },
                        db::clean_line(&title)
                    );
                }
            }
            TaskAction::Reassign { id, agent } => {
                let aid = db::agent_id(&conn, &agent)?;
                let n = conn.execute(
                    "UPDATE schedule_items SET agent_id=?1, kind='agent_job', assigned_by='boss'
                     WHERE id=?2 AND done=0 AND status!='cancelled'",
                    params![aid, id],
                )?;
                if n == 0 {
                    bail!("no open task #{id}");
                }
                db::log_event(
                    &conn,
                    "task_reassigned",
                    Some(aid),
                    None,
                    serde_json::json!({"item_id": id, "to": agent}),
                )?;
                println!("{} task #{} → {}", paint("32", "✓"), id, agent);
            }
            TaskAction::Reschedule { id, date, at } => {
                if date.is_none() && at.is_none() {
                    bail!("give --date YYYY-MM-DD and/or --at HH:MM");
                }
                if let Some(d) = &date {
                    chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d")
                        .with_context(|| format!("date must be YYYY-MM-DD (got '{d}')"))?;
                    conn.execute(
                        "UPDATE schedule_items SET date=?1 WHERE id=?2",
                        params![d, id],
                    )?;
                }
                if let Some(t) = &at {
                    features::valid_time(t)?;
                    conn.execute(
                        "UPDATE schedule_items SET time=?1 WHERE id=?2",
                        params![t, id],
                    )?;
                }
                db::log_event(
                    &conn,
                    "task_rescheduled",
                    None,
                    None,
                    serde_json::json!({"item_id": id, "date": date, "at": at}),
                )?;
                println!("{} task #{} rescheduled", paint("32", "✓"), id);
            }
            TaskAction::Priority { id, level } => {
                if !["low", "normal", "high"].contains(&level.as_str()) {
                    bail!("priority must be low, normal, or high");
                }
                let n = conn.execute(
                    "UPDATE schedule_items SET priority=?1 WHERE id=?2",
                    params![level, id],
                )?;
                if n == 0 {
                    bail!("no task #{id}");
                }
                println!("{} task #{} priority {}", paint("32", "✓"), id, level);
            }
            TaskAction::Cancel { id } => {
                let n = conn.execute(
                    "UPDATE schedule_items SET status='cancelled' WHERE id=?1 AND done=0",
                    params![id],
                )?;
                if n == 0 {
                    bail!("no open task #{id}");
                }
                db::log_event(
                    &conn,
                    "task_cancelled",
                    None,
                    None,
                    serde_json::json!({"item_id": id}),
                )?;
                println!(
                    "{} task #{} cancelled (kept in ledger history)",
                    paint("32", "✓"),
                    id
                );
            }
            TaskAction::Done { id } => {
                let n = conn.execute(
                    "UPDATE schedule_items SET done=1, status='done' WHERE id=?1 AND done=0",
                    params![id],
                )?;
                if n == 0 {
                    bail!("no open task #{id}");
                }
                println!("{} task #{} done", paint("32", "✓"), id);
            }
            TaskAction::Claims => setup::list_claims(&conn)?,
            TaskAction::ForceRelease { id } => setup::force_release(&conn, id)?,
            TaskAction::Handover { id } => setup::handover_show(&conn, id)?,
            TaskAction::HandoverDecide { id } => setup::handover_decide(&conn, id)?,
        },
        Cmd::Schedule { action } => {
            match action {
                ScheduleAction::Add { text } => {
                    // Reuse brain-dump parsing by delegating to dump logic:
                    // "09:00 dentist" / "dentist tomorrow 9am" both land in plan.
                    let raw = non_empty("schedule entry", &text.join(" "))?;
                    let lower = raw.to_lowercase();
                    let mut date = db::today();
                    let mut title = raw.clone();
                    if lower.contains("tomorrow") {
                        date += chrono::Duration::days(1);
                        title = title.replace("tomorrow", "").replace("Tomorrow", "");
                    }
                    let mut time: Option<String> = None;
                    let mut kept: Vec<String> = Vec::new();
                    let words: Vec<&str> = title.split_whitespace().collect();
                    let mut i = 0;
                    while i < words.len() {
                        let w = words[i];
                        let lw = w.to_lowercase();
                        let (core, suffix) = if let Some(c) = lw.strip_suffix("pm") {
                            (c.to_string(), Some("pm"))
                        } else if let Some(c) = lw.strip_suffix("am") {
                            (c.to_string(), Some("am"))
                        } else {
                            (lw.clone(), None)
                        };
                        let parts: Vec<&str> = core.split(':').collect();
                        let parsed = if parts.len() == 2 {
                            match (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
                                (Ok(h), Ok(m)) if h < 24 && m < 60 => Some((h, m)),
                                _ => None,
                            }
                        } else if parts.len() == 1 && suffix.is_some() {
                            parts[0]
                                .parse::<u32>()
                                .ok()
                                .filter(|h| (1..=12).contains(h))
                                .map(|h| (h, 0))
                        } else {
                            None
                        };
                        if let Some((mut h, m)) = parsed {
                            if suffix == Some("pm") && h < 12 {
                                h += 12;
                            }
                            if suffix == Some("am") && h == 12 {
                                h = 0;
                            }
                            time = Some(format!("{h:02}:{m:02}"));
                        } else {
                            kept.push(w.to_string());
                        }
                        i += 1;
                    }
                    let title = non_empty("schedule entry", &kept.join(" "))?;
                    let date_s = date.format("%Y-%m-%d").to_string();
                    conn.execute(
                    "INSERT INTO schedule_items(kind,title,date,time,created_at,assigned_by,status)
                     VALUES ('human',?1,?2,?3,?4,'boss','open')",
                    params![title, date_s, time, db::ts(db::now_local())],
                )?;
                    let id = conn.last_insert_rowid();
                    db::log_event(
                        &conn,
                        "schedule_added",
                        None,
                        None,
                        serde_json::json!({"item_id": id, "title": title, "date": date_s, "time": time}),
                    )?;
                    println!(
                        "{} scheduled #{} · {}{} · {} — brief/widget/daemon will remind you",
                        paint("32", "⏰"),
                        id,
                        date_s,
                        time.as_ref().map(|t| format!(" {t}")).unwrap_or_default(),
                        db::clean_line(&title)
                    );
                }
                ScheduleAction::List { date } => {
                    let date = date.unwrap_or_else(|| db::today().format("%Y-%m-%d").to_string());
                    let mut stmt = conn.prepare(
                        "SELECT id, time, title, done FROM schedule_items
                     WHERE date=?1 AND kind='human' AND status!='cancelled'
                     ORDER BY COALESCE(time,'99:99'), id",
                    )?;
                    let rows = stmt
                        .query_map(params![date], |r| {
                            Ok((
                                r.get::<_, i64>(0)?,
                                r.get::<_, Option<String>>(1)?,
                                r.get::<_, String>(2)?,
                                r.get::<_, i64>(3)?,
                            ))
                        })?
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    if rows.is_empty() {
                        println!("Nothing scheduled {date}. Add:  crewdiary schedule add \"09:00 dentist\"");
                    }
                    for (id, time, title, done) in rows {
                        println!(
                            "  {} #{} {} {}",
                            if done == 1 { "✓" } else { "○" },
                            id,
                            time.as_deref().unwrap_or("--:--"),
                            db::clean_line(&title)
                        );
                    }
                }
            }
        }
        Cmd::Doctor => features::doctor(&conn)?,
        Cmd::Export { file } => features::export(&conn, &file)?,
        Cmd::Freeze => {
            engine::set_freeze(&conn, true, "boss")?;
            println!("⛔ FREEZE on — every agent tool call is blocked until `crewdiary unfreeze`.");
        }
        Cmd::Unfreeze => {
            engine::set_freeze(&conn, false, "boss")?;
            println!("✓ Freeze lifted — crew can work again.");
        }
        Cmd::Precedent { action } => {
            match action {
                PrecedentAction::List => {
                    for r in engine::list_precedents(&conn)? {
                        println!(
                            "#{} [{}] {} → {} ({} hits{})",
                            r["id"],
                            r["agent"],
                            r["pattern"],
                            r["action"],
                            r["hits"],
                            if r["active"].as_bool().unwrap_or(false) {
                                ""
                            } else {
                                ", revoked"
                            }
                        );
                    }
                }
                PrecedentAction::Add {
                    pattern,
                    action,
                    agent,
                } => {
                    let aid = match &agent {
                        Some(n) => Some(db::agent_id(&conn, n)?),
                        None => None,
                    };
                    let id = engine::add_precedent(&conn, aid, &pattern, &action, "boss")?;
                    println!("✓ precedent #{id}: \"{pattern}\" → {action} (soft gates only, diary-stamped)");
                }
                PrecedentAction::Revoke { id } => {
                    engine::revoke_precedent(&conn, id, "boss")?;
                    println!("✓ precedent #{id} revoked");
                }
                PrecedentAction::Consolidate { dry_run } => {
                    engine::ensure_tables(&conn)?;
                    let mut stmt = conn.prepare(
                        "SELECT id, agent_id, pattern, action, active, hits FROM precedent_rules ORDER BY id",
                    )?;
                    let rules: Vec<precedent::Rule> = stmt
                        .query_map([], |r| {
                            Ok(precedent::Rule {
                                id: r.get(0)?,
                                agent_id: r.get(1)?,
                                pattern: r.get(2)?,
                                action: if r.get::<_, String>(3)? == "reject" {
                                    precedent::Action::Reject
                                } else {
                                    precedent::Action::Approve
                                },
                                active: r.get::<_, i64>(4)? != 0,
                                hits: r.get(5)?,
                                created_at_epoch: 0,
                            })
                        })?
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    let proposals = precedent::plan_consolidation(&rules);
                    if proposals.is_empty() {
                        println!("Precedent book is tidy — no consolidation proposals.");
                    }
                    for p in &proposals {
                        println!("· {p:?}");
                    }
                    if !dry_run && !proposals.is_empty() {
                        println!("Dry-run only in this version: review proposals, revoke with `crewdiary precedent revoke <id>`.");
                    }
                }
            }
        }
        Cmd::ReportCard { file } => {
            let png = engine::report_card_png(&conn)?;
            std::fs::write(&file, &png)?;
            println!("✓ report card → {file} ({} KB)", png.len() / 1024);
        }
        Cmd::Backup { file } => {
            let n = engine::backup_zip(&conn, std::path::Path::new(&file))?;
            println!("✓ backup → {file} ({} KB)", n / 1024);
        }
        Cmd::Search { query } => {
            for r in engine::search_diary(&conn, &query)? {
                println!(
                    "{} [{}] {} {}",
                    r["ts"],
                    r["kind"],
                    r["agent"],
                    db::clean_line(r["payload"].as_str().unwrap_or(""))
                );
            }
        }
        Cmd::Import { file } => features::import(&conn, &file)?,
        Cmd::App { port, no_open } => app::run(&conn, port, no_open)?,
        Cmd::SetupPrompt => setup::print_setup_prompt(),
        Cmd::Setup { yes, undo } => setup::setup(&conn, yes, undo)?,
        Cmd::Hands { action } => {
            let code = match action {
                HandsAction::Run {
                    instruction,
                    ask_here,
                    timeout,
                } => hands::run(&instruction, ask_here, timeout)?,
                HandsAction::Demo { ask_here } => hands::demo(ask_here)?,
                HandsAction::Apps => {
                    hands::apps();
                    0
                }
                HandsAction::Kill => {
                    hands::kill(true)?;
                    0
                }
                HandsAction::Unkill => {
                    hands::kill(false)?;
                    0
                }
                HandsAction::Audit => {
                    hands::audit_tail();
                    0
                }
                HandsAction::Doctor => {
                    hands::doctor();
                    0
                }
                HandsAction::Snapshot { json } => {
                    if json {
                        println!("{}", hands::snapshot_json());
                    } else {
                        hands::apps();
                    }
                    0
                }
                HandsAction::Act {
                    selector,
                    ref_id,
                    kind,
                    text,
                    ask_here,
                    timeout,
                    json,
                } => hands::act_cli(
                    selector.as_deref(),
                    ref_id.as_deref(),
                    &kind,
                    text.as_deref(),
                    ask_here,
                    timeout,
                    json,
                )?,
            };
            return Ok(ExitCode::from(code as u8));
        }
        Cmd::Pair {
            label,
            scope,
            port,
            action,
        } => match action {
            None => setup::pair(&conn, &label, &scope, port)?,
            Some(PairAction::New { label, scope, port }) => {
                setup::pair(&conn, &label, &scope, port)?
            }
            Some(PairAction::List) => setup::pair_list(&conn)?,
            Some(PairAction::Scope { id, scope }) => setup::pair_scope(&conn, id, &scope)?,
            Some(PairAction::Revoke { id }) => setup::pair_revoke(&conn, id)?,
        },
        Cmd::Proof { action } => match action {
            ProofAction::Freeze {
                decision,
                criteria,
                revise,
            } => {
                let actor = team::current_actor(&conn)?;
                team::require_approve(&actor)?;
                let parsed: Vec<proof::Criterion> = criteria
                    .iter()
                    .map(|c| {
                        let (label, text) = c.split_once('|').unwrap_or((c.as_str(), c.as_str()));
                        proof::Criterion {
                            label: label.trim().to_string(),
                            text: text.trim().to_string(),
                        }
                    })
                    .collect();
                proof::freeze_criteria(&conn, decision, parsed, revise, &actor.name)?;
                println!(
                    "{} criteria frozen on decision #{} — done must now prove itself",
                    paint("32", "✓"),
                    decision
                );
            }
            ProofAction::Capture {
                label,
                decision,
                run,
                command,
            } => {
                let (id, exit) = proof::capture(&conn, &label, decision, run, &command)?;
                println!(
                    "{} receipt #{} label '{}' exit {} ({})",
                    paint("32", "✓"),
                    id,
                    label,
                    exit,
                    if exit == 0 { "PASS" } else { "FAIL" }
                );
                if exit != 0 {
                    return Ok(ExitCode::from(2));
                }
            }
            ProofAction::Check { decision, max_age } => {
                if !proof::print_check(&conn, decision, max_age)? {
                    return Ok(ExitCode::from(2));
                }
            }
        },
        Cmd::Statusline { width, agent } => {
            let pending: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM decisions WHERE status='pending'",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let high: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM decisions WHERE status='pending' AND urgency='high'",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let oldest: Option<String> = conn
                .query_row(
                    "SELECT MIN(created_at) FROM decisions WHERE status='pending'",
                    [],
                    |r| r.get(0),
                )
                .ok()
                .flatten();
            let age = oldest
                .and_then(|t| chrono::NaiveDateTime::parse_from_str(&t, "%Y-%m-%d %H:%M:%S").ok())
                .map(|dt| (db::now_local().naive_local() - dt).num_minutes().max(0) as u64);
            let trust = agent.as_ref().and_then(|name| {
                let aid = db::agent_id(&conn, name).ok()?;
                let autonomy: String = conn
                    .query_row(
                        "SELECT autonomy FROM agents WHERE id=?1",
                        params![aid],
                        |r| r.get(0),
                    )
                    .ok()?;
                let level = engine::trust(&conn, aid, &autonomy)["level"]
                    .as_str()?
                    .to_string();
                statusline::TrustLevel::from_engine_str(&level)
            });
            let input = statusline::StatusInput {
                pending_verdicts: pending as u32,
                high_urgency_pending: high as u32,
                oldest_pending_age_mins: age,
                trust,
                frozen: engine::frozen(&conn),
                agent_name: agent.clone(),
            };
            println!(
                "{}",
                match width {
                    Some(w) => statusline::render_compact(&input, w),
                    None => statusline::render(&input),
                }
            );
        }
        Cmd::Telegram { decision, dry_run } => {
            let (title, context, urgency): (String, String, String) = conn
                .query_row(
                    "SELECT title, context, urgency FROM decisions WHERE id=?1",
                    params![decision],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .with_context(|| format!("no decision #{decision}"))?;
            telegram::send_card(
                decision,
                &db::clean(&title),
                &db::clean(&context),
                &urgency,
                dry_run,
            )?;
        }
        Cmd::Answered { action } => match action {
            AnsweredAction::Check {
                question,
                scope,
                json,
            } => {
                let answers = answered::load_answers(&conn)?;
                let v = answered::check(&question, &answers, &scope, 90);
                if json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "verdict": v.verdict,
                            "score": (v.score * 1000.0).round() / 1000.0,
                            "action": v.action,
                            "match": v.matched.as_ref().map(|m| serde_json::json!({
                                "handle": m.handle, "question": m.question,
                                "answer": m.answer, "scope": m.scope, "date": m.date,
                            })),
                        })
                    );
                } else {
                    println!("{} ({:.3}) — {}", v.verdict, v.score, v.action);
                }
                if matches!(v.verdict, "ALREADY_ANSWERED" | "STALE") {
                    return Ok(ExitCode::from(2));
                }
            }
            AnsweredAction::Add {
                question,
                answer,
                scope,
                words,
                supersedes,
            } => {
                answered::capture(
                    &conn,
                    &question,
                    &answer,
                    &scope,
                    &words,
                    supersedes.as_deref(),
                )?;
                println!(
                    "{} answer captured [{scope}] — never ask twice",
                    paint("32", "✓")
                );
            }
            AnsweredAction::List => {
                for a in answered::load_answers(&conn)? {
                    let mark = if a.superseded { " (superseded)" } else { "" };
                    println!(
                        "[{}] {} -> {}{}  ({})",
                        a.scope,
                        db::clean(&a.question),
                        db::clean(&a.answer),
                        mark,
                        a.handle
                    );
                }
            }
            AnsweredAction::Hook { scope } => {
                use std::io::Read;
                let mut input = String::new();
                std::io::stdin()
                    .take(1024 * 1024)
                    .read_to_string(&mut input)?;
                let payload: serde_json::Value =
                    serde_json::from_str(input.trim()).unwrap_or_else(|_| serde_json::json!({}));
                let (code, msg) = answered::hook_ask_gate(&conn, &payload, &scope)?;
                if !msg.is_empty() {
                    eprintln!("{msg}");
                }
                if code != 0 {
                    return Ok(ExitCode::from(2));
                }
            }
        },
        Cmd::Scar { action } => match action {
            ScarAction::Detect { text } => {
                println!(
                    "{}",
                    if scar::is_correction(&text) {
                        "CORRECTION"
                    } else {
                        "NOT_CORRECTION"
                    }
                );
            }
            ScarAction::Record {
                correction,
                pattern,
                words,
                supersedes,
            } => {
                let trap = scar::record(&conn, &correction, &pattern, &words, supersedes)?;
                println!(
                    "{} scar recorded [{trap}] — correct once, never twice",
                    paint("32", "✓")
                );
            }
            ScarAction::Check { action } => {
                let (code, msg) = scar::check_action(&conn, &action)?;
                if code != 0 {
                    eprintln!("{msg}");
                    return Ok(ExitCode::from(2));
                }
                println!("no scar fires — allowed");
            }
            ScarAction::List => {
                for s in scar::load(&conn)? {
                    let mark = if s.superseded { " (superseded)" } else { "" };
                    println!(
                        "#{} [{}] {}{}",
                        s.id,
                        s.trap,
                        db::clean(&s.correction),
                        mark
                    );
                }
            }
        },
        Cmd::Shift { action } => {
            match action {
                ShiftAction::Make {
                    data,
                    out,
                    ttl_hours,
                } => {
                    let raw = std::fs::read_to_string(&data)
                        .with_context(|| format!("reading {data}"))?;
                    let value: serde_json::Value = serde_json::from_str(&raw)
                        .with_context(|| format!("{data} is not valid JSON"))?;
                    let packet = shift::record_packet(&conn, &value, ttl_hours)?;
                    std::fs::write(&out, shift::render_md(&packet))
                        .with_context(|| format!("writing {out}"))?;
                    std::fs::write(
                        format!("{out}.json"),
                        serde_json::to_string_pretty(&packet)?,
                    )?;
                    println!(
                        "{} handoff packet written: {out} (+ {out}.json)",
                        paint("32", "✓")
                    );
                }
                ShiftAction::Ack { packet, readback } => {
                    // `shift make --out handoff.md` writes handoff.md + handoff.md.json;
                    // accept either path so the .md never traps the receiver.
                    let json_sibling = format!("{packet}.json");
                    let packet_path = if std::path::Path::new(&json_sibling).exists()
                        && serde_json::from_str::<serde_json::Value>(
                            &std::fs::read_to_string(&packet).unwrap_or_default(),
                        )
                        .is_err()
                    {
                        json_sibling
                    } else {
                        packet.clone()
                    };
                    let raw = std::fs::read_to_string(&packet_path)
                        .with_context(|| format!("reading {packet_path}"))?;
                    let value: serde_json::Value = serde_json::from_str(&raw).with_context(|| {
                    format!("{packet_path} is not valid JSON — ack the .md.json packet from shift make")
                })?;
                    let (ok, reason) = shift::ack(&value, &readback);
                    println!("{}", serde_json::json!({ "ack": ok, "reason": reason }));
                    if !ok {
                        return Ok(ExitCode::from(2));
                    }
                }
            }
        }
        Cmd::Diet { root, budget, out } => {
            let report = diet::build_model(std::path::Path::new(&root), budget);
            if let Some(path) = &out {
                std::fs::write(path, &report.model).with_context(|| format!("writing {path}"))?;
            }
            println!("{}", report.model);
            println!(
                "\n[context-diet] est. tokens: full re-read ~{}, model ~{}, saved ~{} (estimate only, chars/4 — not a measured bill)",
                report.est_tokens_full, report.est_tokens_model, report.est_tokens_saved
            );
            db::log_event(
                &conn,
                "world_model_built",
                None,
                Some(&root),
                serde_json::json!({
                    "files": report.files,
                    "est_tokens_saved": report.est_tokens_saved,
                    "estimate": true,
                }),
            )?;
        }
        Cmd::Provider { action } => match action {
            ProviderAction::List { json } => {
                let state = provider::state_json(&conn)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&state)?);
                } else {
                    for t in state["tools"].as_array().cloned().unwrap_or_default() {
                        let cur = &t["current"];
                        if cur.is_null() {
                            println!(
                                "  {:<14} not found / no provider yet ({})",
                                t["name"].as_str().unwrap_or(""),
                                t["config_label"].as_str().unwrap_or("")
                            );
                        } else {
                            println!(
                                "  {:<14} {} · {} · key {} · quota unknown",
                                t["name"].as_str().unwrap_or(""),
                                cur["provider"].as_str().unwrap_or(""),
                                cur["model"].as_str().unwrap_or(""),
                                cur["masked"].as_str().unwrap_or("—")
                            );
                        }
                    }
                    let preset_rows = state["presets"].as_array().cloned().unwrap_or_default();
                    let presets: Vec<&str> = preset_rows
                        .iter()
                        .filter_map(|p| p["id"].as_str())
                        .collect();
                    println!("\nPresets: {}", presets.join(", "));
                    println!("Switch (boss): CREWDIARY_PROVIDER_KEY=… crewdiary provider switch <tool> <preset>");
                    println!("Request (agent): crewdiary provider request --agent <name> <tool> <preset>");
                }
            }
            ProviderAction::Import => {
                let actor = team::current_actor(&conn)?;
                team::require_approve(&actor)?;
                let out = provider::import_existing(&conn, &actor.name)?;
                println!(
                    "{} imported {} existing config(s) as default — nothing overwritten, keys masked",
                    paint("32", "✓"),
                    out["count"].as_i64().unwrap_or(0)
                );
            }
            ProviderAction::Switch {
                tool,
                preset,
                model,
                endpoint,
                dry_run,
            } => {
                let actor = team::current_actor(&conn)?;
                team::require_approve(&actor)?;
                let preview = provider::preview_switch(
                    &conn,
                    &tool,
                    &preset,
                    model.as_deref(),
                    endpoint.as_deref(),
                )?;
                for line in preview["diff"].as_array().cloned().unwrap_or_default() {
                    let mark = match line["kind"].as_str() {
                        Some("del") => "-",
                        Some("add") => "+",
                        _ => " ",
                    };
                    println!("{mark} {}", line["text"].as_str().unwrap_or(""));
                }
                println!(
                    "Precedent: you approved this {}× · quota unknown (Phase 2)",
                    preview["precedent"].as_i64().unwrap_or(0)
                );
                if dry_run {
                    println!("Dry run — nothing changed.");
                } else {
                    let key = std::env::var("CREWDIARY_PROVIDER_KEY").unwrap_or_default();
                    let out = provider::execute_switch(
                        &conn,
                        &tool,
                        &preset,
                        model.as_deref(),
                        endpoint.as_deref(),
                        &key,
                        &actor.name,
                    )?;
                    println!("{} switched {} → {} (backup saved, diary receipt written, key never in diary)",
                        paint("32", "✓"), tool,
                        out["provider"].as_str().unwrap_or(&preset));
                }
            }
            ProviderAction::Request {
                agent,
                tool,
                preset,
                model,
                endpoint,
                reason,
            } => {
                if let Ok(aid) = db::agent_id(&conn, &agent) {
                    db::verify_agent_token(
                        &conn,
                        aid,
                        std::env::var("CREWDIARY_AGENT_TOKEN").ok().as_deref(),
                    )?;
                }
                let id = provider::request_switch(
                    &conn,
                    &agent,
                    &tool,
                    &preset,
                    model.as_deref(),
                    endpoint.as_deref(),
                    &reason,
                )?;
                println!("{} switch request #{} waiting in Decide — the boss approves, agents never self-switch",
                    paint("32", "✓"), id);
            }
            ProviderAction::Undo { tool } => {
                let actor = team::current_actor(&conn)?;
                team::require_approve(&actor)?;
                provider::undo(&conn, &tool, &actor.name)?;
                println!(
                    "{} {} restored from pre-switch backup (diary receipt written)",
                    paint("32", "✓"),
                    tool
                );
            }
        },
        Cmd::Demo { action } => match action {
            DemoAction::Seed { force } => demo::seed(&conn, force)?,
        },
    }
    Ok(ExitCode::SUCCESS)
}
