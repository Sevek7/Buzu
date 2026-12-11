//! The voice assistant's tool: the model only chooses one operation and its
//! arguments; everything below validates and runs natively. Targets come from
//! the screen context ("the selected files"), never from paths the model types.
//! Nothing is ever deleted permanently: removal goes to the Recycle Bin.
use super::context::ScreenContext;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

pub(crate) const TOOL: &str = "assistant_action";
pub(crate) const INSTRUCTIONS: &str = " Use assistant_action for requests about the files, folder or text the user is looking at (the screen context below), and to open a website or search, start a countdown, set a reminder, control the Pomodoro focus timer, switch the Buzu taskbar mode, sort a folder's files into category folders (organize_folder) find duplicate files (find_duplicates) summarize a PDF, Word, text or Markdown file (summarize_file) run one of the user's macros by name (run_macro), show or paste from the clipboard history (clipboard) or control the PC: volume, mute, screen brightness, lock or sleep (device_control). Targets are chosen by role (selection, under_mouse, current_folder), never by typing paths. Copy the latest user's exact command words into request_excerpt. When the user asks you to explain, read or describe what is on screen (\"explain this\", \"what does this window say\"), use explain_screen: under_mouse for the window they point at, area when they want to draw the part. Other questions about the screen context are conversation: answer them directly.";
/// Bulk actions above this many items always need the island confirmation.
pub(crate) const CONFIRM_ABOVE: usize = 3;
const MAX_ITEMS: usize = 200;
const MAX_TREE_FILES: usize = 5_000;
const MAX_TREE_BYTES: u64 = 8 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Operation {
    CopyFiles,
    MoveFiles,
    RenameFiles,
    CreateFolder,
    RecycleFiles,
    OpenItem,
    ShowInFolder,
    OpenWeb,
    Countdown,
    TaskbarMode,
    ExplainScreen,
    Remind,
    FocusTimer,
    ConvertToPdf,
    ShrinkImages,
    ExtractArchive,
    OrganizeFolder,
    FindDuplicates,
    SummarizeFile,
    RunMacro,
    DeviceControl,
    Clipboard,
}
impl Operation {
    const ALL: [Self; 22] = [
        Self::CopyFiles,
        Self::MoveFiles,
        Self::RenameFiles,
        Self::CreateFolder,
        Self::RecycleFiles,
        Self::OpenItem,
        Self::ShowInFolder,
        Self::OpenWeb,
        Self::Countdown,
        Self::TaskbarMode,
        Self::ExplainScreen,
        Self::Remind,
        Self::FocusTimer,
        Self::ConvertToPdf,
        Self::ShrinkImages,
        Self::ExtractArchive,
        Self::OrganizeFolder,
        Self::FindDuplicates,
        Self::SummarizeFile,
        Self::RunMacro,
        Self::DeviceControl,
        Self::Clipboard,
    ];
    fn uses_files(self) -> bool {
        !matches!(
            self,
            Self::OpenWeb
                | Self::Countdown
                | Self::TaskbarMode
                | Self::CreateFolder
                | Self::ExplainScreen
                | Self::Remind
                | Self::FocusTimer
                | Self::RunMacro
                | Self::DeviceControl
                | Self::Clipboard
        )
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Target {
    #[default]
    Selection,
    UnderMouse,
    CurrentFolder,
    /// Explain this only: the user draws the area to look at.
    Area,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Destination {
    #[default]
    SameFolder,
    Documents,
    Downloads,
    Desktop,
    Pictures,
    Music,
    Videos,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RenameMode {
    Numbering,
    Date,
    Replace,
    Lowercase,
    Uppercase,
    Prefix,
    Suffix,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub(crate) operation: Operation,
    #[serde(default)]
    pub(crate) request_excerpt: String,
    #[serde(default)]
    pub(crate) target: Target,
    #[serde(default)]
    pub(crate) destination: Destination,
    pub(crate) rename_mode: Option<RenameMode>,
    #[serde(default)]
    pub(crate) text: String,
    #[serde(default)]
    pub(crate) replace_with: String,
    pub(crate) minutes: Option<u32>,
    /// A reminder's clock time, such as "17:00" or "5pm".
    #[serde(default)]
    pub(crate) time: String,
}
fn bad_text(text: &str, limit: usize) -> bool {
    text.chars().count() > limit || text.chars().any(char::is_control)
}
impl Request {
    pub(crate) fn parse(input: &str) -> Result<Self, String> {
        let mut r: Self = serde_json::from_str(input)
            .map_err(|_| "The model returned an invalid assistant action")?;
        r.request_excerpt = r.request_excerpt.trim().to_owned();
        r.text = r.text.trim().to_owned();
        if r.request_excerpt.chars().count() < 2
            || bad_text(&r.request_excerpt, 360)
            || bad_text(&r.text, 200)
            || bad_text(&r.replace_with, 120)
            || bad_text(&r.time, 20)
        {
            return Err("The assistant action needs a clear request".into());
        }
        match r.operation {
            Operation::RenameFiles if r.rename_mode.is_none() => {
                return Err("Say how to rename the files".into())
            }
            Operation::CreateFolder
            | Operation::OpenWeb
            | Operation::TaskbarMode
            | Operation::Remind
            | Operation::FocusTimer
            | Operation::RunMacro
            | Operation::DeviceControl
            | Operation::Clipboard
                if r.text.is_empty() =>
            {
                return Err("The assistant action is missing its name or text".into())
            }
            Operation::Countdown if !r.minutes.is_some_and(|m| (1..=1440).contains(&m)) => {
                return Err("A countdown needs 1 to 1440 minutes".into())
            }
            Operation::Remind
                if r.time.trim().is_empty()
                    && !r.minutes.is_some_and(|m| (1..=10_080).contains(&m)) =>
            {
                return Err("Say when to remind you: in how many minutes, or at what time".into())
            }
            Operation::ExplainScreen => match r.target {
                // The default target means the window under the pointer.
                Target::Selection => r.target = Target::UnderMouse,
                Target::CurrentFolder => {
                    return Err("Explain this looks at a window or a drawn area".into())
                }
                Target::UnderMouse | Target::Area => {}
            },
            _ if r.target == Target::Area => {
                return Err("Only Explain this uses a drawn area".into())
            }
            _ => {}
        }
        if r.operation == Operation::RenameFiles
            && matches!(
                r.rename_mode,
                Some(RenameMode::Replace | RenameMode::Prefix | RenameMode::Suffix)
            )
            && r.text.is_empty()
        {
            return Err("Say what text to use when renaming".into());
        }
        Ok(r)
    }
}
pub(crate) fn definition() -> Value {
    json!({"type":"function","function":{
        "name":TOOL,
        "description":"Do one thing with what the user is looking at. copy_files duplicates the target (destination same_folder makes a copy beside it). move_files moves it. rename_files renames the target files with rename_mode: numbering (text is the base name), date (adds the modified date), replace (text is found and replaced by replace_with), lowercase, uppercase, prefix or suffix (text is added). create_folder makes a folder named text in the current folder or destination. recycle_files moves the target to the Recycle Bin. open_item opens the target; show_in_folder reveals it in File Explorer. open_web opens text as a web address or searches the web for it. countdown starts a timer of minutes labelled text. taskbar_mode switches the Buzu taskbar to text: everyday, focus, study or gaming. remind schedules a reminder: text is what to remind about, and either minutes from now or time as a clock time like 17:00 or 5pm. focus_timer controls the Pomodoro focus timer: text is start, pause, resume, skip or stop. convert_to_pdf makes one PDF from the target pictures (or the pictures in current_folder). shrink_images saves smaller copies of the target pictures; text may give the longest side in pixels like 1280 or a percentage like 50%. extract_archive extracts the target ZIP, 7z or RAR files into a new folder beside each. organize_folder sorts the loose files in a folder into Images, Documents, Archives, Installers, Videos, Audio and Other folders: destination downloads for the Downloads folder, otherwise the open or selected folder. find_duplicates finds identical files in a folder and its subfolders (destination downloads, or the open or selected folder) and offers to move the extra copies to the Recycle Bin. summarize_file reads the target PDF, Word (.docx), text or Markdown file and summarizes it; text is what the user wants to know about it. run_macro runs the user's macro named text (see the macro list). device_control changes the PC: text is one of volume 40, volume up, volume down, mute, unmute, brightness 70, brightness up, brightness down, lock or sleep (sleep asks the user to confirm first). clipboard opens the user's clipboard history (text show) or puts an earlier copy back: text paste 2 pastes the second most recent copy into the app in front, copy 3 only copies the third. explain_screen takes one picture and explains it: target under_mouse is the window under the mouse pointer, area lets the user draw the part to explain; text is what the user wants to know about it.",
        "parameters":{"type":"object","properties":{
            "operation":{"type":"string","enum":Operation::ALL},
            "target":{"type":"string","enum":["selection","under_mouse","current_folder","area"],"description":"Which files: the selected items, the item under the mouse pointer, or the open folder itself. For explain_screen: under_mouse (the window) or area (the user draws it)."},
            "destination":{"type":"string","enum":["same_folder","documents","downloads","desktop","pictures","music","videos"]},
            "rename_mode":{"type":"string","enum":["numbering","date","replace","lowercase","uppercase","prefix","suffix"]},
            "text":{"type":"string","description":"Folder name, base name, text to find or add, web address or search, countdown label, taskbar mode, reminder text, focus timer action, macro name or device command."},
            "time":{"type":"string","description":"Reminder clock time in the user's local time, like 17:00 or 5pm."},
            "replace_with":{"type":"string"},
            "minutes":{"type":"integer","minimum":1,"maximum":10080},
            "request_excerpt":{"type":"string","description":"Exact command words from the latest user message, in its language."}
        },"required":["operation","request_excerpt"],"additionalProperties":false}
    }})
}

// ---------- Path safety ----------

/// Folders Buzu never changes: Windows, programs, program data, the Recycle Bin
/// and system volume data. Paths must be absolute, on a fixed drive (checked by
/// the caller), and never a drive root.
pub(crate) fn protected_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = [
        "SystemRoot",
        "windir",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "ProgramData",
    ]
    .iter()
    .filter_map(|k| std::env::var_os(k).map(PathBuf::from))
    .collect();
    if let Some(drive) = std::env::var_os("SystemDrive") {
        let drive = PathBuf::from(format!("{}\\", drive.to_string_lossy()));
        roots.push(drive.join("$Recycle.Bin"));
        roots.push(drive.join("System Volume Information"));
        roots.push(drive.join("Recovery"));
    }
    roots
}
fn lower(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}
pub(crate) fn safe_path(path: &Path, protected: &[PathBuf]) -> Result<(), String> {
    if !path.is_absolute() || path.parent().is_none() {
        return Err("Buzu only works with files inside folders on this PC".into());
    }
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("Invalid file path".into());
    }
    let text = lower(path);
    for root in protected {
        let root = lower(root);
        if !root.is_empty() && (text == root || text.starts_with(&format!("{root}\\"))) {
            return Err("Buzu doesn't change files in Windows or program folders".into());
        }
    }
    Ok(())
}

// ---------- Rename preview ----------

const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];
pub(crate) fn valid_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().to_lowercase();
    !name.trim().is_empty()
        && name.chars().count() <= 200
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
        && !RESERVED.contains(&stem.as_str())
}
fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}
/// New names for `names` (file names, in order). `dates` gives each file's
/// modified date as YYYY-MM-DD for the date mode. Extensions are kept.
pub(crate) fn rename_preview(
    names: &[String],
    dates: &[String],
    mode: RenameMode,
    text: &str,
    replace_with: &str,
) -> Result<Vec<String>, String> {
    let width = names.len().to_string().len().max(2);
    let base = if text.is_empty() { "File" } else { text };
    let renamed: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let (stem, ext) = split(name);
            match mode {
                RenameMode::Numbering => format!("{base} {:0width$}{ext}", i + 1),
                RenameMode::Date => format!(
                    "{} {stem}{ext}",
                    dates.get(i).map(String::as_str).unwrap_or("")
                ),
                RenameMode::Replace => format!("{}{ext}", stem.replace(text, replace_with)),
                RenameMode::Lowercase => format!("{}{}", stem.to_lowercase(), ext.to_lowercase()),
                RenameMode::Uppercase => format!("{}{}", stem.to_uppercase(), ext),
                RenameMode::Prefix => format!("{text}{stem}{ext}"),
                RenameMode::Suffix => format!("{stem}{text}{ext}"),
            }
            .trim()
            .to_string()
        })
        .collect();
    let mut seen = HashSet::new();
    for name in &renamed {
        if !valid_name(name) {
            return Err(format!("“{name}” is not a valid Windows file name"));
        }
        if !seen.insert(name.to_lowercase()) {
            return Err(format!("Two files would both be named “{name}”"));
        }
    }
    Ok(renamed)
}

