//! Explicitly started recipe runs. Approval and effect checkpoints are native.
use crate::admin_powershell;
use crate::chat::{time_ms, write_local};
use crate::computer::{self, AppLink};
use crate::context::{self, mcp};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::watch;

const MAX_RUNS: usize = 40;
const MAX_RECIPES: usize = 24;
const MAX_STEPS: usize = 8;

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Step {
    CheckResource,
    AdministratorPowerShell {
        command: bool,
        #[serde(skip)]
        pending: Option<admin_powershell::Pending>,
    },
    OpenApp {
        app: AppLink,
    },
    Reminder {
        title: String,
        minutes: u16,
    },
    Focus {
        title: String,
        minutes: u16,
    },
    Tool {
        binding: mcp::ToolBinding,
        arguments: Value,
    },
}
impl Step {
    fn validate(&mut self) -> Result<(), String> {
        match self {
            Self::CheckResource | Self::AdministratorPowerShell { .. } => {}
            Self::OpenApp { app } => app.validate()?,
            Self::Reminder { title, minutes } | Self::Focus { title, minutes } => {
                *title = context::clean(title, 100)?;
                if !(1..=10_080).contains(minutes) {
                    return Err("Choose a timer from 1 minute to 7 days".into());
                }
            }
            Self::Tool { binding, arguments } => {
                context::clean(&binding.title, 128)?;
                context::clean(&binding.source, 60)?;
                context::clean(&binding.destination, 512)?;
                if !mcp::valid_tool_name(&binding.name)
                    || [&binding.connection_key, &binding.definition]
                        .into_iter()
                        .any(|hash| {
                            hash.len() != 64 || !hash.bytes().all(|ch| ch.is_ascii_hexdigit())
                        })
                    || !arguments.is_object()
                    || arguments.to_string().len() > 2048
                {
                    return Err(
                        "Select a discovered tool and enter a JSON object of at most 2 KB".into(),
                    );
                }
            }
        }
        Ok(())
    }
    fn is_admin(&self) -> bool {
        matches!(self, Self::AdministratorPowerShell { .. })
    }
    fn clear_admin(&mut self) {
        if let Self::AdministratorPowerShell { pending, .. } = self {
            *pending = None;
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct Recipe {
    id: u64,
    name: String,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
pub(crate) struct RecipeInput {
    id: Option<u64>,
    name: String,
    steps: Vec<Step>,
}
fn validate_recipe(name: String, mut steps: Vec<Step>) -> Result<(String, Vec<Step>), String> {
    let name = context::clean(&name, 80)?;
    if steps.is_empty() || steps.len() > MAX_STEPS {
        return Err("Add between one and eight steps".into());
    }
    for step in &mut steps {
        step.validate()?;
    }
    Ok((name, steps))
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Status {
    Pending,
    Running,
    Approval,
    Complete,
    Failed,
    Stopped,
    NeedsReview,
}
#[derive(Clone, Deserialize, Serialize)]
struct Entry {
    step: Step,
    status: Status,
    detail: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: u64,
    recipe_id: Option<u64>,
    name: String,
    started_at: u64,
    updated_at: u64,
    status: Status,
    entries: Vec<Entry>,
}
impl Run {
    fn next(&self) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.status != Status::Complete)
    }
    fn recover(&mut self) -> bool {
        if self.status == Status::Approval && self.is_admin() {
            self.stop_approval();
            return true;
        }
        if self.status != Status::Running {
            return false;
        }
        self.status = Status::Stopped;
        if let Some(index) = self.next() {
            let entry = &mut self.entries[index];
            if entry.status == Status::Running && !matches!(entry.step, Step::CheckResource) {
                self.status = Status::NeedsReview;
                entry.detail =
                    "Buzu closed during this step. Verify what happened before continuing.".into();
            } else {
                entry.detail = "Buzu closed before the run finished.".into();
            }
            entry.status = self.status;
        } else {
            self.status = Status::Complete;
        }
        self.updated_at = time_ms();
        true
    }
    fn is_admin(&self) -> bool {
        self.entries
            .first()
            .is_some_and(|entry| entry.step.is_admin())
    }
    fn stop_approval(&mut self) {
        if let Some(index) = self.next() {
            let entry = &mut self.entries[index];
            if entry.step.is_admin() {
                entry.step.clear_admin();
                entry.status = Status::Stopped;
                entry.detail =
                    "PowerShell approval expired or was stopped. Start a new request to run it."
                        .into();
            }
        }
        self.status = Status::Stopped;
        self.updated_at = time_ms();
    }
}
#[derive(Clone, Deserialize, Serialize)]
struct Store {
    next_id: u64,
    recipes: Vec<Recipe>,
    runs: Vec<Run>,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            next_id: 1,
            recipes: vec![],
            runs: vec![],
        }
    }
}
impl Store {
    fn id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    fn run_mut(&mut self, id: u64) -> Result<&mut Run, String> {
        self.runs
            .iter_mut()
            .find(|run| run.id == id)
            .ok_or_else(|| "Run not found".into())
    }
}
struct Active {
    id: u64,
    cancel: watch::Sender<bool>,
}
struct Inner {
    store: Store,
    error: Option<String>,
    active: Option<Active>,
}
pub(crate) struct Service {
    file: PathBuf,
    inner: Mutex<Inner>,
}
impl Service {
    pub(crate) fn new(file: PathBuf) -> Self {
        let load = || -> Result<Store, String> {
            let size = match fs::metadata(&file) {
                Ok(info) => info.len(),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(Store::default())
                }
                Err(_) => return Err("Cannot open Actions storage".into()),
            };
            if size > 4_000_000 {
                return Err("Actions storage exceeds its size limit".into());
            }
            let store: Store = serde_json::from_slice(
                &fs::read(&file).map_err(|_| "Cannot read Actions storage")?,
            )
            .map_err(|_| "Actions storage is damaged")?;
            if store.next_id == 0
                || store.next_id > 9_000_000_000
                || store.recipes.len() > MAX_RECIPES
                || store.runs.len() > MAX_RUNS
                || store.recipes.iter().any(|recipe| {
                    recipe.steps.iter().any(Step::is_admin)
                        || validate_recipe(recipe.name.clone(), recipe.steps.clone()).is_err()
                })
                || store.runs.iter().any(|run| {
                    validate_recipe(
                        run.name.clone(),
                        run.entries.iter().map(|entry| entry.step.clone()).collect(),
                    )
                    .is_err()
                })
            {
                return Err("Actions storage is damaged".into());
            }
            Ok(store)
        };
        let (mut store, mut error) = match load() {
            Ok(store) => (store, None),
            Err(error) => (Store::default(), Some(error)),
        };
        let mut needs_save = false;
        for run in &mut store.runs {
            needs_save |= run.recover();
        }
        if needs_save {
            if let Err(cause) = write_local(&file, &store) {
                error = Some(cause);
            }
        }
        Self {
            file,
            inner: Mutex::new(Inner {
                store,
                error,
                active: None,
            }),
        }
    }
    fn change<T>(
        &self,
        inner: &mut Inner,
        edit: impl FnOnce(&mut Store) -> Result<T, String>,
    ) -> Result<T, String> {
        if let Some(error) = &inner.error {
            return Err(error.clone());
        }
        let mut next = inner.store.clone();
        let output = edit(&mut next)?;
        write_local(&self.file, &next)?;
        inner.store = next;
        Ok(output)
    }
    pub(crate) fn cancel_for_lifecycle(&self) {
        if let Some(active) = &self.inner.lock().unwrap().active {
            let _ = active.cancel.send(true);
        }
    }
}

