mod common;
use common::{CliTestEnv, QueryTestEnv};
use std::fs;

#[test]
fn sync_creates_claude_md_if_missing() {
    let env = QueryTestEnv::new();
    let tmp_dir = tempfile::tempdir().unwrap();
    env.run_ok(&["sync", &env.slug, "--dir", tmp_dir.path().to_str().unwrap()]);

    let claude_md = tmp_dir.path().join("CLAUDE.md");
    assert!(claude_md.exists(), "CLAUDE.md should be created by sync");
    let content = fs::read_to_string(&claude_md).unwrap();
    assert!(content.contains("<!-- GM:START -->"), "CLAUDE.md should contain GM:START, got: {content}");
    assert!(content.contains("<!-- GM:END -->"), "CLAUDE.md should contain GM:END");
    // Fork: the section routes by question; outside a project, `/gm` targets one with `--slug`.
    assert!(content.contains("no tool has to come first"), "{content}");
    assert!(content.contains("targets the one the question is about with `--slug`"), "{content}");
    assert!(content.contains("facts about it stay project-scoped"), "{content}");
    assert!(!content.contains("always use `--global`"), "{content}");
}

/// The project section routes by question (cheapest tool first), not "/gm first for everything",
/// and keeps memory small and current.
#[test]
fn sync_section_routes_by_question_not_graph_first() {
    let env = QueryTestEnv::new();
    let tmp_dir = tempfile::tempdir().unwrap();
    env.run_ok(&["sync", &env.slug, "--dir", tmp_dir.path().to_str().unwrap()]);
    let content = fs::read_to_string(tmp_dir.path().join("CLAUDE.md")).unwrap();

    assert!(content.contains("no tool has to come first"), "{content}");
    assert!(content.contains("`rg` (or the Grep tool), then Read"), "{content}");
    assert!(content.contains("`gm_fn` (`/gm-fn <symbol>`) or `gm_who_calls_chain`"), "{content}");
    assert!(content.contains("`graphmind memory update <id> --content"), "{content}");
    assert!(content.contains("facts about it stay project-scoped (no `--global`)"), "{content}");
    for graph_first in ["ALWAYS use `/gm` as the FIRST step", "Only fall back to grep", "You MUST proactively save"] {
        assert!(!content.contains(graph_first), "{graph_first:?} still in: {content}");
    }
}

#[test]
fn sync_updates_claude_md_markers() {
    let env = QueryTestEnv::new();
    let tmp_dir = tempfile::tempdir().unwrap();
    let claude_md = tmp_dir.path().join("CLAUDE.md");

    let initial = "# My Project\n\n<!-- GM:START -->\nold content\n<!-- GM:END -->\n\nother notes\n";
    fs::write(&claude_md, initial).unwrap();

    env.run_ok(&["sync", &env.slug, "--dir", tmp_dir.path().to_str().unwrap()]);

    let content = fs::read_to_string(&claude_md).unwrap();
    let start_count = content.matches("<!-- GM:START -->").count();
    assert_eq!(start_count, 1, "GM:START should appear exactly once after sync");
    assert!(!content.contains("old content"), "old GM block should be replaced");
    assert!(content.contains("other notes"), "content outside GM block should be preserved");
}

#[test]
fn sync_all_flag() {
    // `--all` writes into every registered project, so the shared fixture must stay out of HOME.
    let env = CliTestEnv::new();
    let projects = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    for (i, dir) in projects.iter().enumerate() {
        let slug = format!("sync-all-{i}");
        env.run_ok(&["register", dir.path().to_str().unwrap(), "--slug", &slug]);
        env.run_ok(&["build", &slug]);
    }

    env.run_ok(&["sync", "--all"]);
    for dir in &projects {
        let content = fs::read_to_string(dir.path().join("CLAUDE.md")).unwrap();
        assert!(content.contains("<!-- GM:START -->"), "{content}");
    }
}