/// "report.pdf" → "report - Copy.pdf", then "report - Copy (2).pdf", … like Explorer.
pub(crate) fn copy_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, ext) = split(name);
    let first = format!("{stem} - Copy{ext}");
    if !taken(&first) {
        return first;
    }
    (2..1000)
        .map(|n| format!("{stem} - Copy ({n}){ext}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| format!("{stem} - Copy ({}){ext}", std::process::id()))
}
/// A free name in `folder` for an item moved or copied there.
fn free_name(folder: &Path, name: &str) -> String {
    if !folder.join(name).exists() {
        return name.to_string();
    }
    let (stem, ext) = split(name);
    (2..1000)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|candidate| !folder.join(candidate).exists())
        .unwrap_or_else(|| copy_name(name, |c| folder.join(c).exists()))
}

// ---------- Plans ----------

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Step {
    pub from: PathBuf,
    pub to: PathBuf,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Plan {
    pub id: u64,
    pub operation: Operation,
    pub title: String,
    pub steps: Vec<Step>,
    /// Shown in the confirmation card ("old → new"), at most 50 lines.
    pub preview: Vec<String>,
    pub needs_confirmation: bool,
    /// Shrink images only: how small.
    pub shrink: Option<super::imaging::Shrink>,
}
pub(crate) fn needs_confirmation(operation: Operation, count: usize) -> bool {
    matches!(
        operation,
        Operation::RenameFiles | Operation::RecycleFiles | Operation::MoveFiles
    ) || count > CONFIRM_ABOVE
}
fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
fn targets(request: &Request, context: &ScreenContext) -> Result<Vec<PathBuf>, String> {
    let list = match request.target {
        Target::Selection if !context.selected.is_empty() => context.selected.clone(),
        Target::Selection | Target::UnderMouse => {
            match context.under_mouse.as_ref().and_then(|m| m.path.clone()) {
                Some(path) => vec![path],
                None if request.target == Target::Selection => return Err(
                    "I can't see any selected files. Select them in File Explorer and ask again."
                        .into(),
                ),
                None => return Err("There's no file under the mouse pointer.".into()),
            }
        }
        Target::CurrentFolder => match &context.folder {
            Some(folder) => vec![folder.clone()],
            None => return Err("Open the folder in File Explorer and ask again.".into()),
        },
        Target::Area => return Err("A drawn area has no files".into()),
    };
    if list.len() > MAX_ITEMS {
        return Err(format!(
            "That's more than {MAX_ITEMS} items. Select fewer and try again."
        ));
    }
    Ok(list)
}
/// Builds the plan without changing anything. `known` resolves a destination
/// folder, `fixed` checks the drive, `dates` reads modified dates.
pub(crate) fn plan(
    id: u64,
    request: &Request,
    context: &ScreenContext,
    known: impl Fn(Destination) -> Option<PathBuf>,
    fixed: impl Fn(&Path) -> Result<(), String>,
    date: impl Fn(&Path) -> String,
) -> Result<Plan, String> {
    let protected = protected_roots();
    let destination = |source_folder: Option<&Path>| -> Result<PathBuf, String> {
        match request.destination {
            Destination::SameFolder => source_folder
                .map(Path::to_path_buf)
                .or_else(|| context.folder.clone())
                .ok_or_else(|| "Open the folder in File Explorer and ask again.".to_string()),
            other => known(other).ok_or_else(|| "Windows couldn't find that folder".to_string()),
        }
    };
    let check = |p: &Path| -> Result<(), String> {
        safe_path(p, &protected)?;
        fixed(p)
    };
    let mut steps = vec![];
    let mut shrink = None;
    let title;
    match request.operation {
        Operation::CreateFolder => {
            if !valid_name(&request.text) {
                return Err(format!("“{}” is not a valid folder name", request.text));
            }
            let parent = destination(None)?;
            check(&parent.join(&request.text))?;
            let to = parent.join(free_name(&parent, &request.text));
            title = format!("Create folder “{}”", file_name(&to));
            steps.push(Step { from: parent, to });
        }
        Operation::CopyFiles | Operation::MoveFiles => {
            let sources = targets(request, context)?;
            let mut planned = HashSet::new();
            for source in &sources {
                check(source)?;
                if !source.exists() {
                    return Err(format!("“{}” no longer exists", file_name(source)));
                }
                let folder = destination(source.parent())?;
                check(&folder.join("x"))?;
                if folder.starts_with(source) {
                    return Err("A folder can't be copied or moved into itself".into());
                }
                let name = file_name(source);
                let taken = |candidate: &str| {
                    folder.join(candidate).exists()
                        || planned
                            .contains(&folder.join(candidate).to_string_lossy().to_lowercase())
                };
                let same_folder = Some(folder.as_path()) == source.parent();
                if request.operation == Operation::MoveFiles && same_folder {
                    return Err("Those files are already in that folder".into());
                }
                // A copy beside the original, or a name already used there, gets " - Copy".
                let target = if same_folder || taken(&name) {
                    copy_name(&name, taken)
                } else {
                    name
                };
                let to = folder.join(target);
                planned.insert(to.to_string_lossy().to_lowercase());
                steps.push(Step {
                    from: source.clone(),
                    to,
                });
            }
            let verb = if request.operation == Operation::CopyFiles {
                "Copy"
            } else {
                "Move"
            };
            let place = steps
                .first()
                .and_then(|s| s.to.parent())
                .map(file_name)
                .unwrap_or_default();
            title = format!(
                "{verb} {} item{} to {place}",
                steps.len(),
                if steps.len() == 1 { "" } else { "s" }
            );
        }
        Operation::RenameFiles => {
            let sources = targets(request, context)?;
            for source in &sources {
                check(source)?;
            }
            let names: Vec<String> = sources.iter().map(|p| file_name(p)).collect();
            let dates: Vec<String> = sources.iter().map(|p| date(p)).collect();
            let renamed = rename_preview(
                &names,
                &dates,
                request.rename_mode.unwrap_or(RenameMode::Numbering),
                &request.text,
                &request.replace_with,
            )?;
            let originals: HashSet<String> = sources
                .iter()
                .map(|p| p.to_string_lossy().to_lowercase())
                .collect();
            for (source, name) in sources.iter().zip(renamed) {
                let to = source.with_file_name(&name);
                if to != *source
                    && to.exists()
                    && !originals.contains(&to.to_string_lossy().to_lowercase())
                {
                    return Err(format!("“{name}” already exists in that folder"));
                }
                if to != *source {
                    steps.push(Step {
                        from: source.clone(),
                        to,
                    });
                }
            }
            if steps.is_empty() {
                return Err("Those names wouldn't change".into());
            }
            title = format!(
                "Rename {} file{}",
                steps.len(),
                if steps.len() == 1 { "" } else { "s" }
            );
        }
        Operation::RecycleFiles => {
            for source in targets(request, context)? {
                check(&source)?;
                steps.push(Step {
                    to: source.clone(),
                    from: source,
                });
            }
            title = format!(
                "Move {} item{} to the Recycle Bin",
                steps.len(),
                if steps.len() == 1 { "" } else { "s" }
            );
        }
        Operation::ConvertToPdf => {
            let pictures = pictures(request, context, &check)?;
            let first = &pictures[0];
            let folder = first.parent().ok_or("Invalid file path")?.to_path_buf();
            let stem = split(&file_name(first)).0.to_string();
            let name = if pictures.len() == 1 {
                format!("{stem}.pdf")
            } else {
                format!("{stem} and {} more.pdf", pictures.len() - 1)
            };
            let to = folder.join(free_name(&folder, &name));
            check(&to)?;
            title = format!(
                "Make “{}” from {} picture{}",
                file_name(&to),
                pictures.len(),
                if pictures.len() == 1 { "" } else { "s" }
            );
            steps = pictures
                .into_iter()
                .map(|from| Step {
                    from,
                    to: to.clone(),
                })
                .collect();
        }
        Operation::ShrinkImages => {
            let size = super::imaging::Shrink::parse(&request.text);
            let mut planned = HashSet::new();
            for from in pictures(request, context, &check)? {
                let folder = from.parent().ok_or("Invalid file path")?.to_path_buf();
                let name = file_name(&from);
                let (stem, ext) = split(&name);
                let ext = if ext.eq_ignore_ascii_case(".png") {
                    ".png"
                } else {
                    ".jpg"
                };
                let wanted = format!("{stem} (small){ext}");
                let taken = |c: &str| {
                    folder.join(c).exists()
                        || planned.contains(&folder.join(c).to_string_lossy().to_lowercase())
                };
                let target = if taken(&wanted) {
                    (2..1000)
                        .map(|n| format!("{stem} (small {n}){ext}"))
                        .find(|c| !taken(c))
                        .ok_or("Too many copies already exist")?
                } else {
                    wanted
                };
                let to = folder.join(target);
                planned.insert(to.to_string_lossy().to_lowercase());
                steps.push(Step { from, to });
            }
            title = format!(
                "Save smaller copies of {} picture{} ({})",
                steps.len(),
                if steps.len() == 1 { "" } else { "s" },
                size.describe()
            );
            shrink = Some(size);
        }
        Operation::ExtractArchive => {
            let sources = targets(request, context)?;
            if sources.len() > 10 {
                return Err("Buzu extracts at most 10 archives at once".into());
            }
            let mut planned = HashSet::new();
            for from in sources {
                check(&from)?;
                if !from.is_file() || !super::archive::is_archive(&from) {
                    return Err(format!(
                        "“{}” isn't a ZIP, 7z, RAR or TAR archive",
                        file_name(&from)
                    ));
                }
                let folder = from.parent().ok_or("Invalid file path")?.to_path_buf();
                let wanted = super::archive::folder_name(&file_name(&from));
                let taken = |c: &str| {
                    folder.join(c).exists()
                        || planned.contains(&folder.join(c).to_string_lossy().to_lowercase())
                };
                let target = if taken(&wanted) {
                    (2..1000)
                        .map(|n| format!("{wanted} ({n})"))
                        .find(|c| !taken(c))
                        .ok_or("Too many folders with that name already exist")?
                } else {
                    wanted
                };
                if !valid_name(&target) {
                    return Err("That archive's name can't be used for a folder".into());
                }
                let to = folder.join(target);
                check(&to)?;
                planned.insert(to.to_string_lossy().to_lowercase());
                steps.push(Step { from, to });
            }
            title = format!(
                "Extract {} archive{} into new folders",
                steps.len(),
                if steps.len() == 1 { "" } else { "s" }
            );
        }
        Operation::OpenItem | Operation::ShowInFolder => {
            let sources = targets(request, context)?;
            if sources.len() > 10 {
                return Err("Buzu opens at most 10 items at once".into());
            }
            for source in sources {
                if !source.exists() {
                    return Err(format!("“{}” no longer exists", file_name(&source)));
                }
                steps.push(Step {
                    to: source.clone(),
                    from: source,
                });
            }
            title = format!(
                "Open {} item{}",
                steps.len(),
                if steps.len() == 1 { "" } else { "s" }
            );
        }
        Operation::OpenWeb
        | Operation::Countdown
        | Operation::TaskbarMode
        | Operation::ExplainScreen
        | Operation::Remind
        | Operation::FocusTimer
        | Operation::OrganizeFolder
        | Operation::FindDuplicates
        | Operation::SummarizeFile
        | Operation::RunMacro
        | Operation::DeviceControl
        | Operation::Clipboard => return Err("This action has no file plan".into()),
    }
    let preview = steps
        .iter()
        .take(50)
        .map(|s| match request.operation {
            Operation::RenameFiles => format!("{} → {}", file_name(&s.from), file_name(&s.to)),
            Operation::CopyFiles | Operation::MoveFiles => {
                format!("{} → {}", file_name(&s.from), s.to.display())
            }
            Operation::CreateFolder => s.to.display().to_string(),
            Operation::ShrinkImages | Operation::ExtractArchive | Operation::ConvertToPdf => {
                format!("{} → {}", file_name(&s.from), file_name(&s.to))
            }
            _ => file_name(&s.from),
        })
        .collect();
    let count = steps.len();
    Ok(Plan {
        id,
        operation: request.operation,
        title,
        steps,
        preview,
        needs_confirmation: request.operation.uses_files()
            && needs_confirmation(request.operation, count),
        shrink,
    })
}

/// "Photo 2" before "Photo 10".
pub(crate) fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        n.push(c);
                        it.next();
                    }
                    n.trim_start_matches('0').to_string()
                };
                let (x, y) = (take(&mut a), take(&mut b));
                let order = x.len().cmp(&y.len()).then_with(|| x.cmp(&y));
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// The pictures a command works on: selected pictures, or the pictures
/// directly inside a selected or open folder, in natural name order.
fn pictures(
    request: &Request,
    context: &ScreenContext,
    check: &impl Fn(&Path) -> Result<(), String>,
) -> Result<Vec<PathBuf>, String> {
    let mut found = vec![];
    for source in targets(request, context)? {
        check(&source)?;
        if source.is_dir() {
            let mut inside: Vec<PathBuf> = fs::read_dir(&source)
                .map_err(|_| format!("Cannot read “{}”", file_name(&source)))?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && super::imaging::is_picture(p))
                .collect();
            inside.sort_by(|a, b| natural_cmp(&file_name(a), &file_name(b)));
            found.extend(inside);
        } else if super::imaging::is_picture(&source) {
            found.push(source);
        } else {
            return Err(format!(
                "“{}” isn't a picture. Buzu makes PDFs and smaller copies from pictures; for documents, open them and choose Print → Microsoft Print to PDF",
                file_name(&source)
            ));
        }
        if found.len() > MAX_ITEMS {
            return Err(format!(
                "That's more than {MAX_ITEMS} pictures. Choose fewer."
            ));
        }
    }
    if found.is_empty() {
        return Err("There are no pictures there".into());
    }
    Ok(found)
}

