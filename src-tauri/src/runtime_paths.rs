use std::path::{Path, PathBuf};

/// Only an executable running inside its source checkout may use the developer's
/// project-local model store. Installed copies use their own app data directory.
pub(crate) fn checkout() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?.canonicalize().ok()?;
    let project = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .canonicalize()
        .ok()?;
    (executable.starts_with(&project) && project.join("package.json").is_file()).then_some(project)
}
