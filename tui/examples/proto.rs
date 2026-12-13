//! Throwaway prototype of the workspace TUI: board + inbox of workspaces, workspace view with a
//! fake conversation, tasks and timeline. Fake data, scripted events, no Claude, no file, no gh.
//! Built on the real components and theme so it looks like the TUI. `cargo run --example proto`.
//!
//! Architecture under test:
//! - `Model`: plain data. Every user action changes it at once (optimistic), with a `pending`
//!   mark until a fake gh call settles; a failure reverts it.
//! - `View` + back stack: `↵` pushes, `esc` pops. One cursor per list, kept by item id, so a
//!   list that changed while away still puts the cursor back on the same item.
//! - `Op`: undoable actions, one global undo / redo stack.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use ratatui::{
    DefaultTerminal, Frame,
    buffer::Buffer,
    crossterm::{
        event::{
            self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
            KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
        },
        execute,
    },
    layout::{Constraint, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, StatefulWidget, Widget, Wrap},
};
use unicode_width::UnicodeWidthStr;
use whackagent::{
    components::{
        Badge, Dialog, Emphasis, Link, List, ListLine, ListMove, NavBar, Panel, PlacedLink, Row, Scroll,
        Shortcut, Tab, TabBar, TabScroll, TabState, Toolbar,
    },
    hyperlinks,
    theme::{ProjectHue, Tone, colors, glyphs, spacing, styles},
};

const FRAME: Duration = Duration::from_millis(30);
const TICK: Duration = Duration::from_millis(100);
/// Secondary text of the validated question style (proto v11): no tone holds it yet.
const SECONDARY: Color = Color::Rgb(180, 184, 192);
const ADDED: Color = Color::Rgb(18, 41, 26);
const REMOVED: Color = Color::Rgb(51, 23, 26);
const AUTOPILOT_ICON: &str = "\u{f06a9}";
const CODE_ICON: &str = "\u{eac4}";

// ───────────────────────────── model ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idea,
    Todo,
    Running,
    Question,
    ToTest,
    ToClose,
    Done,
    Canceled,
}

impl State {
    const fn rank(self) -> u8 {
        match self {
            Self::Question => 0,
            Self::ToClose => 1,
            Self::ToTest => 2,
            Self::Running => 3,
            Self::Todo => 4,
            Self::Idea => 5,
            Self::Done => 6,
            Self::Canceled => 7,
        }
    }
    const fn needs_you(self) -> bool {
        matches!(self, Self::Question | Self::ToTest | Self::ToClose)
    }
    const fn closed(self) -> bool {
        matches!(self, Self::Done | Self::Canceled)
    }
    /// The live badge: board, inbox, workspace tasks.
    fn badge(self, frame: usize) -> Badge<'static> {
        match self {
            Self::Idea => Badge::new(glyphs::IDEA, Tone::Dim),
            Self::Todo => Badge::new(glyphs::READY, Tone::Dim),
            Self::Running => Badge::new(glyphs::spinner(frame), Tone::Running),
            Self::Question => Badge::new(glyphs::QUESTION, Tone::QuestionPulse(frame % 10)),
            Self::ToTest => Badge::new(glyphs::TO_TEST, Tone::SuccessStrong),
            Self::ToClose => Badge::new(glyphs::PULL_REQUEST, Tone::SuccessStrong),
            Self::Done => Badge::new(glyphs::FINISHED, Tone::Dim),
            Self::Canceled => Badge::new(glyphs::BLOCKED, Tone::Dim),
        }
    }
    /// The still badge of the timeline (proto v11, #205): coding `◐`, done green `✓`.
    fn history_badge(self) -> Badge<'static> {
        match self {
            Self::Running => Badge::new("◐", Tone::Running),
            Self::Question => Badge::new(glyphs::QUESTION, Tone::Question),
            Self::Done => Badge::new(glyphs::FINISHED, Tone::Success),
            other => other.badge(0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Autopilot,
    Code,
    Request,
    Grill,
    Close,
    Pr,
}

impl Kind {
    const fn icon(self) -> &'static str {
        match self {
            Self::Autopilot => AUTOPILOT_ICON,
            Self::Code => CODE_ICON,
            Self::Request => glyphs::REQUEST,
            Self::Grill => glyphs::GRILL,
            Self::Close => glyphs::CLOSE,
            Self::Pr => glyphs::PULL_REQUEST,
        }
    }
}

#[derive(Debug, Clone)]
struct Plan {
    current: String,
    next: Vec<String>,
}

#[derive(Debug, Clone)]
struct Task {
    number: u32,
    title: String,
    project: &'static str,
    state: State,
    ws: Option<String>,
    sprint: bool,
    plan: Option<Plan>,
    question: Option<String>,
    pr: Option<u32>,
    /// Shown at once, not confirmed yet: the fake gh call settles at this time.
    pending: Option<Instant>,
}

#[derive(Debug, Clone)]
struct Workspace {
    id: String,
    kind: Kind,
    title: String,
    project: &'static str,
    parent: Option<String>,
    archived: bool,
    absorbed: bool,
}

/// One line of an entry's task tree.
#[derive(Debug, Clone)]
enum Change {
    Listed(u32),
    /// The states a task went through during one command, in order.
    Moved(u32, Vec<State>),
    Created(u32),
    Removed(u32),
}

#[derive(Debug, Clone)]
struct Entry {
    id: u32,
    ws: String,
    kind: Kind,
    title: String,
    request: bool,
    changes: Vec<Change>,
    qa: Vec<(String, Option<String>)>,
}

#[derive(Debug, Clone)]
struct Model {
    tasks: Vec<Task>,
    workspaces: Vec<Workspace>,
    /// Newest first.
    timeline: Vec<Entry>,
    conversations: HashMap<String, Vec<String>>,
    next_entry: u32,
    next_ws: u32,
}

impl Model {
    fn task(&self, number: u32) -> &Task {
        self.tasks.iter().find(|t| t.number == number).unwrap_or(&self.tasks[0])
    }
    fn task_mut(&mut self, number: u32) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.number == number)
    }
    fn ws(&self, id: &str) -> &Workspace {
        self.workspaces.iter().find(|w| w.id == id).unwrap_or(&self.workspaces[0])
    }
    fn ws_mut(&mut self, id: &str) -> Option<&mut Workspace> {
        self.workspaces.iter_mut().find(|w| w.id == id)
    }
    fn kids(&self, id: &str) -> Vec<String> {
        self.workspaces
            .iter()
            .filter(|w| w.parent.as_deref() == Some(id))
            .map(|w| w.id.clone())
            .collect()
    }
    fn tree(&self, id: &str) -> Vec<String> {
        let mut all = vec![id.to_owned()];
        for kid in self.kids(id) {
            all.extend(self.tree(&kid));
        }
        all
    }
    /// The tasks a workspace holds, its sub-workspaces' included, most urgent first.
    fn tasks_of(&self, id: &str) -> Vec<u32> {
        let tree = self.tree(id);
        let mut held: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|t| t.ws.as_ref().is_some_and(|w| tree.contains(w)))
            .collect();
        held.sort_by_key(|t| (t.state.rank(), t.number));
        held.iter().map(|t| t.number).collect()
    }
    fn top_state(&self, id: &str) -> Option<State> {
        self.tasks_of(id).iter().map(|&n| self.task(n).state).min_by_key(|s| s.rank())
    }
    /// 0 needs you, 1 running, 2 waiting.
    fn level(&self, id: &str) -> u8 {
        match self.top_state(id) {
            Some(s) if s.needs_you() => 0,
            Some(State::Running) => 1,
            _ => 2,
        }
    }
    /// Chains `to` on the task's line in its workspace's latest entry: one line per task per command.
    fn advance(&mut self, ws: &str, n: u32, to: State) {
        let Some(e) = self.timeline.iter_mut().filter(|e| e.ws == ws).max_by_key(|e| e.id) else { return };
        for change in &mut e.changes {
            if let Change::Moved(m, path) = change {
                if *m == n && path.last() != Some(&to) {
                    path.push(to);
                }
            }
        }
    }

    fn push_entry(&mut self, ws: &str, kind: Kind, title: &str, request: bool, changes: Vec<Change>) -> u32 {
        self.next_entry += 1;
        let id = self.next_entry;
        self.timeline.insert(
            0,
            Entry { id, ws: ws.to_owned(), kind, title: title.to_owned(), request, changes, qa: Vec::new() },
        );
        id
    }
    fn drop_entry(&mut self, id: u32) {
        self.timeline.retain(|e| e.id != id);
    }
    /// A workspace whose tasks are all closed and that runs nothing leaves the inbox.
    fn archive_finished(&mut self) -> Vec<String> {
        let done: Vec<String> = self
            .workspaces
            .iter()
            .filter(|w| w.parent.is_none() && !w.archived)
            .filter(|w| {
                let tasks = self.tasks_of(&w.id);
                !tasks.is_empty() && tasks.iter().all(|&n| self.task(n).state.closed() && self.task(n).pending.is_none())
            })
            .map(|w| w.id.clone())
            .collect();
        for id in &done {
            if let Some(w) = self.ws_mut(id) {
                w.archived = true;
            }
        }
        done
    }
}

// ───────────────────────────── fake data ─────────────────────────────

fn task(number: u32, title: &str, project: &'static str, state: State, ws: Option<&str>, sprint: bool) -> Task {
    Task {
        number,
        title: title.to_owned(),
        project,
        state,
        ws: ws.map(str::to_owned),
        sprint,
        plan: None,
        question: None,
        pr: None,
        pending: None,
    }
}

fn plan(current: &str, next: &[&str]) -> Option<Plan> {
    Some(Plan { current: current.to_owned(), next: next.iter().map(|&s| s.to_owned()).collect() })
}