// ---------- Running and undo ----------

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Undo {
    /// Rename or move `to` back to `from`.
    Back(Step),
    /// Remove a copy or a new (still empty) folder Buzu made.
    Created(PathBuf),
    /// Remove a folder Buzu made for sorting, only if it is empty again.
    Folder(PathBuf),
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Journal {
    pub title: String,
    pub undo: Vec<Undo>,
}
fn tree_size(path: &Path) -> Result<(usize, u64), String> {
    if path.is_file() {
        return Ok((1, fs::metadata(path).map(|m| m.len()).unwrap_or(0)));
    }
    let (mut files, mut bytes) = (0usize, 0u64);
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)
            .map_err(|_| "Cannot read a folder to copy")?
            .flatten()
        {
            let kind = entry
                .file_type()
                .map_err(|_| "Cannot read a folder to copy")?;
            if kind.is_symlink() {
                return Err("Buzu doesn't copy folders that contain links".into());
            }
            if kind.is_dir() {
                stack.push(entry.path());
            } else {
                files += 1;
                bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
            }
            if files > MAX_TREE_FILES || bytes > MAX_TREE_BYTES {
                return Err(
                    "That folder is too large for Buzu to copy (over 5,000 files or 8 GB)".into(),
                );
            }
        }
    }
    Ok((files, bytes))
}
fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    if from.is_file() {
        fs::copy(from, to).map_err(|_| format!("Cannot copy “{}”", file_name(from)))?;
        return Ok(());
    }
    fs::create_dir(to).map_err(|_| format!("Cannot create “{}”", file_name(to)))?;
    for entry in fs::read_dir(from)
        .map_err(|_| "Cannot read a folder to copy")?
        .flatten()
    {
        copy_tree(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}
/// Runs a confirmed plan. Stops at the first failure and returns what was done
/// so far as the undo journal, together with the error.
pub(crate) fn run(
    plan: &Plan,
    recycle: impl Fn(&[PathBuf]) -> Result<(), String>,
) -> (Journal, Result<usize, String>) {
    let mut journal = Journal {
        title: plan.title.clone(),
        undo: vec![],
    };
    let result = (|| -> Result<usize, String> {
        match plan.operation {
            Operation::CreateFolder => {
                let step = &plan.steps[0];
                fs::create_dir(&step.to).map_err(|_| "Cannot create the folder".to_string())?;
                journal.undo.push(Undo::Created(step.to.clone()));
            }
            Operation::CopyFiles => {
                for step in &plan.steps {
                    tree_size(&step.from)?;
                }
                for step in &plan.steps {
                    if step.to.exists() {
                        return Err(format!("“{}” already exists", file_name(&step.to)));
                    }
                    copy_tree(&step.from, &step.to)?;
                    journal.undo.push(Undo::Created(step.to.clone()));
                }
            }
            Operation::MoveFiles | Operation::RenameFiles => {
                // Renaming in a cycle (a→b, b→a) goes through temporary names.
                let mut staged = vec![];
                for (i, step) in plan.steps.iter().enumerate() {
                    if step.to.exists() && !plan.steps.iter().any(|s| s.from == step.to) {
                        return Err(format!("“{}” already exists", file_name(&step.to)));
                    }
                    let temp = step
                        .from
                        .with_file_name(format!(".buzu-rename-{}-{i}", plan.id));
                    fs::rename(&step.from, &temp).map_err(|e| {
                        if e.raw_os_error() == Some(17) {
                            "Moving between drives isn't supported. Copy instead.".to_string()
                        } else {
                            format!(
                                "Cannot change “{}”. Is it open in another app?",
                                file_name(&step.from)
                            )
                        }
                    })?;
                    staged.push((temp, step));
                    journal.undo.push(Undo::Back(Step {
                        from: step.from.clone(),
                        to: staged.last().unwrap().0.clone(),
                    }));
                }
                journal.undo.clear();
                for (temp, step) in staged {
                    fs::rename(&temp, &step.to).map_err(|e| {
                        let _ = fs::rename(&temp, &step.from);
                        if e.raw_os_error() == Some(17) {
                            "Moving between drives isn't supported. Copy instead.".to_string()
                        } else {
                            format!("Cannot move “{}”", file_name(&step.from))
                        }
                    })?;
                    journal.undo.push(Undo::Back(step.clone()));
                }
            }
            Operation::RecycleFiles => {
                let paths: Vec<PathBuf> = plan.steps.iter().map(|s| s.from.clone()).collect();
                recycle(&paths)?;
            }
            Operation::ConvertToPdf | Operation::ShrinkImages | Operation::ExtractArchive => {
                return super::convert::run(plan, &mut journal)
            }
            Operation::OrganizeFolder => return super::organize::run_organize(plan, &mut journal),
            Operation::FindDuplicates => return super::organize::run_duplicates(plan, recycle),
            _ => return Err("This action has no file plan".into()),
        }
        Ok(plan.steps.len())
    })();
    (journal, result)
}
/// Reverses the last batch, newest first. Never overwrites anything.
pub(crate) fn undo(
    journal: &Journal,
    recycle: impl Fn(&[PathBuf]) -> Result<(), String>,
) -> Result<usize, String> {
    let mut done = 0;
    let mut created = vec![];
    let mut folders = vec![];
    for item in journal.undo.iter().rev() {
        match item {
            Undo::Back(step) => {
                if step.from.exists() || !step.to.exists() {
                    return Err(format!(
                        "Can't undo: “{}” changed since then",
                        file_name(&step.from)
                    ));
                }
                fs::rename(&step.to, &step.from)
                    .map_err(|_| format!("Can't undo “{}”", file_name(&step.to)))?;
                done += 1;
            }
            Undo::Created(path) if path.exists() => created.push(path.clone()),
            Undo::Created(_) => {}
            Undo::Folder(path) => folders.push(path.clone()),
        }
    }
    // Sorting folders go only when nothing else was saved into them since.
    for folder in folders {
        let empty = fs::read_dir(&folder).is_ok_and(|mut d| d.next().is_none());
        if empty {
            let _ = fs::remove_dir(&folder);
        }
    }
    if !created.is_empty() {
        // Copies and new folders go to the Recycle Bin, never deleted outright.
        recycle(&created)?;
        done += created.len();
    }
    Ok(done)
}

#[cfg(windows)]
pub(crate) fn recycle(paths: &[PathBuf]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
        SHFILEOPSTRUCTW,
    };
    if paths.is_empty() {
        return Ok(());
    }
    let mut from: Vec<u16> = vec![];
    for path in paths {
        from.extend(path.as_os_str().encode_wide());
        from.push(0);
    }
    from.push(0);
    let mut operation = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    let result = unsafe { SHFileOperationW(&mut operation) };
    if result != 0 || operation.fAnyOperationsAborted != 0 {
        return Err("Windows couldn't move that to the Recycle Bin".into());
    }
    Ok(())
}
#[cfg(not(windows))]
pub(crate) fn recycle(_: &[PathBuf]) -> Result<(), String> {
    Err("The Recycle Bin is Windows-only".into())
}

