//! The Plumb desktop app. Built from M2 on (architecture §8.2):
//!
//! ```text
//! app.rs        actions, keymap, window
//! project.rs    Entity<Project>: Workspace, watcher, background re-parse, Arc<Graph> snapshot
//! nav.rs        open a target, scroll, flash once
//! context.rs    what the person is looking at (feeds the terminal chip and Insert)
//! present.rs    intent → plumb-ui mapping (status → tone, issue → underline)
//! shell/        title bar, project panel, tabs, dock, status bar
//! views/        read, source, tree, issues: each implements MainView
//! panels/       links, intent, selected, fix
//! terminal/     IdExpander (InputFilter), IdLinks (LinkDetector)
//! fix.rs        Fix with Claude
//! prompts/*.md  one template per issue code
//! ```

fn main() {
    eprintln!("Plumb: the app arrives in M2. Use `plumb lint` meanwhile.");
}
