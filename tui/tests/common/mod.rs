use std::path::PathBuf;

use whackagent::{
    app::{App, Msg, update},
    domain::{
        Backend, PrState, Project, PullRequest, Session, SessionId, SessionKind, SessionStatus,
        Tabs, Task, TaskId, TaskKey, TaskState, TitleSource, Workspaces,
    },
};

/// Root of the fixture project `name`.
pub fn root(name: &str) -> PathBuf {
    PathBuf::from("/Users/me/Dev").join(name)
}

fn task(number: u32, title: &str, state: TaskState) -> Task {
    Task::new(TaskKey::Number(TaskId(number)), title, state)
}

fn sprint(name: &str, tasks: Vec<Task>) -> impl Iterator<Item = Task> {
    tasks.into_iter().map(move |task| Task {
        sprint: Some(name.to_owned()),
        ..task
    })
}

fn pr(task: Task, number: u32, state: PrState) -> Task {
    Task {
        pr: Some(PullRequest {
            number,
            state,
            url: format!("https://github.com/acme/weathr/pull/{number}"),
            merged_at: None,
            head: String::new(),
            base: String::new(),
        }),
        ..task
    }
}

fn session(name: &str, status: SessionStatus) -> Session {
    Session {
        id: SessionId(format!("{name}-1")),
        title: "Fusionner les boîtes".to_owned(),
        title_source: TitleSource::Conversation,
        status,
        pid: 1,
        project: root(name),
        cwd: root(name),
        autopilot: None,
        parent: None,
        last_active: None,
        job: None,
        kind: SessionKind::Request,
        command: None,
        request: None,
        asked: Vec::new(),
        last_message: None,
        question: None,
        ended: false,
        named_tasks: Vec::new(),
    }
}

fn project(name: &str, tasks: Vec<Task>, sessions: Vec<Session>) -> Project {
    let mut project = Project::new(root(name));
    project.tasks = tasks;
    project.sessions = sessions;
    project
}

fn weathr() -> Project {
    let mut tasks: Vec<Task> = sprint(
        "1.9",
        vec![
            pr(
                task(
                    194,
                    "Ajouter les badges de jours de visite",
                    TaskState::ToClose,
                ),
                195,
                PrState::Open,
            ),
            task(221, "Ajouter le mode sombre au widget", TaskState::Coding),
            task(
                220,
                "Corriger le fond de la météo la nuit",
                TaskState::Coding,
            ),
            task(219, "Afficher la pluie heure par heure", TaskState::Coding),
            task(222, "Ajouter l'alerte canicule", TaskState::Coding),
            task(218, "Agrandir le feu d'artifice", TaskState::Todo),
        ],
    )
    .collect();
    tasks.extend(sprint(
        "Le secret",
        vec![
            pr(
                task(120, "Ajouter l'écran secret", TaskState::ToTest),
                121,
                PrState::Draft,
            ),
            task(125, "Cacher l'œuf de Pâques", TaskState::Draft),
        ],
    ));
    tasks.extend([
        pr(
            task(230, "Mettre à jour les icônes", TaskState::ToClose),
            231,
            PrState::Merged,
        ),
        task(232, "Ajouter la vue semaine", TaskState::Todo),
        task(233, "Partager une ville", TaskState::Draft),
        task(234, "Choisir l'unité de vent", TaskState::Draft),
        task(190, "Corriger le crash au lancement", TaskState::Done),
        task(188, "Ajouter Paris par défaut", TaskState::Done),
        task(185, "Changer la police des degrés", TaskState::Done),
        task(180, "Ajouter le widget", TaskState::Done),
        task(176, "Traduire en allemand", TaskState::Done),
    ]);
    let mut weathr = project("weathr", tasks, Vec::new());
    weathr.backend = Backend::Github;
    weathr
}

/// The projects of the prototype, as the sync sends them.
pub fn projects() -> Vec<Project> {
    vec![
        project(
            "Courriel",
            vec![task(
                41,
                "Fusionner les boîtes iCloud et Gmail",
                TaskState::Coding,
            )],
            vec![session("Courriel", SessionStatus::Running)],
        ),
        project(
            "french-map",
            vec![task(20, "Ajouter la recherche de commune", TaskState::Todo)],
            vec![session("french-map", SessionStatus::Question)],
        ),
        project(
            "MacSnow",
            vec![task(31, "Ralentir la neige sur batterie", TaskState::Todo)],
            vec![session("MacSnow", SessionStatus::Idle)],
        ),
        project(
            "Vue",
            vec![task(3, "Lire les vidéos HDR", TaskState::Coding)],
            vec![session("Vue", SessionStatus::Blocked)],
        ),
        project("RPN-Calculator", Vec::new(), Vec::new()),
        weathr(),
        project(
            "whackagent",
            vec![task(11, "Add project board view", TaskState::Todo)],
            Vec::new(),
        ),
    ]
}

/// One workspace for each session of `projects`, in order, holding its project's first task.
pub fn workspaces(projects: &[Project]) -> Workspaces {
    let sessions = projects
        .iter()
        .flat_map(|project| project.sessions.iter().map(move |session| (project, session)));
    let journal: Vec<String> = sessions
        .zip(1..)
        .flat_map(|((project, session), number)| {
            let ws = format!("W{number}");
            let launch = format!(
                r#"{{"event":"launch","ws":"{ws}","project":"{}"}}"#,
                project.root().display()
            );
            let job = format!(
                r#"{{"event":"job","ws":"{ws}","job":"{}"}}"#,
                session.id.job()
            );
            let claim = project.tasks.first().and_then(|task| {
                let number = task.id()?.0;
                Some(format!(
                    r#"{{"event":"claim","ws":"{ws}","task":{number}}}"#
                ))
            });
            [Some(launch), Some(job), claim].into_iter().flatten()
        })
        .collect();
    Workspaces::fold(&journal.join("\n"))
}

/// The prototype's board: its projects, weathr open.
pub fn proto_app() -> App {
    let projects = projects();
    let mut app = App::loading().with_tabs(Tabs {
        order: projects
            .iter()
            .map(|project| project.root().to_path_buf())
            .collect(),
        open: Some(root("weathr")),
        ..Tabs::default()
    });
    update(&mut app, Msg::Workspaces(workspaces(&projects)));
    update(&mut app, Msg::Projects(projects));
    app
}