fn workspace(id: &str, kind: Kind, title: &str, project: &'static str, parent: Option<&str>) -> Workspace {
    Workspace {
        id: id.to_owned(),
        kind,
        title: title.to_owned(),
        project,
        parent: parent.map(str::to_owned),
        archived: false,
        absorbed: false,
    }
}

fn entry(id: u32, ws: &str, kind: Kind, title: &str, changes: Vec<Change>) -> Entry {
    Entry { id, ws: ws.to_owned(), kind, title: title.to_owned(), request: kind == Kind::Request, changes, qa: Vec::new() }
}

const Q201: &str = "The 4 board render snapshots moved in ways the fix explains. Regenerate them, or open the 4 diffs first?";
const Q31: &str = "The stale badge needs a color. Reuse the warning orange, or a dim gray?";

fn seed() -> Model {
    let wa = "whackagent";
    let mut tasks = vec![
        Task { plan: plan("Skip frames when nothing changed", &["Drop the 250 ms tick"]), ..task(199, "Cut TUI CPU usage", wa, State::Running, Some("W15.2"), true) },
        Task {
            plan: plan("Regenerate render snapshots", &["Full suite"]),
            question: Some(Q201.to_owned()),
            ..task(201, "Land lost inbox fixes", wa, State::Question, Some("W15.1"), true)
        },
        task(203, "Show questions in the timeline", wa, State::Todo, Some("W15"), true),
        task(204, "Restyle inbox questions", wa, State::Todo, Some("W15"), true),
        task(205, "Show task changes in the timeline", wa, State::Todo, Some("W14"), true),
        Task { pr: Some(210), ..task(42, "Add workspace registry", wa, State::ToTest, Some("W16"), true) },
        task(206, "Search the archive", wa, State::Todo, None, false),
        task(207, "Undo stack", wa, State::Idea, None, false),
        task(208, "Watch local files", wa, State::Todo, None, false),
        task(202, "Rename the inbox sections", wa, State::Canceled, None, false),
        Task { plan: plan("Show stale badge", &["Offline banner"]), ..task(31, "Offline forecast", "weathr", State::Running, Some("W17"), true) },
        task(32, "Hourly chart", "weathr", State::Todo, None, false),
        task(33, "Widget dark mode", "weathr", State::Idea, None, false),
    ];
    tasks.sort_by_key(|t| t.number);
    let mut absorbed = workspace("W14", Kind::Request, "ajoute une tâche pour l'historique", wa, Some("W15"));
    absorbed.absorbed = true;
    let mut old = workspace("W9", Kind::Code, "wa-code #188", wa, None);
    old.archived = true;
    let workspaces = vec![
        workspace("W15", Kind::Autopilot, "wa-autopilot #199-205", wa, None),
        workspace("W15.1", Kind::Code, "wa-code #201", wa, Some("W15")),
        workspace("W15.2", Kind::Code, "wa-code #199", wa, Some("W15")),
        absorbed,
        workspace("W16", Kind::Code, "wa-code #42", wa, None),
        workspace("W17", Kind::Code, "wa-code #31", "weathr", None),
        workspace("W12", Kind::Request, "Pourquoi le build iOS est lent ?", "weathr", None),
        old,
    ];
    let timeline = vec![
        Entry { qa: vec![(Q201.to_owned(), None)], ..entry(1, "W15.1", Kind::Code, "/wa-code", vec![Change::Moved(201, vec![State::Todo, State::Question])]) },
        entry(2, "W15.2", Kind::Code, "/wa-code", vec![Change::Moved(199, vec![State::Todo, State::Running])]),
        entry(3, "W15", Kind::Autopilot, "/wa-autopilot", vec![Change::Listed(199), Change::Listed(201), Change::Listed(203), Change::Listed(204), Change::Listed(205)]),
        Entry {
            qa: vec![("Dans quel sprint je la range ?".to_owned(), Some("Workspaces, après #204.".to_owned()))],
            ..entry(4, "W14", Kind::Request, "ajoute une tâche pour l'historique", vec![Change::Created(205), Change::Removed(202)])
        },
        entry(5, "W16", Kind::Pr, "PR #210", vec![Change::Listed(42)]),
        Entry {
            qa: vec![("Le registre va dans ~/.cache ou dans le repo ?".to_owned(), Some("~/.cache, il est propre à la machine.".to_owned()))],
            ..entry(6, "W16", Kind::Code, "/wa-code", vec![Change::Moved(42, vec![State::Todo, State::ToTest])])
        },
        entry(7, "W16", Kind::Grill, "/wa-task", vec![Change::Moved(42, vec![State::Idea, State::Todo])]),
        entry(8, "W17", Kind::Code, "/wa-code", vec![Change::Moved(31, vec![State::Todo, State::Running])]),
        entry(9, "W12", Kind::Request, "Pourquoi le build iOS est lent ?", Vec::new()),
    ];
    let conv = |lines: &[&str]| lines.iter().map(|&l| l.to_owned()).collect::<Vec<_>>();
    let conversations = HashMap::from([
        ("W15".to_owned(), conv(&["> /wa-autopilot #199 #201 #203 #204 #205", "", "● 5 tâches, 2 en parallèle : #199, #201.", "  #203 #204 #205 attendent un slot.", "", "● Le worker de #201 attend ta réponse."])),
        ("W15.1".to_owned(), conv(&["> /wa-code #201", "", "● Cherry-pick des 3 fixes : ok.", "● cargo test : 4 snapshots de rendu ont bougé.", "", "  The 4 board render snapshots moved in ways the fix explains.", "  Regenerate them, or open the 4 diffs first?", "", "  ❯ 1. Regenerate (recommandé)", "    2. Open the 4 diffs"])),
        ("W15.2".to_owned(), conv(&["> /wa-code #199", "", "● Mesure : 38 redraws/s à vide.", "● Skip des frames sans changement…"])),
        ("W14".to_owned(), conv(&["> ajoute une tâche pour l'historique", "", "● Dans quel sprint je la range ?", "", "> Workspaces, après #204.", "", "● Créée : #205 Show task changes in the timeline."])),
        ("W16".to_owned(), conv(&["> /wa-code #42", "", "● PR #210 ouverte. À tester."])),
        ("W17".to_owned(), conv(&["> /wa-code #31", "", "● Cache de la dernière réponse : ok", "● Badge « périmé »…"])),
        ("W12".to_owned(), conv(&["> Pourquoi le build iOS est lent ?", "", "● Le target Widgets recompile tout le module Core à chaque build."])),
    ]);
    Model { tasks, workspaces, timeline, conversations, next_entry: 100, next_ws: 18 }
}

// ───────────────────────────── navigation ─────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Item {
    Task(u32),
    Ws(String),
    Entry(u32),
}