pub(crate) fn interrupt_admin(app: &AppHandle) {
    let Some(service) = app.try_state::<Service>() else {
        return;
    };
    let mut inner = service.inner.lock().unwrap();
    let active = inner.active.as_ref().filter(|active| {
        inner
            .store
            .runs
            .iter()
            .any(|run| run.id == active.id && run.is_admin())
    });
    let mut updated = false;
    if let Some(active) = active {
        updated = active.cancel.send_if_modified(|stopped| {
            if *stopped {
                false
            } else {
                *stopped = true;
                true
            }
        });
    }
    let pending_id = inner
        .store
        .runs
        .iter()
        .find(|run| run.status == Status::Approval && run.is_admin())
        .map(|run| run.id);
    if let Some(id) = pending_id {
        if let Err(error) = service.change(&mut inner, |store| {
            store.run_mut(id)?.stop_approval();
            Ok(())
        }) {
            if let Ok(run) = inner.store.run_mut(id) {
                run.stop_approval();
            }
            inner.error = Some(error);
        }
        updated = true;
    }
    drop(inner);
    if updated {
        notify(app);
    }
}

fn notify(app: &AppHandle) {
    let _ = app.emit("buzu-actions-changed", ());
}
fn access(window: &WebviewWindow) -> Result<(), String> {
    crate::settings_window(window)?;
    if window.label() != "dashboard" {
        return Err("Open Buzu Actions first".into());
    }
    if crate::snapshot(window.app_handle())
        .settings
        .companion
        .privacy
    {
        return Err("Turn Privacy Shield off to open Actions".into());
    }
    Ok(())
}
fn check_work(app: &AppHandle) -> Result<(), String> {
    let snapshot = crate::snapshot(app);
    if snapshot.settings.companion.privacy || snapshot.suspended {
        return Err("Buzu Actions is paused".into());
    }
    Ok(())
}
#[tauri::command]
pub(crate) fn actions_state(window: WebviewWindow) -> Result<Value, String> {
    access(&window)?;
    let service = window.state::<Service>();
    let inner = service.inner.lock().unwrap();
    let review = inner.store.runs.iter().find_map(|run| {
        if run.status != Status::Approval {
            return None;
        }
        let index = run.next()?;
        if let Step::AdministratorPowerShell {
            pending: Some(pending),
            ..
        } = &run.entries[index].step
        {
            Some(serde_json::json!({"runId":run.id,"step":index,"request":pending.request}))
        } else {
            None
        }
    });
    Ok(
        serde_json::json!({"recipes":inner.store.recipes,"runs":inner.store.runs,"error":inner.error,
        "administratorReview":review,
        "stopping":inner.active.as_ref().filter(|active| *active.cancel.borrow()).map(|active| active.id)}),
    )
}
#[tauri::command]
pub(crate) fn actions_save(window: WebviewWindow, recipe: RecipeInput) -> Result<u64, String> {
    access(&window)?;
    if recipe.steps.iter().any(Step::is_admin) {
        return Err("Queue an administrator command in Computer Tools".into());
    }
    let (name, steps) = validate_recipe(recipe.name, recipe.steps)?;
    let service = window.state::<Service>();
    let id = service.change(&mut service.inner.lock().unwrap(), |store| {
        if let Some(id) = recipe.id {
            let item = store
                .recipes
                .iter_mut()
                .find(|item| item.id == id)
                .ok_or("Recipe not found")?;
            *item = Recipe { id, name, steps };
            return Ok(id);
        }
        if store.recipes.len() >= MAX_RECIPES {
            return Err("Delete a recipe before adding another".into());
        }
        let id = store.id();
        store.recipes.push(Recipe { id, name, steps });
        Ok(id)
    })?;
    notify(window.app_handle());
    Ok(id)
}
#[tauri::command]
pub(crate) fn actions_delete(window: WebviewWindow, id: u64) -> Result<(), String> {
    access(&window)?;
    let service = window.state::<Service>();
    service.change(&mut service.inner.lock().unwrap(), |store| {
        store.recipes.retain(|recipe| recipe.id != id);
        Ok(())
    })?;
    notify(window.app_handle());
    Ok(())
}
#[tauri::command]
pub(crate) async fn actions_discover_tools(
    window: WebviewWindow,
) -> Result<Vec<mcp::Tool>, String> {
    access(&window)?;
    context::recipe_tools(window.app_handle()).await
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Control {
    Start { recipe_id: u64 },
    Launch { app_id: u64 },
    ResumeSession { session_id: u64 },
    AdministratorPowerShell { request: admin_powershell::Request },
    Approve { run_id: u64, step: usize },
    Stop { run_id: u64 },
    Continue { run_id: u64 },
    Verified { run_id: u64, step: usize },
    Forget { run_id: u64 },
}

#[tauri::command]
pub(crate) fn actions_control(
    window: WebviewWindow,
    control: Control,
) -> Result<Option<u64>, String> {
    if matches!(control, Control::Launch { .. }) {
        crate::settings_window(&window)?;
    } else {
        access(&window)?;
    }
    let app = window.app_handle();
    let service = window.state::<Service>();
    let mut inner = service.inner.lock().unwrap();
    if let Control::Stop { run_id } = control {
        if let Some(active) = &inner.active {
            if active.id != run_id {
                return Err("A different recipe is running".into());
            }
            let _ = active.cancel.send(true);
        } else {
            service.change(&mut inner, |store| {
                let run = store.run_mut(run_id)?;
                if run.status != Status::Approval {
                    return Err("This run is already stopped".into());
                }
                run.stop_approval();
                Ok(())
            })?;
        }
        drop(inner);
        notify(app);
        return Ok(None);
    }
    if let Control::Forget { run_id } = control {
        service.change(&mut inner, |store| {
            let status = store.run_mut(run_id)?.status;
            if matches!(status, Status::Running | Status::Approval) {
                return Err("Stop this run before removing it".into());
            }
            store.runs.retain(|run| run.id != run_id);
            Ok(())
        })?;
        drop(inner);
        notify(app);
        return Ok(None);
    }
    check_work(app)?;
    let plan = match &control {
        Control::Launch { app_id } => Some(app_launch_plan(computer::approved(app, *app_id)?)),
        Control::ResumeSession { session_id } => {
            let session = computer::session(app, *session_id)?;
            if session.apps.is_empty() {
                return Err("This session contains only a saved chat".into());
            }
            Some((
                session.name,
                session
                    .apps
                    .into_iter()
                    .map(|app| Step::OpenApp { app })
                    .collect(),
            ))
        }
        Control::AdministratorPowerShell { request } => {
            request.validate()?;
            let revision = computer::administrator_revision(app)?;
            let command = request.is_command();
            let pending = admin_powershell::Pending {
                request: request.clone(),
                revision,
            };
            let name = if command {
                "Run Administrator PowerShell command"
            } else {
                "Open Administrator PowerShell"
            };
            Some((
                name.into(),
                vec![Step::AdministratorPowerShell {
                    command,
                    pending: Some(pending),
                }],
            ))
        }
        _ => None,
    };
    let (id, approved, cancel) = reserve_run(&service, &mut inner, control, plan)?;
    drop(inner);
    notify(app);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        execute(handle, id, approved, cancel, None).await;
    });
    Ok(Some(id))
}