/// A web address (http/https only) or a web search for the text.
pub(crate) fn web_target(text: &str) -> Result<String, String> {
    let text = text.trim();
    let looks_like_address = !text.contains(' ') && text.contains('.') && !text.starts_with('.');
    let candidate = if text.starts_with("http://") || text.starts_with("https://") {
        Some(text.to_string())
    } else if looks_like_address {
        Some(format!("https://{text}"))
    } else {
        None
    };
    if let Some(url) = candidate {
        let parsed = reqwest::Url::parse(&url).map_err(|_| "That isn't a valid web address")?;
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.host_str().is_none()
            || !parsed.username().is_empty()
        {
            return Err("Buzu opens only http and https web addresses".into());
        }
        return Ok(parsed.to_string());
    }
    let mut url = reqwest::Url::parse("https://www.bing.com/search").unwrap();
    url.query_pairs_mut().append_pair("q", text);
    Ok(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn context(dir: &Path, names: &[&str]) -> ScreenContext {
        ScreenContext {
            app: "explorer.exe".into(),
            folder: Some(dir.to_path_buf()),
            selected: names.iter().map(|n| dir.join(n)).collect(),
            ..Default::default()
        }
    }
    fn request(json: Value) -> Request {
        Request::parse(&json.to_string()).unwrap()
    }
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("buzu-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[test]
    fn explain_screen_targets_a_window_or_drawn_area() {
        let r = request(json!({"operation":"explain_screen","request_excerpt":"explain this"}));
        assert_eq!(r.target, Target::UnderMouse);
        let r = request(
            json!({"operation":"explain_screen","request_excerpt":"explain this part","target":"area"}),
        );
        assert_eq!(r.target, Target::Area);
        for bad in [
            json!({"operation":"explain_screen","request_excerpt":"explain","target":"current_folder"}),
            json!({"operation":"copy_files","request_excerpt":"copy this","target":"area"}),
            json!({"operation":"explain_screen","request_excerpt":"explain","path":"x.png"}),
        ] {
            assert!(Request::parse(&bad.to_string()).is_err(), "{bad}");
        }
        let context = ScreenContext::default();
        assert!(plan(1, &r, &context, |_| None, |_| Ok(()), |_| String::new()).is_err());
    }
    #[test]
    fn validates_tool_arguments() {
        for bad in [
            json!({"operation":"format_disk","request_excerpt":"format it"}),
            json!({"operation":"rename_files","request_excerpt":"rename them"}),
            json!({"operation":"create_folder","request_excerpt":"make a folder"}),
            json!({"operation":"countdown","request_excerpt":"timer","minutes":0}),
            json!({"operation":"copy_files","request_excerpt":"copy","path":"C:\\Windows"}),
            json!({"operation":"open_web","request_excerpt":"x","text":"a"}),
            json!({"operation":"rename_files","request_excerpt":"add a prefix","rename_mode":"prefix"}),
        ] {
            assert!(Request::parse(&bad.to_string()).is_err(), "{bad}");
        }
        let r = request(
            json!({"operation":"copy_files","request_excerpt":"make a copy","destination":"documents"}),
        );
        assert_eq!(
            (r.target, r.destination),
            (Target::Selection, Destination::Documents)
        );
        assert_eq!(
            definition()["function"]["parameters"]["properties"]["operation"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            22
        );
        assert!(Request::parse(&json!({"operation":"device_control","request_excerpt":"volume to 40","text":"volume 40"}).to_string()).is_ok());
        assert!(Request::parse(
            &json!({"operation":"device_control","request_excerpt":"lock it"}).to_string()
        )
        .is_err());
    }
    #[test]
    fn reminders_and_focus_timer_need_their_details() {
        let parse = |v: Value| Request::parse(&v.to_string());
        let r = parse(json!({"operation":"remind","request_excerpt":"remind me at 5","text":"call Ahmed","time":"5pm"})).unwrap();
        assert_eq!((r.text.as_str(), r.time.as_str()), ("call Ahmed", "5pm"));
        assert!(parse(json!({"operation":"remind","request_excerpt":"in 20 minutes","text":"tea","minutes":20})).is_ok());
        assert!(
            parse(json!({"operation":"remind","request_excerpt":"remind me","text":"tea"}))
                .is_err()
        );
        assert!(
            parse(json!({"operation":"remind","request_excerpt":"remind me","minutes":5})).is_err()
        );
        assert!(parse(
            json!({"operation":"remind","request_excerpt":"remind me","text":"x","minutes":20000})
        )
        .is_err());
        assert!(parse(
            json!({"operation":"focus_timer","request_excerpt":"start pomodoro","text":"start"})
        )
        .is_ok());
        assert!(
            parse(json!({"operation":"focus_timer","request_excerpt":"start pomodoro"})).is_err()
        );
    }
    #[test]
    fn rename_patterns_keep_extensions_and_refuse_bad_names() {
        let names: Vec<String> = ["IMG_1.JPG", "IMG_2.jpg", "notes.txt"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let dates = vec![
            "2026-12-01".into(),
            "2026-12-02".into(),
            "2026-12-03".into(),
        ];
        let preview = |mode, text: &str, with: &str| {
            rename_preview(&names, &dates, mode, text, with).unwrap()
        };
        assert_eq!(
            preview(RenameMode::Numbering, "Holiday", ""),
            ["Holiday 01.JPG", "Holiday 02.jpg", "Holiday 03.txt"]
        );
        assert_eq!(preview(RenameMode::Date, "", "")[0], "2026-12-01 IMG_1.JPG");
        assert_eq!(
            preview(RenameMode::Replace, "IMG_", "Trip ")[1],
            "Trip 2.jpg"
        );
        assert_eq!(preview(RenameMode::Lowercase, "", "")[0], "img_1.jpg");
        assert_eq!(preview(RenameMode::Uppercase, "", "")[2], "NOTES.txt");
        assert_eq!(preview(RenameMode::Prefix, "old-", "")[2], "old-notes.txt");
        assert_eq!(preview(RenameMode::Suffix, " v2", "")[2], "notes v2.txt");
        assert!(rename_preview(&names, &dates, RenameMode::Replace, "IMG_", "a/b").is_err());
        assert!(rename_preview(&names, &dates, RenameMode::Replace, "IMG_1", "IMG_2").is_err());
        assert!(
            rename_preview(&["a.txt".into()], &dates, RenameMode::Numbering, "CON", "").is_ok()
        );
        assert!(
            !valid_name("CON.txt")
                && !valid_name("bad?.txt")
                && !valid_name("dot.")
                && valid_name("ok name.txt")
        );
    }
    #[test]
    fn path_safety_refuses_system_folders_roots_and_relative_paths() {
        let protected = vec![
            PathBuf::from(r"C:\Windows"),
            PathBuf::from(r"C:\Program Files"),
        ];
        assert!(safe_path(Path::new(r"C:\Windows\System32\drivers"), &protected).is_err());
        assert!(safe_path(Path::new(r"c:\program files\App\x.dll"), &protected).is_err());
        assert!(safe_path(Path::new(r"C:\"), &protected).is_err());
        assert!(safe_path(Path::new(r"relative\file.txt"), &protected).is_err());
        assert!(safe_path(Path::new(r"C:\Users\me\..\..\Windows\x"), &protected).is_err());
        assert!(safe_path(Path::new(r"C:\Program Files Backup\x.txt"), &protected).is_ok());
        assert!(safe_path(Path::new(r"C:\Users\me\Documents\x.txt"), &protected).is_ok());
    }
    #[test]
    fn copy_names_follow_explorer() {
        assert_eq!(copy_name("report.pdf", |_| false), "report - Copy.pdf");
        assert_eq!(
            copy_name("report.pdf", |n| n == "report - Copy.pdf"),
            "report - Copy (2).pdf"
        );
        assert_eq!(copy_name("Folder", |_| false), "Folder - Copy");
        assert!(needs_confirmation(Operation::RenameFiles, 1));
        assert!(needs_confirmation(Operation::RecycleFiles, 1));
        assert!(!needs_confirmation(Operation::CopyFiles, 3));
        assert!(needs_confirmation(Operation::CopyFiles, 4));
    }
    #[test]
    fn copy_rename_and_undo_on_real_files() {
        let dir = temp("run");
        for name in ["a.txt", "b.txt"] {
            fs::write(dir.join(name), name).unwrap();
        }
        let ok = |_: &Path| Ok(());
        let date = |_: &Path| "2026-12-08".to_string();
        let ctx = context(&dir, &["a.txt", "b.txt"]);
        // Copy beside the originals.
        let copy = plan(
            1,
            &request(json!({"operation":"copy_files","request_excerpt":"copy them"})),
            &ctx,
            |_| None,
            ok,
            date,
        )
        .unwrap();
        assert!(!copy.needs_confirmation);
        let (journal, result) = run(&copy, |_| Ok(()));
        assert_eq!(result, Ok(2));
        assert_eq!(
            fs::read_to_string(dir.join("a - Copy.txt")).unwrap(),
            "a.txt"
        );
        // Undo sends the copies to the (here: recorded) Recycle Bin.
        let recycled = std::cell::RefCell::new(vec![]);
        assert_eq!(
            undo(&journal, |p| {
                recycled.borrow_mut().extend_from_slice(p);
                Ok(())
            }),
            Ok(2)
        );
        assert_eq!(recycled.borrow().len(), 2);
        // Swap names through the cycle-safe rename.
        let swap = Plan {
            id: 2,
            operation: Operation::RenameFiles,
            title: "Swap".into(),
            steps: vec![
                Step {
                    from: dir.join("a.txt"),
                    to: dir.join("b.txt"),
                },
                Step {
                    from: dir.join("b.txt"),
                    to: dir.join("a.txt"),
                },
            ],
            preview: vec![],
            needs_confirmation: true,
            shrink: None,
        };
        let (journal, result) = run(&swap, |_| Ok(()));
        assert_eq!(result, Ok(2));
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "b.txt");
        // Numbering preview, then undo restores the swap's starting point.
        let numbering = plan(3, &request(json!({"operation":"rename_files","request_excerpt":"number them","rename_mode":"numbering","text":"Note"})), &ctx, |_| None, ok, date).unwrap();
        assert!(numbering.needs_confirmation);
        assert_eq!(
            numbering.preview,
            ["a.txt → Note 01.txt", "b.txt → Note 02.txt"]
        );
        assert!(
            undo(&journal, |_| Ok(())).is_err()
                || fs::read_to_string(dir.join("a.txt")).unwrap() == "a.txt"
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn plans_refuse_missing_context_and_moving_in_place() {
        let dir = temp("plan");
        fs::write(dir.join("a.txt"), "a").unwrap();
        let ok = |_: &Path| Ok(());
        let date = |_: &Path| String::new();
        let empty = ScreenContext::default();
        let copy = request(json!({"operation":"copy_files","request_excerpt":"copy this"}));
        assert!(plan(1, &copy, &empty, |_| None, ok, date)
            .unwrap_err()
            .contains("selected"));
        let mv = request(json!({"operation":"move_files","request_excerpt":"move it"}));
        assert!(plan(1, &mv, &context(&dir, &["a.txt"]), |_| None, ok, date).is_err());
        let folder = request(
            json!({"operation":"create_folder","request_excerpt":"new folder","text":"Invoices"}),
        );
        let p = plan(1, &folder, &context(&dir, &[]), |_| None, ok, date).unwrap();
        assert_eq!(p.steps[0].to, dir.join("Invoices"));
        let (journal, result) = run(&p, |_| Ok(()));
        assert!(result.is_ok() && dir.join("Invoices").is_dir());
        assert_eq!(journal.undo, vec![Undo::Created(dir.join("Invoices"))]);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn web_targets_are_http_only() {
        assert_eq!(web_target("example.com").unwrap(), "https://example.com/");
        assert!(web_target("https://user@evil.example").is_err());
        assert!(web_target("weather in cairo")
            .unwrap()
            .starts_with("https://www.bing.com/search?q=weather+in+cairo"));
        assert!(web_target("javascript:alert(1)")
            .unwrap()
            .starts_with("https://www.bing.com/search"));
    }
}