impl Item {
    const fn kind(&self) -> u8 {
        match self {
            Self::Task(_) => 0,
            Self::Ws(_) => 1,
            Self::Entry(_) => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pane {
    Projects,
    Board,
    Inbox,
    Panel,
    Conversation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct View {
    ws: Option<String>,
    pane: Pane,
}

impl View {
    const fn home() -> Self {
        Self { ws: None, pane: Pane::Inbox }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum ListId {
    Board(&'static str),
    Inbox,
    Panel(String),
}

/// Undoable actions.
#[derive(Debug, Clone)]
enum Op {
    Cancel { before: Vec<(u32, State)>, entry: Option<u32> },
    Archive(Vec<String>),
    Move { before: Vec<(u32, Option<String>)>, to: Option<String>, entry: Option<u32> },
}

#[derive(Debug, Clone)]
enum Overlay {
    Help,
    Move { tasks: Vec<u32>, choices: Vec<Option<String>>, at: usize },
}

/// The bar over the hint bar: what waits on a key from you, else nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Prompt {
    /// Typing the query.
    Search,
    /// Query kept: `n` / `b` walk its matches.
    Found,
    /// An action with no undo, waiting for `↵`.
    Merge(Vec<u32>),
}

struct App {
    model: Model,
    view: View,
    back: Vec<View>,
    cursors: HashMap<ListId, Item>,
    scrolls: HashMap<ListId, Scroll>,
    tabs: TabScroll,
    picked: Vec<Item>,
    picked_in: Option<ListId>,
    undo: Vec<Op>,
    redo: Vec<Op>,
    toast: Option<(String, bool, Instant)>,
    overlay: Option<Overlay>,
    prompt: Option<Prompt>,
    query: String,
    /// Past queries, oldest first; `recall` walks them with ↑ ↓.
    searches: Vec<String>,
    recall: Option<usize>,
    project: &'static str,
    frame: usize,
    fail_next: bool,
    started: Instant,
    script: Vec<(Duration, fn(&mut Model) -> String)>,
    later: Vec<(Instant, Box<dyn FnOnce(&mut Model) -> String>)>,
}

const PROJECTS: [&str; 2] = ["whackagent", "weathr"];
const TITLE: &str = "whackagent";
/// Rows under a workspace in the inbox, like the thread details today.
const DETAIL_INDENT: u16 = 1 + spacing::ICON_GAP;
/// Task lines under a timeline entry, like the thread history today.
const TASK_INDENT: u16 = 1 + spacing::ICON_GAP;
/// Plan steps under their task, like the thread tasks today.
const STEP_INDENT: u16 = 1 + spacing::WORD_GAP;
/// Questions and answers start under the task reference.
const QA_INDENT: u16 = TASK_INDENT + 3;
const FOUND: Color = Color::Rgb(240, 208, 96);

fn hue(project: &str) -> Color {
    if project == "whackagent" { ProjectHue::Pervenche.color() } else { ProjectHue::Peche.color() }
}

/// What happens on its own while you watch: workers finish, ask.
fn script() -> Vec<(Duration, fn(&mut Model) -> String)> {
    vec![
        (Duration::from_secs(12), |m| {
            if let Some(t) = m.task_mut(199) {
                if t.state != State::Running {
                    return String::new();
                }
                t.state = State::ToTest;
                t.plan = None;
            }
            m.advance("W15.2", 199, State::ToTest);
            "#199 à tester".to_owned()
        }),
        (Duration::from_secs(25), |m| {
            if let Some(t) = m.task_mut(31) {
                if t.state != State::Running {
                    return String::new();
                }
                t.state = State::Question;
                t.question = Some(Q31.to_owned());
            }
            if let Some(e) = m.timeline.iter_mut().find(|e| e.ws == "W17") {
                e.qa.push((Q31.to_owned(), None));
            }
            m.advance("W17", 31, State::Question);
            "weathr · #31 pose une question".to_owned()
        }),
    ]
}

impl App {
    fn new() -> Self {
        Self {
            model: seed(),
            view: View::home(),
            back: Vec::new(),
            cursors: HashMap::new(),
            scrolls: HashMap::new(),
            tabs: TabScroll::default(),
            picked: Vec::new(),
            picked_in: None,
            undo: Vec::new(),
            redo: Vec::new(),
            toast: None,
            overlay: None,
            prompt: None,
            query: String::new(),
            searches: Vec::new(),
            recall: None,
            project: "whackagent",
            frame: 0,
            fail_next: false,
            started: Instant::now(),
            script: script(),
            later: Vec::new(),
        }
    }

    fn list_id(&self) -> ListId {
        match (&self.view.ws, self.view.pane) {
            (Some(ws), _) => ListId::Panel(ws.clone()),
            (None, Pane::Board) => ListId::Board(self.project),
            _ => ListId::Inbox,
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), false, Instant::now()));
    }
    fn warn(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), true, Instant::now()));
    }
    fn searching(&self) -> bool {
        matches!(self.prompt, Some(Prompt::Search | Prompt::Found)) && !self.query.is_empty()
    }

    // ── lists: one builder per list, shared by render and keys ──

    fn lines(&self, id: &ListId, width: u16) -> Vec<(ListLine<Item>, Draw)> {
        match id {
            ListId::Board(p) => self.board_lines(p),
            ListId::Inbox => self.inbox_lines(width),
            ListId::Panel(ws) => self.panel_lines(ws, width),
        }
    }

    fn board_lines(&self, project: &str) -> Vec<(ListLine<Item>, Draw)> {
        let m = &self.model;
        let mut tasks: Vec<&Task> = m.tasks.iter().filter(|t| t.project == project && t.state != State::Canceled).collect();
        tasks.sort_by_key(|t| (t.state.rank(), t.number));
        let mut out = Vec::new();
        let sprint: Vec<_> = tasks.iter().filter(|t| t.sprint).collect();
        if !sprint.is_empty() {
            out.push((ListLine::Text, Draw::SprintTop("Workspaces")));
            for t in sprint {
                out.push((ListLine::Row(Item::Task(t.number)), Draw::BoardTask { number: t.number, rail: true }));
            }
            out.push((ListLine::Text, Draw::SprintEnd));
            out.push((ListLine::Blank, Draw::Blank));
        }
        for t in tasks.iter().filter(|t| !t.sprint) {
            out.push((ListLine::Row(Item::Task(t.number)), Draw::BoardTask { number: t.number, rail: false }));
        }
        out
    }

    fn roots(&self) -> Vec<String> {
        let m = &self.model;
        let mut roots: Vec<&Workspace> = m.workspaces.iter().filter(|w| w.parent.is_none() && !w.archived).collect();
        if self.searching() {
            let query = self.query.to_lowercase();
            roots.extend(m.workspaces.iter().filter(|w| w.archived && w.title.to_lowercase().contains(&query)));
        }
        roots.sort_by_key(|w| (w.archived, m.level(&w.id)));
        roots.iter().map(|w| w.id.clone()).collect()
    }

    fn inbox_lines(&self, width: u16) -> Vec<(ListLine<Item>, Draw)> {
        let m = &self.model;
        let mut out = Vec::new();
        let mut last_level = None;
        for id in self.roots() {
            let level = if m.ws(&id).archived { 3 } else { m.level(&id) };
            if !out.is_empty() {
                out.push((ListLine::Blank, Draw::Blank));
                if last_level != Some(level) {
                    out.push((ListLine::Blank, Draw::Blank));
                }
            }
            last_level = Some(level);
            out.push((ListLine::Row(Item::Ws(id.clone())), Draw::Workspace(id.clone())));
            for n in m.tasks_of(&id) {
                out.push((ListLine::Row(Item::Task(n)), Draw::Task { number: n, at: DETAIL_INDENT }));
                if let (State::Question, Some(q)) = (m.task(n).state, &m.task(n).question) {
                    for line in wrap(q, width.saturating_sub(QA_INDENT + 2), 3) {
                        out.push((ListLine::Text, Draw::Question { at: DETAIL_INDENT + 2, text: line }));
                    }
                }
            }
        }
        if out.is_empty() {
            out.push((ListLine::Text, Draw::Note("Inbox vide.".to_owned())));
        }
        out
    }

    fn panel_lines(&self, ws: &str, width: u16) -> Vec<(ListLine<Item>, Draw)> {
        let m = &self.model;
        let mut out = Vec::new();
        let tasks = m.tasks_of(ws);
        if tasks.is_empty() {
            out.push((ListLine::Text, Draw::Note("Aucune tâche".to_owned())));
        }
        for n in tasks {
            out.push((ListLine::Row(Item::Task(n)), Draw::Task { number: n, at: 0 }));
            let t = m.task(n);
            if let (Some(plan), true) = (&t.plan, matches!(t.state, State::Running | State::Question)) {
                let count = plan.next.len() + 1;
                out.push((ListLine::Text, Draw::Step { number: n, text: plan.current.clone(), current: true, last: count == 1 }));
                for (i, step) in plan.next.iter().enumerate() {
                    out.push((ListLine::Text, Draw::Step { number: n, text: step.clone(), current: false, last: i + 2 == count }));
                }
            }
        }
        let tree = m.tree(ws);
        let mut first = true;
        for e in m.timeline.iter().filter(|e| tree.contains(&e.ws)) {
            out.push((ListLine::Blank, Draw::Blank));
            if first {
                out.push((ListLine::Blank, Draw::Blank));
                first = false;
            }
            out.push((ListLine::Row(Item::Entry(e.id)), Draw::EntryHead(e.id)));
            let count = e.changes.len();
            for (i, change) in e.changes.iter().enumerate() {
                out.push((ListLine::Text, Draw::Change { change: change.clone(), last: i + 1 == count }));
            }
            for (q, a) in &e.qa {
                out.push((ListLine::Text, Draw::Blank));
                for line in wrap(q, width.saturating_sub(QA_INDENT + 2), 3) {
                    out.push((ListLine::Text, Draw::Question { at: QA_INDENT, text: line }));
                }
                if let Some(a) = a {
                    for (i, line) in wrap(a, width.saturating_sub(QA_INDENT + 2), 3).into_iter().enumerate() {
                        out.push((ListLine::Text, Draw::Answer { first: i == 0, text: line }));
                    }
                }
            }
        }
        out
    }

    /// The cursor of `id` on `list`: the item it was on if still there, else the first row.
    fn cursor(&self, id: &ListId, list: &[(ListLine<Item>, Draw)]) -> Option<Item> {
        let rows: Vec<&Item> = list.iter().filter_map(|(l, _)| if let ListLine::Row(i) = l { Some(i) } else { None }).collect();
        match self.cursors.get(id) {
            Some(item) if rows.contains(&item) => Some(item.clone()),
            _ => rows.first().map(|&i| i.clone()),
        }
    }

    fn current(&self) -> Option<Item> {
        let id = self.list_id();
        let lines = self.lines(&id, 60);
        self.cursor(&id, &lines)
    }

    fn rows_of(&self, id: &ListId) -> Vec<Item> {
        self.lines(id, 60).into_iter().filter_map(|(l, _)| if let ListLine::Row(i) = l { Some(i) } else { None }).collect()
    }

    fn move_cursor(&mut self, to: ListMove) {
        let id = self.list_id();
        let lines = self.lines(&id, 60);
        let Some(at) = self.cursor(&id, &lines) else { return };
        let list = List::new(lines.into_iter().map(|(l, _)| l).collect());
        let next = list.moved(&at, to).cloned().unwrap_or(at);
        self.cursors.insert(id, next);
    }

    fn jump(&mut self, last: bool) {
        let id = self.list_id();
        let rows = self.rows_of(&id);
        let pick = if last { rows.last() } else { rows.first() };
        if let Some(item) = pick.cloned() {
            self.cursors.insert(id, item);
        }
    }

    // ── search ──

    /// What a row says, as search reads it.
    fn text_of(&self, item: &Item) -> String {
        let m = &self.model;
        match item {
            Item::Task(n) => format!("#{n} {} {}", m.task(*n).title, m.task(*n).question.clone().unwrap_or_default()),
            Item::Ws(id) => m.ws(id).title.clone(),
            Item::Entry(id) => m
                .timeline
                .iter()
                .find(|e| e.id == *id)
                .map(|e| {
                    let tasks: Vec<String> = e
                        .changes
                        .iter()
                        .map(|c| match c {
                            Change::Listed(n) | Change::Moved(n, ..) | Change::Created(n) | Change::Removed(n) => format!("#{n} {}", m.task(*n).title),
                        })
                        .collect();
                    let qa: Vec<String> = e.qa.iter().map(|(q, a)| format!("{q} {}", a.clone().unwrap_or_default())).collect();
                    format!("{} {} {}", e.title, tasks.join(" "), qa.join(" "))
                })
                .unwrap_or_default(),
        }
    }

    /// The lists search walks, top left first: the board, then the inbox.
    fn scope(&self) -> Vec<ListId> {
        match &self.view.ws {
            Some(ws) => vec![ListId::Panel(ws.clone())],
            None => vec![ListId::Board(self.project), ListId::Inbox],
        }
    }

    /// Every row of the scope, in reading order.
    fn all_rows(&self) -> Vec<(ListId, Item)> {
        self.scope().into_iter().flat_map(|id| self.rows_of(&id).into_iter().map(move |i| (id.clone(), i))).collect()
    }

    fn matches(&self) -> Vec<(ListId, Item)> {
        let query = self.query.to_lowercase();
        self.all_rows().into_iter().filter(|(_, i)| self.text_of(i).to_lowercase().contains(&query)).collect()
    }

    fn focus_on(&mut self, id: ListId, item: Item) {
        self.view.pane = match id {
            ListId::Board(_) => Pane::Board,
            ListId::Inbox => Pane::Inbox,
            ListId::Panel(_) => Pane::Panel,
        };
        self.cursors.insert(id, item);
    }

    /// Moves the cursor to the next match, `back` to the one before, across the lists; wraps.
    fn find(&mut self, back: bool) {
        let found = self.matches();
        let rows = self.all_rows();
        let here = (self.list_id(), self.current().unwrap_or(Item::Task(0)));
        let at = rows.iter().position(|r| *r == here).unwrap_or(0);
        let ordered: Vec<&(ListId, Item)> = if back {
            rows[..at].iter().rev().chain(rows[at..].iter().rev()).collect()
        } else {
            rows[at + 1..].iter().chain(rows[..=at].iter()).collect()
        };
        if let Some((id, item)) = ordered.into_iter().find(|r| found.contains(r)).cloned() {
            self.focus_on(id, item);
        }
    }

    // ── views ──

    fn dismiss_search(&mut self) {
        if matches!(self.prompt, Some(Prompt::Search | Prompt::Found)) {
            self.prompt = None;
            self.query.clear();
            self.recall = None;
        }
    }

    fn open(&mut self, ws: String, cursor: Option<Item>) {
        self.dismiss_search();
        self.back.push(self.view.clone());
        self.view = View { ws: Some(ws.clone()), pane: Pane::Panel };
        if let Some(item) = cursor {
            self.cursors.insert(ListId::Panel(ws), item);
        }
        self.clear_picks();
    }

    fn go_back(&mut self) {
        if !self.picked.is_empty() {
            self.clear_picks();
            return;
        }
        self.dismiss_search();
        if let Some(view) = self.back.pop() {
            self.view = view;
        } else if let Some(ws) = &self.view.ws {
            let parent = self.model.ws(ws).parent.clone();
            self.view = parent.map_or_else(View::home, |p| View { ws: Some(p), pane: Pane::Panel });
        }
    }

    fn clear_picks(&mut self) {
        self.picked.clear();
        self.picked_in = None;
    }

    /// Picked items of `kind`, else the cursor's item when of `kind`.
    fn targets(&self, kind: u8) -> Vec<Item> {
        if self.picked_in.as_ref() == Some(&self.list_id()) && !self.picked.is_empty() {
            return self.picked.iter().filter(|i| i.kind() == kind).cloned().collect();
        }
        self.current().filter(|i| i.kind() == kind).into_iter().collect()
    }

    fn task_targets(&self) -> Vec<u32> {
        self.targets(0).into_iter().filter_map(|i| if let Item::Task(n) = i { Some(n) } else { None }).collect()
    }

    // ── actions: model changes at once, pending until the fake gh call settles ──

    fn settle_at() -> Instant {
        Instant::now() + Duration::from_millis(1200)
    }

    fn cancel(&mut self, numbers: &[u32]) {
        let open: Vec<u32> = numbers.iter().copied().filter(|&n| !self.model.task(n).state.closed()).collect();
        if open.is_empty() {
            return;
        }
        let before: Vec<(u32, State)> = open.iter().map(|&n| (n, self.model.task(n).state)).collect();
        let changes = before.iter().map(|&(n, _)| Change::Removed(n)).collect();
        let entry = self.model.task(open[0]).ws.clone().map(|ws| self.model.push_entry(&ws, Kind::Request, "annulée depuis la TUI", true, changes));
        let at = Self::settle_at();
        for &n in &open {
            if let Some(t) = self.model.task_mut(n) {
                t.state = State::Canceled;
                t.pending = Some(at);
            }
        }
        self.undo.push(Op::Cancel { before, entry });
        self.redo.clear();
    }

    fn archive(&mut self, ids: Vec<String>) {
        for id in &ids {
            if let Some(w) = self.model.ws_mut(id) {
                w.archived = true;
            }
        }
        self.undo.push(Op::Archive(ids));
        self.redo.clear();
    }

    fn move_tasks(&mut self, numbers: &[u32], to: Option<String>) {
        let before = numbers.iter().map(|&n| (n, self.model.task(n).ws.clone())).collect();
        for &n in numbers {
            if let Some(t) = self.model.task_mut(n) {
                t.ws.clone_from(&to);
            }
        }
        let entry = to.as_ref().map(|ws| self.model.push_entry(ws, Kind::Request, "déplacée ici", true, numbers.iter().map(|&n| Change::Created(n)).collect()));
        self.undo.push(Op::Move { before, to, entry });
        self.redo.clear();
    }

    fn revert(&mut self, op: &Op) {
        match op {
            Op::Cancel { before, entry } => {
                if let Some(e) = entry {
                    self.model.drop_entry(*e);
                }
                let at = Self::settle_at();
                for &(n, s) in before {
                    if let Some(t) = self.model.task_mut(n) {
                        t.state = s;
                        t.pending = Some(at);
                    }
                }
            }
            Op::Archive(ids) => {
                for id in ids {
                    if let Some(w) = self.model.ws_mut(id) {
                        w.archived = false;
                    }
                }
            }
            Op::Move { before, entry, .. } => {
                for (n, ws) in before {
                    if let Some(t) = self.model.task_mut(*n) {
                        t.ws.clone_from(ws);
                    }
                }
                if let Some(e) = entry {
                    self.model.drop_entry(*e);
                }
            }
        }
    }

    fn replay(&mut self, op: &Op) {
        match op {
            Op::Cancel { before, .. } => self.cancel(&before.iter().map(|b| b.0).collect::<Vec<_>>()),
            Op::Archive(ids) => self.archive(ids.clone()),
            Op::Move { before, to, .. } => self.move_tasks(&before.iter().map(|b| b.0).collect::<Vec<_>>(), to.clone()),
        }
        self.undo.pop();
    }

    fn next_step(&mut self, numbers: &[u32]) {
        let mut said = Vec::new();
        let mut merges = Vec::new();
        for &n in numbers {
            let t = self.model.task(n).clone();
            match t.state {
                State::Idea | State::Todo => {
                    let ws = if let Some(ws) = t.ws.clone() {
                        ws
                    } else {
                        let id = format!("W{}", self.model.next_ws);
                        self.model.next_ws += 1;
                        self.model.workspaces.push(workspace(&id, Kind::Code, &format!("wa-code #{n}"), t.project, None));
                        self.model.conversations.insert(id.clone(), vec![format!("> /wa-code #{n}"), String::new(), "● Démarrage…".to_owned()]);
                        id
                    };
                    self.model.push_entry(&ws, Kind::Code, "/wa-code", false, vec![Change::Moved(n, vec![t.state, State::Running])]);
                    if let Some(t) = self.model.task_mut(n) {
                        t.state = State::Running;
                        t.ws = Some(ws);
                        t.plan = plan("Plan", &["Code", "Tests"]);
                    }
                    said.push(format!("wa-code #{n} lancé"));
                }
                State::ToTest => {
                    let ws = t.ws.clone().unwrap_or_default();
                    self.model.push_entry(&ws, Kind::Close, "/wa-close", false, vec![Change::Moved(n, vec![State::ToTest, State::Running])]);
                    if let Some(t) = self.model.task_mut(n) {
                        t.state = State::Running;
                        t.plan = plan("Review", &["Wiki", "Commits", "PR"]);
                    }
                    self.later.push((Instant::now() + Duration::from_secs(5), Box::new(move |m: &mut Model| {
                        if let Some(t) = m.task_mut(n) {
                            if t.state == State::Running {
                                t.state = State::ToClose;
                                t.plan = None;
                                t.pr.get_or_insert(200 + n);
                            }
                        }
                        m.advance(&ws, n, State::ToClose);
                        String::new()
                    })));
                }
                State::ToClose => merges.push(n),
                State::Question => {
                    if let Some(ws) = t.ws {
                        self.open(ws, Some(Item::Task(n)));
                    }
                }
                _ => {}
            }
        }
        let _ = said;
        if !merges.is_empty() {
            self.prompt = Some(Prompt::Merge(merges));
        }
    }

    fn merge(&mut self, n: u32) {
        let t = self.model.task(n).clone();
        if let Some(ws) = &t.ws {
            self.model.push_entry(ws, Kind::Pr, &format!("PR #{} mergée", t.pr.unwrap_or(0)), false, vec![Change::Moved(n, vec![State::ToClose, State::Done])]);
        }
        let at = Instant::now() + Duration::from_millis(2500);
        if let Some(t) = self.model.task_mut(n) {
            t.state = State::Done;
            t.pending = Some(at);
        }
    }

    fn answer(&mut self, choice: &str) {
        let ws = self.view.ws.clone().unwrap_or_default();
        let Some(n) = self.model.tasks.iter().find(|t| t.ws.as_deref() == Some(&ws) && t.state == State::Question).map(|t| t.number) else {
            return;
        };
        if let Some(t) = self.model.task_mut(n) {
            t.state = State::Running;
            t.question = None;
            if let Some(plan) = &mut t.plan {
                if let Some(next) = plan.next.first().cloned() {
                    plan.current = next;
                    plan.next.remove(0);
                }
            }
        }
        if let Some(e) = self.model.timeline.iter_mut().find(|e| e.ws == ws && e.qa.iter().any(|(_, a)| a.is_none())) {
            for qa in &mut e.qa {
                if qa.1.is_none() {
                    qa.1 = Some(choice.to_owned());
                }
            }
        }
        self.model.advance(&ws, n, State::Running);
        if let Some(conv) = self.model.conversations.get_mut(&ws) {
            conv.extend([String::new(), format!("> {choice}"), "● Ok, je continue.".to_owned()]);
        }
    }

    // ── time ──

    fn tick(&mut self) {
        self.frame += 1;
        let now = Instant::now();
        let elapsed = self.started.elapsed();
        let due: Vec<_> = self.script.iter().filter(|(at, _)| *at <= elapsed).map(|(_, f)| *f).collect();
        self.script.retain(|(at, _)| *at > elapsed);
        for f in due {
            let _ = f(&mut self.model);
        }
        let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.later).into_iter().partition(|(at, _)| *at <= now);
        self.later = waiting;
        for (_, f) in ready {
            let _ = f(&mut self.model);
        }
        let settled: Vec<u32> = self.model.tasks.iter().filter(|t| t.pending.is_some_and(|at| at <= now)).map(|t| t.number).collect();
        if !settled.is_empty() {
            for &n in &settled {
                if let Some(t) = self.model.task_mut(n) {
                    t.pending = None;
                }
            }
            if self.fail_next {
                self.fail_next = false;
                if let Some(op) = self.undo.pop() {
                    self.revert(&op);
                    for &n in &settled {
                        if let Some(t) = self.model.task_mut(n) {
                            t.pending = None;
                        }
                    }
                }
                self.warn(format!("✗ {} : gh injoignable, retour en arrière", refs(&settled)));
            } else {
                let gone = self.model.archive_finished();
                if !gone.is_empty() {
                    self.undo.push(Op::Archive(gone));
                }
            }
        }
        if self.toast.as_ref().is_some_and(|(_, err, at)| at.elapsed() > Duration::from_secs(if *err { 5 } else { 3 })) {
            self.toast = None;
        }
    }