fn app_launch_plan(program: AppLink) -> (String, Vec<Step>) {
    let name = format!("Open {}", program.name.chars().take(75).collect::<String>());
    (name, vec![Step::OpenApp { app: program }])
}

fn reserve_run(
    service: &Service,
    inner: &mut Inner,
    control: Control,
    plan: Option<(String, Vec<Step>)>,
) -> Result<(u64, Option<usize>, watch::Receiver<bool>), String> {
    if inner.active.is_some() {
        return Err("A recipe is already running".into());
    }
    let (id, approved) = service.change(inner, |store| prepare(store, control, plan))?;
    let (sender, cancel) = watch::channel(false);
    inner.active = Some(Active { id, cancel: sender });
    Ok((id, approved, cancel))
}

pub(crate) async fn open_direct(
    app: &AppHandle,
    program: AppLink,
    revision: u64,
    mut request_cancel: watch::Receiver<bool>,
) -> Result<(), String> {
    check_work(app)?;
    if *request_cancel.borrow() {
        return Err("Stopped before opening the application".into());
    }
    let service = app.state::<Service>();
    let (id, _, cancel) = reserve_run(
        &service,
        &mut service.inner.lock().unwrap(),
        Control::Launch { app_id: program.id },
        Some(app_launch_plan(program)),
    )?;
    notify(app);
    let handle = app.clone();
    let mut worker = tauri::async_runtime::spawn(async move {
        execute(handle, id, Some(0), cancel, Some(revision)).await;
    });
    let result = tokio::select! {
        biased;
        _ = async { let _ = request_cancel.wait_for(|stopped| *stopped).await; } => {
            if let Some(active) = service.inner.lock().unwrap().active.as_ref().filter(|active| active.id == id) {
                let _ = active.cancel.send(true);
            }
            worker.await
        }
        outcome = &mut worker => outcome,
    };
    result.map_err(|_| "Windows launch result is unavailable")?;

    let inner = service.inner.lock().unwrap();
    if let Some(error) = &inner.error {
        return Err(error.clone());
    }
    let run = inner
        .store
        .runs
        .iter()
        .find(|run| run.id == id)
        .ok_or("Windows launch result is unavailable")?;
    if run.status == Status::Complete {
        return Ok(());
    }
    Err(run
        .entries
        .first()
        .map(|entry| entry.detail.clone())
        .filter(|detail| !detail.is_empty())
        .unwrap_or_else(|| "Stopped before opening the application".into()))
}