    // ── keys ──

    /// False quits.
    fn key(&mut self, key: KeyEvent) -> bool {
        // ⌃C quits from anywhere: a prompt, a dialog, the conversation.
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return false;
        }
        if let Some(overlay) = self.overlay.take() {
            self.overlay_key(overlay, key);
            return true;
        }
        match self.prompt.clone() {
            Some(Prompt::Merge(tasks)) => {
                if key.code == KeyCode::Enter {
                    for n in tasks {
                        self.merge(n);
                    }
                }
                if matches!(key.code, KeyCode::Enter | KeyCode::Esc) {
                    self.prompt = None;
                }
                return true;
            }
            Some(Prompt::Search) => {
                match key.code {
                    KeyCode::Esc => {
                        self.query.clear();
                        self.prompt = None;
                        self.recall = None;
                    }
                    KeyCode::Up | KeyCode::Down => {
                        let last = self.searches.len();
                        let at = match (key.code, self.recall) {
                            (_, None) if last == 0 => None,
                            (KeyCode::Up, None) => Some(last - 1),
                            (KeyCode::Up, Some(i)) => Some(i.saturating_sub(1)),
                            (_, Some(i)) if i + 1 < last => Some(i + 1),
                            _ => None,
                        };
                        if at.is_some() || self.recall.is_some() {
                            self.query = at.map_or_else(String::new, |i| self.searches[i].clone());
                        }
                        self.recall = at;
                    }
                    KeyCode::Enter => {
                        self.recall = None;
                        if !self.query.is_empty() {
                            self.searches.retain(|q| *q != self.query);
                            self.searches.push(self.query.clone());
                        }
                        self.prompt = if self.query.is_empty() { None } else { Some(Prompt::Found) };
                        if let Some((id, item)) = self.matches().into_iter().next() {
                            self.focus_on(id, item);
                        }
                    }
                    KeyCode::Backspace => {
                        self.query.pop();
                        self.recall = None;
                    }
                    KeyCode::Char(c) => {
                        self.query.push(c);
                        self.recall = None;
                    }
                    _ => {}
                }
                return true;
            }
            Some(Prompt::Found) => match key.code {
                KeyCode::Char('n') => {
                    self.find(false);
                    return true;
                }
                KeyCode::Char('b') => {
                    self.find(true);
                    return true;
                }
                KeyCode::Char('/') => {
                    self.prompt = Some(Prompt::Search);
                    return true;
                }
                KeyCode::Esc => {
                    self.prompt = Some(Prompt::Search);
                    return true;
                }
                _ => {}
            },
            None => {}
        }
        let in_ws = self.view.ws.is_some();
        if key.code == KeyCode::BackTab {
            if in_ws {
                self.view.pane = if self.view.pane == Pane::Conversation { Pane::Panel } else { Pane::Conversation };
            }
            return true;
        }
        if in_ws && self.view.pane == Pane::Conversation {
            match key.code {
                KeyCode::Char('z') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.view = View::home();
                    self.back.clear();
                }
                KeyCode::Char('1') => self.answer("1"),
                KeyCode::Char('2') => self.answer("2"),
                _ => {}
            }
            return true;
        }
        if self.view.pane == Pane::Projects {
            match key.code {
                KeyCode::Right | KeyCode::Char('l' | ']') => self.switch_project(1),
                KeyCode::Left | KeyCode::Char('h' | '[') => self.switch_project(-1),
                KeyCode::Down | KeyCode::Char('j') | KeyCode::Enter | KeyCode::Esc => self.view.pane = Pane::Board,
                KeyCode::Char('q') => return false,
                KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
                _ => {}
            }
            return true;
        }
        if let Some(to) = ListMove::from_key(key) {
            if to == ListMove::Up && self.view.pane == Pane::Board && self.current() == self.rows_of(&self.list_id()).first().cloned() {
                self.view.pane = Pane::Projects;
                return true;
            }
            self.move_cursor(to);
            return true;
        }
        match key.code {
            KeyCode::Char('q') if !in_ws => return false,
            KeyCode::Char('g') => self.jump(false),
            KeyCode::Char('G') => self.jump(true),
            KeyCode::Left if !in_ws => {
                self.view.pane = Pane::Board;
                self.clear_picks();
            }
            KeyCode::Right if !in_ws => {
                self.view.pane = Pane::Inbox;
                self.clear_picks();
            }
            KeyCode::Char('[') if !in_ws => self.switch_project(-1),
            KeyCode::Char(']') if !in_ws => self.switch_project(1),
            KeyCode::Esc => self.go_back(),
            KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
            KeyCode::Char('/') => {
                self.query.clear();
                self.prompt = Some(Prompt::Search);
            }
            KeyCode::Enter => self.enter(),
            KeyCode::Char(' ') => self.pick(),
            KeyCode::Char('x') => {
                let tasks = self.task_targets();
                if tasks.is_empty() {
                    let ws: Vec<String> = self.targets(1).into_iter().filter_map(|i| if let Item::Ws(w) = i { Some(w) } else { None }).collect();
                    if !ws.is_empty() {
                        self.archive(ws);
                    }
                } else {
                    self.cancel(&tasks);
                }
                self.clear_picks();
            }
            KeyCode::Char('m') => {
                let tasks = self.task_targets();
                if !tasks.is_empty() {
                    let mut choices: Vec<Option<String>> = self.model.workspaces.iter().filter(|w| w.parent.is_none() && !w.archived).map(|w| Some(w.id.clone())).collect();
                    choices.push(None);
                    self.overlay = Some(Overlay::Move { tasks, choices, at: 0 });
                }
            }
            KeyCode::Tab => {
                let mut tasks = self.task_targets();
                if tasks.is_empty() {
                    for item in self.targets(1) {
                        if let Item::Ws(w) = item {
                            tasks.extend(self.model.tasks_of(&w));
                        }
                    }
                }
                self.next_step(&tasks);
                self.clear_picks();
            }
            KeyCode::Char('o') => {
                let pr = match self.current() {
                    Some(Item::Task(n)) => self.model.task(n).pr,
                    _ => None,
                };
                self.say(pr.map_or_else(|| "pas de PR".to_owned(), |pr| format!("ouvre la PR #{pr} dans le navigateur")));
            }
            KeyCode::Char('u') => {
                if let Some(op) = self.undo.pop() {
                    self.revert(&op);
                    self.redo.push(op);
                } else {
                    self.say("rien à annuler");
                }
            }
            KeyCode::Char('r') => {
                if let Some(op) = self.redo.pop() {
                    self.replay(&op);
                    self.undo.push(op);
                } else {
                    self.say("rien à refaire");
                }
            }
            // proto only: what GitHub or the network would do
            KeyCode::Char('F') => {
                self.fail_next = true;
                self.say("proto : le prochain appel gh échoue");
            }
            KeyCode::Char('M') => {
                self.say("proto : PR #210 mergée sur GitHub, en attente du polling…");
                self.later.push((Instant::now() + Duration::from_secs(3), Box::new(|m: &mut Model| {
                    let from = m.task(42).state;
                    if from.closed() {
                        return String::new();
                    }
                    m.push_entry("W16", Kind::Pr, "PR #210 mergée sur GitHub", false, vec![Change::Moved(42, vec![from, State::Done])]);
                    if let Some(t) = m.task_mut(42) {
                        t.state = State::Done;
                    }
                    m.archive_finished();
                    String::new()
                })));
            }
            _ => {}
        }
        true
    }

    fn switch_project(&mut self, by: isize) {
        let at = PROJECTS.iter().position(|&p| p == self.project).unwrap_or(0);
        let next = at.saturating_add_signed(by).min(PROJECTS.len() - 1);
        if next != at {
            self.dismiss_search();
        }
        self.project = PROJECTS[next];
    }

    fn enter(&mut self) {
        match self.current() {
            Some(Item::Task(n)) => match self.model.task(n).ws.clone() {
                Some(ws) => self.open(ws, Some(Item::Task(n))),
                None => self.say("pas de workspace · ⇥ en lance un"),
            },
            Some(Item::Ws(id)) => self.open(id, None),
            Some(Item::Entry(id)) => {
                if let Some(e) = self.model.timeline.iter().find(|e| e.id == id) {
                    let ws = e.ws.clone();
                    if self.view.ws.as_deref() != Some(&ws) {
                        self.open(ws, Some(Item::Entry(id)));
                    }
                }
            }
            None => {}
        }
    }

    fn pick(&mut self) {
        let Some(item) = self.current() else { return };
        if matches!(item, Item::Entry(_)) {
            return;
        }
        let list = self.list_id();
        if self.picked_in.as_ref() != Some(&list) {
            self.clear_picks();
        }
        if let Some(first) = self.picked.first() {
            if first.kind() != item.kind() {
                self.say(if first.kind() == 0 { "sélection : tâches seulement" } else { "sélection : workspaces seulement" });
                return;
            }
        }
        if let Some(at) = self.picked.iter().position(|i| *i == item) {
            self.picked.remove(at);
        } else {
            self.picked.push(item);
        }
        self.picked_in = if self.picked.is_empty() { None } else { Some(list) };
    }

    fn overlay_key(&mut self, overlay: Overlay, key: KeyEvent) {
        if let Overlay::Move { tasks, choices, at } = overlay {
            match key.code {
                KeyCode::Enter => {
                    let to = choices[at].clone();
                    self.move_tasks(&tasks, to);
                    self.clear_picks();
                }
                KeyCode::Esc => {}
                KeyCode::Down | KeyCode::Char('j') => self.overlay = Some(Overlay::Move { at: (at + 1).min(choices.len() - 1), tasks, choices }),
                KeyCode::Up | KeyCode::Char('k') => self.overlay = Some(Overlay::Move { at: at.saturating_sub(1), tasks, choices }),
                _ => self.overlay = Some(Overlay::Move { tasks, choices, at }),
            }
        }
    }
}