fn prepare(
    store: &mut Store,
    control: Control,
    plan: Option<(String, Vec<Step>)>,
) -> Result<(u64, Option<usize>), String> {
    let target = match &control {
        Control::Approve { run_id, .. }
        | Control::Continue { run_id }
        | Control::Verified { run_id, .. } => Some(*run_id),
        _ => None,
    };
    if store
        .runs
        .iter()
        .any(|run| run.status == Status::Approval && Some(run.id) != target)
    {
        return Err("Review or stop the waiting recipe first".into());
    }
    let (run, approval) = match control {
        Control::Start { .. }
        | Control::Launch { .. }
        | Control::ResumeSession { .. }
        | Control::AdministratorPowerShell { .. } => {
            let (recipe_id, name, steps) = if let Control::Start { recipe_id } = control {
                let recipe = store
                    .recipes
                    .iter()
                    .find(|recipe| recipe.id == recipe_id)
                    .cloned()
                    .ok_or("Recipe not found")?;
                (Some(recipe.id), recipe.name, recipe.steps)
            } else {
                let (name, steps) = plan.ok_or("No action was selected")?;
                (None, name, steps)
            };
            let id = store.id();
            let now = time_ms();
            if store.runs.len() == MAX_RUNS {
                let index = store
                    .runs
                    .iter()
                    .rposition(|run| run.status != Status::NeedsReview)
                    .ok_or("Resolve or remove an older run before starting a new one")?;
                store.runs.remove(index);
            }
            store.runs.insert(
                0,
                Run {
                    id,
                    recipe_id,
                    name,
                    started_at: now,
                    updated_at: now,
                    status: Status::Running,
                    entries: steps
                        .into_iter()
                        .map(|step| Entry {
                            step,
                            status: Status::Pending,
                            detail: String::new(),
                        })
                        .collect(),
                },
            );
            (&mut store.runs[0], None)
        }
        Control::Approve { run_id, step } => {
            let run = store.run_mut(run_id)?;
            if run.status != Status::Approval
                || run.next() != Some(step)
                || run.entries[step].status != Status::Approval
            {
                return Err("This approval is no longer current".into());
            }
            (run, Some(step))
        }
        Control::Continue { run_id } => {
            let run = store.run_mut(run_id)?;
            if run.is_admin()
                || !matches!(run.status, Status::Failed | Status::Stopped)
                || run.next().is_none()
            {
                return Err("This run cannot be continued".into());
            }
            (run, None)
        }
        Control::Verified { run_id, step } => {
            let run = store.run_mut(run_id)?;
            if run.status != Status::NeedsReview
                || run.next() != Some(step)
                || run.entries[step].status != Status::NeedsReview
            {
                return Err("This step no longer needs verification".into());
            }
            run.entries[step].status = Status::Complete;
            run.entries[step].detail = "Marked complete by you after verification.".into();
            (run, None)
        }
        Control::Stop { .. } | Control::Forget { .. } => {
            return Err("Invalid run transition".into())
        }
    };
    run.status = Status::Running;
    run.updated_at = time_ms();
    Ok((run.id, approval))
}