fn refs(numbers: &[u32]) -> String {
    numbers.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(" ")
}

fn wrap(text: &str, width: u16, max: usize) -> Vec<String> {
    let width = usize::from(width.max(10));
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.width() + 1 + word.width() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    if lines.len() > max {
        lines.truncate(max);
        if let Some(last) = lines.last_mut() {
            while last.width() > width.saturating_sub(1) {
                last.pop();
            }
            last.push('…');
        }
    }
    lines
}

// ───────────────────────────── drawing ─────────────────────────────

#[derive(Debug, Clone)]
enum Draw {
    Blank,
    Note(String),
    SprintTop(&'static str),
    SprintEnd,
    /// A board row: gutter, then the row; inside a sprint, its rail first.
    BoardTask { number: u32, rail: bool },
    /// A task row of the inbox or the workspace panel, `at` cells in.
    Task { number: u32, at: u16 },
    Workspace(String),
    Step { number: u32, text: String, current: bool, last: bool },
    EntryHead(u32),
    Change { change: Change, last: bool },
    Question { at: u16, text: String },
    Answer { first: bool, text: String },
}

fn shifted(area: Rect, cells: u16) -> Rect {
    Rect { x: area.x + cells, width: area.width.saturating_sub(cells), ..area }
}

thread_local! {
    /// The PR links the frame being drawn shows, printed again as OSC 8 once it is out.
    static LINKS: std::cell::RefCell<Vec<PlacedLink>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn render_row(row: Row, selected: bool, area: Rect, buf: &mut Buffer) {
    let row = if selected { row.selected() } else { row };
    LINKS.with_borrow_mut(|links| StatefulWidget::render(row, area, buf, links));
}

fn pr_url(project: &str, pr: u32) -> String {
    format!("https://github.com/bpisano/{project}/pull/{pr}")
}


impl App {
    fn emphasis(&self, list: &ListId, item: &Item) -> Emphasis {
        if self.picked_in.as_ref() != Some(list) || self.picked.is_empty() {
            return Emphasis::Plain;
        }
        if self.picked.contains(item) { Emphasis::Marked } else { Emphasis::Muted }
    }

    fn task_badge(&self, t: &Task) -> Badge<'static> {
        if t.pending.is_some() { Badge::new(glyphs::spinner(self.frame), Tone::Faint) } else { t.state.badge(self.frame) }
    }

    fn draw_line(&self, draw: &Draw, area: Rect, buf: &mut Buffer, list: &ListId, cursor: Option<&Item>) {
        let m = &self.model;
        let frame = self.frame;
        match draw {
            Draw::Blank => {}
            Draw::Note(text) => Span::styled(text.as_str(), Tone::Dim).render(area, buf),
            Draw::SprintTop(name) => Line::from(vec![
                Span::styled(glyphs::SPRINT_TOP, Tone::Faint),
                Span::raw(" "),
                Span::styled(*name, styles::SPRINT_NAME),
            ])
            .render(area, buf),
            Draw::SprintEnd => Span::styled(glyphs::SPRINT_END, Tone::Faint).render(area, buf),
            Draw::BoardTask { number, rail } => {
                let t = m.task(*number);
                let item = Item::Task(*number);
                let reference = format!("#{number}");
                let tone = if t.pending.is_some() || t.state.closed() { Tone::Dim } else { Tone::Normal };
                let pr = t.pr.filter(|_| !t.state.closed()).map(|pr| (format!("#{pr}"), pr_url(t.project, pr)));
                let pr_badge = [Badge::new("PR", Tone::Dim)];
                let mut row = Row::new(self.task_badge(t), &t.title)
                    .with_reference(&reference)
                    .with_title_tone(tone)
                    .with_emphasis(self.emphasis(list, &item))
                    .flush();
                if let Some((label, url)) = &pr {
                    row = row.with_badges(&pr_badge).with_link(Link::new(label, url));
                }
                let inner = if *rail { shifted(area, spacing::RAIL_WIDTH) } else { area };
                let body = shifted(inner, spacing::ROW_INDENT);
                if cursor == Some(&item) {
                    buf.set_style(inner, styles::SELECTED_ROW);
                }
                render_row(row, cursor == Some(&item), body, buf);
                if *rail {
                    Span::styled(glyphs::RAIL, Tone::Faint).render(area, buf);
                }
            }
            Draw::Task { number, at } => {
                let t = m.task(*number);
                let item = Item::Task(*number);
                let reference = format!("#{number}");
                let tone = if t.pending.is_some() || t.state.closed() { Tone::Dim } else { Tone::Normal };
                let row = Row::new(self.task_badge(t), &t.title)
                    .flush()
                    .tight()
                    .with_reference(&reference)
                    .with_title_tone(tone)
                    .with_emphasis(self.emphasis(list, &item));
                render_row(row, cursor == Some(&item), shifted(area, *at), buf);
            }
            Draw::Workspace(id) => {
                let w = m.ws(id);
                let item = Item::Ws(id.clone());
                let level = m.level(id);
                let (icon, tone) = match (w.archived, level, m.top_state(id)) {
                    (true, ..) => (Badge::new(w.kind.icon(), Tone::Dim), Tone::Dim),
                    (_, 0, Some(s)) => (s.badge(frame), Tone::Strong),
                    (_, 1, _) => (Badge::new(w.kind.icon(), Tone::Dim), Tone::Dim),
                    _ => (Badge::new(w.kind.icon(), Tone::Faint), Tone::Faint),
                };
                let hue = if level == 2 && !w.archived { colors::FAINT } else { hue(w.project) };
                let row = Row::new(icon, &w.title)
                    .flush()
                    .with_title_tone(tone)
                    .with_project(w.project, hue)
                    .with_emphasis(self.emphasis(list, &item));
                render_row(row, cursor == Some(&item), area, buf);
            }
            Draw::Step { number, text, current, last } => {
                let t = m.task(*number);
                let marker = match (current, t.state) {
                    (true, State::Question) => Badge::new(glyphs::QUESTION, Tone::QuestionPulse(frame % 10)),
                    (true, _) => Badge::new(glyphs::PLAN_CURRENT, Tone::Normal),
                    _ => Badge::new(" ", Tone::Dim),
                };
                let tone = if *current && t.state == State::Question { Tone::Normal } else { Tone::Dim };
                let guide = if *last { glyphs::TREE_LAST } else { glyphs::TREE_BRANCH };
                let row = Row::new(marker, text).with_title_tone(tone).with_guide(guide).tight().flush();
                Widget::render(row, shifted(area, STEP_INDENT), buf);
            }
            Draw::EntryHead(id) => {
                let Some(e) = m.timeline.iter().find(|e| e.id == *id) else { return };
                let item = Item::Entry(*id);
                let icon = Badge::new(e.kind.icon(), if e.kind == Kind::Pr { Tone::SuccessStrong } else { Tone::Normal });
                let row = Row::new(icon, &e.title).flush().with_title_tone(if e.request { Tone::Dim } else { Tone::Normal });
                render_row(row, cursor == Some(&item), area, buf);
            }
            Draw::Change { change, last } => {
                let guide = if *last { glyphs::TREE_LAST } else { glyphs::TREE_BRANCH };
                let (number, path, mark): (u32, &[State], Option<bool>) = match change {
                    Change::Listed(n) => (*n, &[], None),
                    Change::Moved(n, path) => (*n, path.as_slice(), None),
                    Change::Created(n) => (*n, &[], Some(true)),
                    Change::Removed(n) => (*n, &[], Some(false)),
                };
                let t = m.task(number);
                let reference = format!("#{number}");
                let mut badges = Vec::new();
                match mark {
                    Some(true) => badges.push(Badge::new("+", Tone::SuccessStrong)),
                    Some(false) => badges.push(Badge::new("−", Tone::Danger)),
                    None => {
                        for (i, state) in path.iter().enumerate() {
                            if i > 0 {
                                badges.push(Badge::new(glyphs::STATE_ARROW, Tone::Faint));
                            }
                            badges.push(state.history_badge());
                        }
                    }
                }
                let (reference_tone, title_tone) = match mark {
                    Some(true) => (Tone::Success, Tone::Success),
                    Some(false) => (Tone::Danger, Tone::Danger),
                    None => (Tone::Dim, Tone::Normal),
                };
                let at = shifted(area, TASK_INDENT);
                let row = Row::new(Badge::new(guide, Tone::Faint), &t.title)
                    .flush()
                    .tight()
                    .with_reference(&reference)
                    .with_reference_tone(reference_tone)
                    .with_title_tone(title_tone)
                    .with_badges(&badges);
                Widget::render(row, at, buf);
                if let Some(added) = mark {
                    let band = shifted(at, 3);
                    buf.set_style(band, Style::new().bg(if added { ADDED } else { REMOVED }));
                }
            }
            Draw::Question { at, text } => Line::from(vec![
                Span::styled("▎ ", Tone::Faint),
                Span::styled(text.as_str(), Style::new().fg(SECONDARY)),
            ])
            .render(shifted(area, *at), buf),
            Draw::Answer { first, text } => Line::from(vec![
                Span::styled(if *first { "› " } else { "  " }, Tone::Strong),
                Span::styled(text.as_str(), Tone::Normal),
            ])
            .render(shifted(area, QA_INDENT), buf),
        }
    }

    /// While searching: the line in secondary, its matches in yellow.
    fn mark_found(&self, area: Rect, buf: &mut Buffer) {
        let mut cells: Vec<(u16, String)> = Vec::new();
        for x in area.left()..area.right() {
            let symbol = buf[(x, area.y)].symbol();
            if !symbol.is_empty() {
                cells.push((x, symbol.to_owned()));
            }
        }
        for x in area.left()..area.right() {
            let cell = &mut buf[(x, area.y)];
            cell.set_style(Style::new().fg(colors::DIM).remove_modifier(Modifier::BOLD));
        }
        let text: Vec<String> = cells.iter().map(|(_, s)| s.to_lowercase()).collect();
        let query: Vec<String> = self.query.chars().map(|c| c.to_lowercase().to_string()).collect();
        if query.is_empty() || text.len() < query.len() {
            return;
        }
        for start in 0..=text.len() - query.len() {
            if text[start..start + query.len()] == query[..] {
                for (x, _) in &cells[start..start + query.len()] {
                    buf[(*x, area.y)].set_style(Style::new().fg(FOUND).add_modifier(Modifier::UNDERLINED));
                }
            }
        }
    }

    fn draw_list(&mut self, id: &ListId, area: Rect, buf: &mut Buffer, focused: bool) {
        let lines = self.lines(id, area.width);
        let cursor = self.cursor(id, &lines);
        let list = List::new(lines.iter().map(|(l, _)| l.clone()).collect());
        let mut page = list.page(area);
        let shown = if focused { cursor.as_ref() } else { None };
        // Links drawn on the page sit at page lines: the viewport moves them to the frame.
        let outer = LINKS.with_borrow_mut(std::mem::take);
        for (y, (_, draw)) in lines.iter().enumerate() {
            let y = u16::try_from(y).unwrap_or(u16::MAX);
            let row = Rect::new(area.x, y, area.width, 1);
            self.draw_line(draw, row, &mut page, id, shown);
            if let Some(Prompt::Merge(tasks)) = &self.prompt {
                let concerned = matches!(&lines[usize::from(y)].0, ListLine::Row(Item::Task(n)) if tasks.contains(n));
                if !concerned {
                    page.set_style(row, Style::new().fg(colors::FAINT).remove_modifier(Modifier::BOLD));
                }
            }
            if self.searching() {
                self.mark_found(row, &mut page);
                if let (Some(c), ListLine::Row(item)) = (shown, &lines[usize::from(y)].0) {
                    if c == item {
                        page.set_style(row, styles::SELECTED_ROW);
                    }
                }
            }
        }
        let page_links = LINKS.with_borrow_mut(|links| std::mem::replace(links, outer));
        let viewport = list.viewport(page, page_links, cursor.as_ref());
        let scroll = self.scrolls.entry(id.clone()).or_default();
        let placed = viewport.show(area, buf, scroll);
        LINKS.with_borrow_mut(|links| links.extend(placed));
        if let Some(item) = cursor {
            self.cursors.insert(id.clone(), item);
        }
    }

    fn breadcrumb(&self, ws: &str) -> Line<'static> {
        let mut chain = vec![ws.to_owned()];
        while let Some(parent) = self.model.ws(chain.last().map_or("", String::as_str)).parent.clone() {
            chain.push(parent);
        }
        chain.reverse();
        let hue = hue(self.model.ws(ws).project);
        let mut spans = vec![Span::styled(glyphs::LOGO, Tone::Strong), Span::raw(" ".repeat(usize::from(spacing::LOGO_GAP))), Span::styled("Inbox", Tone::Dim)];
        for (i, id) in chain.iter().enumerate() {
            spans.push(Span::styled(" › ", Tone::Faint));
            let style = if i + 1 == chain.len() { styles::project_title(hue) } else { Tone::Dim.into() };
            spans.push(Span::styled(self.model.ws(id).title.clone(), style));
        }
        Line::from(spans)
    }