fn begin_step(run: &mut Run, approved: Option<usize>, stopped: bool) -> Option<(usize, Step)> {
    run.updated_at = time_ms();
    let Some(index) = run.next() else {
        run.status = Status::Complete;
        return None;
    };
    if stopped {
        if run.is_admin() {
            run.stop_approval();
        } else {
            run.status = Status::Stopped;
        }
        return None;
    }
    let entry = &mut run.entries[index];
    if matches!(
        entry.step,
        Step::Tool { .. } | Step::OpenApp { .. } | Step::AdministratorPowerShell { .. }
    ) && approved != Some(index)
    {
        entry.status = Status::Approval;
        entry.detail.clear();
        run.status = Status::Approval;
        return None;
    }
    entry.status = Status::Running;
    entry.detail.clear();
    Some((index, entry.step.clone()))
}

async fn execute(
    app: AppHandle,
    id: u64,
    mut approved: Option<usize>,
    cancel: watch::Receiver<bool>,
    direct_revision: Option<u64>,
) {
    let service = app.state::<Service>();
    let outcome = async {
        loop {
            let stopped = *cancel.borrow() || check_work(&app).is_err();
            let step = service.change(&mut service.inner.lock().unwrap(), |store| {
                Ok(begin_step(store.run_mut(id)?, approved.take(), stopped))
            })?;
            notify(&app);
            let Some((index, step)) = step else {
                return Ok::<(), String>(());
            };
            let dispatched = Arc::new(AtomicBool::new(false));
            let result = match step {
                _ if *cancel.borrow() || check_work(&app).is_err() => {
                    Err("Stopped before starting this step".into())
                }
                Step::CheckResource => context::check_from_recipe(&app, cancel.clone()).await,
                Step::AdministratorPowerShell { pending, .. } => match pending {
                    Some(request) => {
                        admin_powershell::execute(&app, request, cancel.clone(), dispatched.clone())
                            .await
                    }
                    None => Err("This PowerShell review expired. Start a new request".into()),
                },
                Step::OpenApp { app: program } => {
                    computer::launch(
                        &app,
                        program,
                        cancel.clone(),
                        dispatched.clone(),
                        direct_revision,
                    )
                    .await
                }
                Step::Reminder { title, minutes } => {
                    context::schedule_from_recipe(&app, &title, minutes, false)
                        .map(|id| format!("Scheduled reminder #{id} in Notifications."))
                }
                Step::Focus { title, minutes } => {
                    context::schedule_from_recipe(&app, &title, minutes, true)
                        .map(|id| format!("Started focus timer #{id}. Find it in Notifications."))
                }
                Step::Tool { binding, arguments } => {
                    context::recipe_tool(&app, &binding, &arguments, &dispatched, cancel.clone())
                        .await
                }
            };
            let (status, detail) = match result {
                Ok(detail) => (Status::Complete, detail),
                Err(cause) if dispatched.load(Ordering::Acquire) => (
                    Status::NeedsReview,
                    format!("{cause}. Verify the result before continuing."),
                ),
                Err(cause) if cause == admin_powershell::DECLINED => (Status::Stopped, cause),
                Err(cause) if *cancel.borrow() || check_work(&app).is_err() => {
                    (Status::Stopped, cause)
                }
                Err(cause) => (Status::Failed, cause),
            };
            service.change(&mut service.inner.lock().unwrap(), |store| {
                let run = store.run_mut(id)?;
                let entry = &mut run.entries[index];
                entry.step.clear_admin();
                entry.status = status;
                entry.detail = detail;
                run.updated_at = time_ms();
                if status != Status::Complete {
                    run.status = status;
                }
                Ok(())
            })?;
            notify(&app);
            if status != Status::Complete {
                return Ok(());
            }
        }
    }
    .await;
    {
        let mut inner = service.inner.lock().unwrap();
        if let Err(error) = outcome {
            inner.error = Some(format!(
                "{error}. Actions is paused to preserve run history."
            ));
        }
        inner.active = None;
    }
    notify(&app);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn administrator_commands_require_review_and_cannot_be_restored_from_history() {
        let script = "Write-Output 'local test'";
        let request = admin_powershell::Request::Command {
            script: script.into(),
            keep_open: false,
        };
        let step = Step::AdministratorPowerShell {
            command: true,
            pending: Some(admin_powershell::Pending {
                request: request.clone(),
                revision: 2,
            }),
        };
        let mut store = Store::default();
        let (id, _) = prepare(
            &mut store,
            Control::AdministratorPowerShell { request },
            Some(("Admin QA".into(), vec![step])),
        )
        .unwrap();
        let run = store.run_mut(id).unwrap();
        assert!(begin_step(run, None, false).is_none());
        assert_eq!(run.status, Status::Approval);
        let bytes = serde_json::to_vec(&store).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains(script));
        let mut saved: Store = serde_json::from_slice(&bytes).unwrap();
        assert!(saved.run_mut(id).unwrap().recover());
        assert_eq!(saved.run_mut(id).unwrap().status, Status::Stopped);
        assert!(prepare(&mut saved, Control::Continue { run_id: id }, None).is_err());
        assert!(prepare(
            &mut saved,
            Control::Approve {
                run_id: id,
                step: 0
            },
            None
        )
        .is_err());
    }
    fn with_run(steps: Vec<Step>) -> (Store, u64) {
        let mut store = Store::default();
        let recipe_id = store.id();
        store.recipes.push(Recipe {
            id: recipe_id,
            name: "Test recipe".into(),
            steps,
        });
        let (run, _) = prepare(&mut store, Control::Start { recipe_id }, None).unwrap();
        (store, run)
    }
    fn sample_tool() -> Step {
        Step::Tool {
            binding: mcp::ToolBinding {
                connection_key: "a".repeat(64),
                definition: "b".repeat(64),
                source: "Example".into(),
                destination: "https://example.org/mcp".into(),
                name: "sample".into(),
                title: "Sample".into(),
            },
            arguments: serde_json::json!({}),
        }
    }
    #[test]
    fn approval_is_bound_to_current_run_and_step() {
        let (mut store, id) = with_run(vec![sample_tool(), sample_tool()]);
        assert!(begin_step(store.run_mut(id).unwrap(), None, false).is_none());
        assert!(prepare(
            &mut store,
            Control::Approve {
                run_id: id,
                step: 1
            },
            None
        )
        .is_err());
        let (_, approval) = prepare(
            &mut store,
            Control::Approve {
                run_id: id,
                step: 0,
            },
            None,
        )
        .unwrap();
        let run = store.run_mut(id).unwrap();
        assert_eq!(begin_step(run, approval, false).unwrap().0, 0);
        run.entries[0].status = Status::Complete;
        assert!(begin_step(run, None, false).is_none());
        assert_eq!(run.next(), Some(1));
    }
    #[test]
    fn restart_and_failure_do_not_replay_uncertain_effects() {
        let (mut store, id) = with_run(vec![
            Step::CheckResource,
            sample_tool(),
            Step::CheckResource,
        ]);
        let run = store.run_mut(id).unwrap();
        run.entries[0].status = Status::Complete;
        run.entries[1].status = Status::Running;
        assert!(run.recover());
        assert_eq!(run.status, Status::NeedsReview);
        assert!(prepare(&mut store, Control::Continue { run_id: id }, None).is_err());
        let (_, approval) = prepare(
            &mut store,
            Control::Verified {
                run_id: id,
                step: 1,
            },
            None,
        )
        .unwrap();
        assert_eq!(
            begin_step(store.run_mut(id).unwrap(), approval, false)
                .unwrap()
                .0,
            2
        );
    }
}