    /// The hint bar: the keys of what has the cursor.
    fn hints(&self) -> Vec<Shortcut<'static>> {
        match self.prompt {
            Some(Prompt::Merge(_)) => return vec![Shortcut::new(glyphs::ENTER, "merger"), Shortcut::new("esc", "annuler")],
            Some(Prompt::Search) => return vec![Shortcut::new(glyphs::ENTER, "parcourir"), Shortcut::new("esc", "effacer")],
            _ => {}
        }
        if self.view.pane == Pane::Projects {
            return vec![Shortcut::new("← →", "projet"), Shortcut::new("↓", "board")];
        }
        let in_conv = self.view.ws.is_some() && self.view.pane == Pane::Conversation;
        if in_conv {
            return vec![Shortcut::new("1 2", "répondre"), Shortcut::new(glyphs::SHIFT_TAB, "panneau"), Shortcut::new(glyphs::CONTROL_Z, "fermer")];
        }
        let mut keys = Vec::new();
        if self.prompt == Some(Prompt::Found) {
            keys.extend([Shortcut::new("n", "suivant"), Shortcut::new("b", "précédent")]);
        }
        if !self.picked.is_empty() {
            let verb = if self.picked[0].kind() == 0 { "annuler" } else { "archiver" };
            keys.extend([Shortcut::new(glyphs::TAB, "suivant"), Shortcut::new("x", verb), Shortcut::new("esc", "vider")]);
            return keys;
        }
        keys.extend(match self.current() {
            Some(Item::Task(_)) => vec![Shortcut::new(glyphs::ENTER, "workspace"), Shortcut::new(glyphs::TAB, "suivant"), Shortcut::new("x", "annuler"), Shortcut::new("m", "déplacer")],
            Some(Item::Ws(_)) => vec![Shortcut::new(glyphs::ENTER, "ouvrir"), Shortcut::new(glyphs::TAB, "suivant"), Shortcut::new("x", "archiver")],
            Some(Item::Entry(_)) => vec![Shortcut::new(glyphs::ENTER, "ouvrir")],
            None => Vec::new(),
        });
        if self.prompt == Some(Prompt::Found) {
            keys.push(Shortcut::new("esc", "search"));
            return keys;
        }
        keys.extend([Shortcut::new("espace", "sélection"), Shortcut::new("/", "chercher"), Shortcut::new("u", "undo")]);
        if self.view.ws.is_some() {
            keys.extend([Shortcut::new(glyphs::SHIFT_TAB, "conv"), Shortcut::new("esc", "retour")]);
        }
        keys
    }

    /// The toolbar over the hint bar, while something waits on you: a search, a confirm.
    fn toolbar(&self) -> Option<Line<'static>> {
        match &self.prompt {
            Some(Prompt::Merge(tasks)) => {
                let mut spans = vec![
                    Span::styled(glyphs::QUESTION, Tone::QuestionPulse(self.frame % 10)),
                    Span::raw("  "),
                    Span::styled("Merger ", Tone::Dim),
                ];
                if let [n] = tasks[..] {
                    let t = self.model.task(n);
                    spans.extend([
                        Span::styled(format!("PR #{}", t.pr.unwrap_or(0)), Tone::Strong),
                        Span::raw("  "),
                        Span::styled(branch(t), Tone::Running),
                        Span::styled(" → ", Tone::Faint),
                        Span::styled("main", Tone::Success),
                    ]);
                } else {
                    let prs: Vec<String> = tasks.iter().map(|&n| format!("#{}", self.model.task(n).pr.unwrap_or(0))).collect();
                    spans.extend([
                        Span::styled(format!("{} PR", tasks.len()), Tone::Strong),
                        Span::styled(format!(" {}", prs.join(" ")), Tone::Dim),
                        Span::styled(" → ", Tone::Faint),
                        Span::styled("main", Tone::Success),
                    ]);
                }
                Some(Line::from(spans))
            }
            Some(Prompt::Search) => Some(Line::from(vec![
                Span::styled("Search : ", Tone::Dim),
                Span::styled(self.query.clone(), Tone::Strong),
                Span::styled(" ", styles::CARET),
                Span::styled(
                    if self.query.is_empty() { String::new() } else { format!("   {}", found_label(self.matches().len())) },
                    Tone::Dim,
                ),
            ])),
            Some(Prompt::Found) => Some(Line::from(vec![
                Span::styled("Search : ", Tone::Dim),
                Span::styled(self.query.clone(), Tone::Strong),
                Span::styled(format!("   {}", found_label(self.matches().len())), Tone::Dim),
            ])),
            None => None,
        }
    }

    fn render(&mut self, frame: &mut Frame) {
        let full = frame.area().inner(Margin::new(spacing::SCREEN_MARGIN, spacing::SCREEN_MARGIN));
        let area = Rect { height: full.height + spacing::SCREEN_MARGIN, ..full };
        let toolbar = self.toolbar();
        let footer_height = if toolbar.is_some() { 2 } else { 1 };
        let [nav, _, content, _, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(footer_height),
        ])
        .areas(area);
        let buf = frame.buffer_mut();
        let [main, _, panel] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(spacing::PANEL_GAP),
            Constraint::Length(Panel::width(content.width)),
        ])
        .areas(content);
        if let Some(ws) = self.view.ws.clone() {
            self.breadcrumb(&ws).render(nav, buf);
            let mut lines: Vec<Line> = self
                .model
                .conversations
                .get(&ws)
                .map(|c| c.iter().map(|l| Line::styled(l.clone(), if l.starts_with('>') { Tone::Dim } else { Tone::Normal })).collect())
                .unwrap_or_default();
            let focused = self.view.pane == Pane::Conversation;
            if focused {
                lines.extend([Line::raw(""), Line::from(vec![Span::styled("› ", Tone::Dim), Span::styled(" ", styles::CARET)])]);
            }
            let style = if focused { Style::new() } else { Style::new().add_modifier(Modifier::DIM) };
            Paragraph::new(lines).style(style).wrap(Wrap { trim: false }).render(main, buf);
            let frame_panel = Panel::untitled();
            frame_panel.render(panel, buf);
            self.draw_list(&ListId::Panel(ws), frame_panel.inner(panel), buf, !focused);
        } else {
            NavBar::new(TITLE).in_hue(hue(self.project)).render(nav, buf);
            let [tabs_area, _, board] = Layout::vertical([Constraint::Length(1), Constraint::Length(spacing::SECTION_GAP), Constraint::Fill(1)]).areas(main);
            let tabs: Vec<Tab> = PROJECTS
                .iter()
                .map(|&p| {
                    let busy = self.model.tasks.iter().any(|t| t.project == p && t.state == State::Running);
                    let state = if p == self.project {
                        TabState::Open
                    } else if busy {
                        TabState::Busy
                    } else {
                        TabState::Quiet
                    };
                    let tab = Tab::new(p, hue(p), state);
                    if p == self.project && self.view.pane == Pane::Projects { tab.focused() } else { tab }
                })
                .collect();
            let open = PROJECTS.iter().position(|&p| p == self.project);
            TabBar::new(&tabs, open).render(tabs_area, buf, &mut self.tabs);
            let inbox = Panel::new("Inbox");
            inbox.render(panel, buf);
            let on_inbox = self.view.pane == Pane::Inbox;
            let project = self.project;
            self.draw_list(&ListId::Board(project), board, buf, self.view.pane == Pane::Board);
            self.draw_list(&ListId::Inbox, inbox.inner(panel), buf, on_inbox);
        }
        let [bar, hint] = if toolbar.is_some() {
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(footer)
        } else {
            [Rect::default(), footer]
        };
        if let Some(line) = toolbar {
            line.render(bar, buf);
        }
        let keys = self.hints();
        let status = self.toast.as_ref().map(|(text, err, _)| Badge::new(text.as_str(), if *err { Tone::Danger } else { Tone::Mark }));
        let mut hints = Toolbar::new(&keys).with_pinned(Shortcut::new("?", "aide"));
        if let Some(status) = status {
            hints = hints.with_status(status);
        }
        hints.render(hint, buf);
        self.render_overlay(area, buf);
    }

    fn render_overlay(&self, area: Rect, buf: &mut Buffer) {
        let (title, lines): (&str, Vec<Line>) = match &self.overlay {
            Some(Overlay::Help) => (
                "Mêmes touches partout",
                [
                    ("", "tâche", "workspace", "entry"),
                    ("↵", "son workspace", "ouvrir", "ouvrir"),
                    ("⇥", "étape suivante", "ses tâches", ""),
                    ("espace", "sélectionner", "sélectionner", ""),
                    ("x", "annuler", "archiver", ""),
                    ("m", "déplacer", "", ""),
                    ("/", "chercher", "chercher", "chercher"),
                    ("u r", "undo, redo", "", ""),
                    ("esc", "retour", "retour", "retour"),
                    ("", "", "", ""),
                    ("proto", "F gh échoue", "M PR mergée", ""),
                ]
                .iter()
                .map(|(k, a, b, c)| Line::from(format!("{k:<8}{a:<18}{b:<16}{c}")))
                .collect(),
            ),
            Some(Overlay::Move { tasks, choices, at }) => (
                "Déplacer vers",
                std::iter::once(Line::styled(refs(tasks), Tone::Dim))
                    .chain(choices.iter().enumerate().map(|(i, c)| {
                        let name = c.as_ref().map_or_else(|| "hors workspace".to_owned(), |w| self.model.ws(w).title.clone());
                        let style = if i == *at { styles::SELECTED_ROW } else { Style::new() };
                        Line::styled(format!(" {name}"), style)
                    }))
                    .collect(),
            ),
            None => return,
        };
        let height = u16::try_from(lines.len()).unwrap_or(10);
        let dialog = Dialog::area(area, height);
        Dialog::new(title).render(dialog, buf);
        Paragraph::new(lines).render(Dialog::inner(dialog), buf);
    }
}

/// The task's branch, as whackagent names it.
fn branch(task: &Task) -> String {
    let slug: String = task.title.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    format!("wa/{}-{slug}", task.number)
}

fn found_label(count: usize) -> String {
    match count {
        0 => "aucun résultat".to_owned(),
        1 => "1 résultat".to_owned(),
        n => format!("{n} résultats"),
    }
}

/// `PROTO_DUMP="j j enter"`: plays the keys headless and prints the screen, for checks.
fn dump(keys: &str) -> Result<()> {
    let mut app = App::new();
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(150, 42))?;
    terminal.draw(|frame| app.render(frame))?;
    for word in keys.split_whitespace() {
        let code = match word {
            "enter" => KeyCode::Enter,
            "esc" => KeyCode::Esc,
            "tab" => KeyCode::Tab,
            "btab" => KeyCode::BackTab,
            "left" => KeyCode::Left,
            "up" => KeyCode::Up,
            "down" => KeyCode::Down,
            "right" => KeyCode::Right,
            "space" => KeyCode::Char(' '),
            "bs" => KeyCode::Backspace,
            "tick" => {
                std::thread::sleep(Duration::from_millis(1300));
                app.tick();
                terminal.draw(|frame| app.render(frame))?;
                continue;
            }
            other => KeyCode::Char(other.chars().next().unwrap_or(' ')),
        };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
        terminal.draw(|frame| app.render(frame))?;
    }
    LINKS.with_borrow_mut(Vec::clear);
    terminal.draw(|frame| app.render(frame))?;
    eprintln!("cursor: {:?} view: {:?}", app.current(), app.view);
    LINKS.with_borrow(|links| links.iter().for_each(|l| eprintln!("link at {:?}: {:?}", l.position, l.hyperlink)));
    let buffer = terminal.backend().buffer();
    for y in 0..buffer.area.height {
        let line: String = (0..buffer.area.width).map(|x| buffer[(x, y)].symbol().to_owned()).collect();
        println!("{}", line.trim_end());
    }
    Ok(())
}

fn main() -> Result<()> {
    if let Ok(keys) = std::env::var("PROTO_DUMP") {
        return dump(&keys);
    }
    let mut terminal = ratatui::init();
    // The modes main asks, nothing more.
    execute!(
        std::io::stdout(),
        EnableBracketedPaste,
        PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
    )?;
    let result = run(&mut terminal);
    execute!(std::io::stdout(), PopKeyboardEnhancementFlags, DisableBracketedPaste)?;
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal) -> Result<()> {
    let mut app = App::new();
    let mut last_tick = Instant::now();
    loop {
        LINKS.with_borrow_mut(Vec::clear);
        let frame = terminal.draw(|frame| app.render(frame)).context("drawing the frame")?;
        let links = LINKS.with_borrow(Clone::clone);
        hyperlinks::print(&mut std::io::stdout(), &links, frame.buffer).context("printing the links")?;
        if last_tick.elapsed() >= TICK {
            app.tick();
            last_tick = Instant::now();
        }
        if event::poll(FRAME).context("waiting for a key")? {
            if let Event::Key(key) = event::read().context("reading a key")? {
                if key.kind == KeyEventKind::Press && !app.key(key) {
                    return Ok(());
                }
            }
        }
    }
}
