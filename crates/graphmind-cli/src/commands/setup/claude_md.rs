//! The graphmind instruction block in ~/.claude/CLAUDE.md for `graphmind setup` and `uninstall`:
//! install or update it, leave a block the person edited (or a file that can't be read) as is,
//! and remove exactly the block on uninstall.

use super::{home_dir, Outcome};
use colored::Colorize;
use std::fs;

/// Install or update the graphmind block in ~/.claude/CLAUDE.md. A block the person edited is
/// kept (`Outcome::Kept`); a CLAUDE.md that can't be read, backed up or written is left unchanged
/// (`Outcome::LeftAlone`). A backup is made only when the file changes.
#[doc(hidden)]
pub fn install_claude_md_block() -> Outcome {
    let claude_md = home_dir().join(".claude").join("CLAUDE.md");
    let left_alone = |reason: String| {
        println!("    {} {reason}", "⊘".yellow());
        Outcome::LeftAlone(reason)
    };

    let content = match fs::read_to_string(&claude_md) {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        // Writing now would replace the person's file with just the block.
        Err(e) => return left_alone(format!("can't read {} ({e}); left unchanged", claude_md.display())),
    };
    let block = gm_block_marked();

    let new_content = if let Some(start) = content.find("<!-- GM:START -->") {
        // Replace existing block in place — use char-safe slicing via find (returns byte indices on valid UTF-8 boundaries)
        let end = content.find("<!-- GM:END -->")
            .map(|i| i + "<!-- GM:END -->".len())
            .unwrap_or(content.len());
        if gm_block_edited(&content[start..end]) {
            let reason = "graphmind block in CLAUDE.md was edited; left as you set it (delete the block to get the current one)";
            println!("    {} {reason}", "→".cyan());
            return Outcome::Kept(reason.to_string());
        }
        format!("{}{}{}", &content[..start], block, &content[end..])
    } else if let Some(omc_start) = content.find("<!-- OMC:START -->") {
        // Insert before OMC block — highest attention weight position
        format!("{}{}\n\n{}", &content[..omc_start], block, &content[omc_start..])
    } else {
        // No existing block — prepend before other content
        format!("{}\n\n{}", block, content)
    };

    if new_content == content {
        println!("    {} instruction block already current", "✓".green());
        return Outcome::Unchanged;
    }
    if claude_md.exists() {
        if let Err(reason) = graphmind_config::back_up(&claude_md) {
            return left_alone(reason);
        }
    } else if let Some(parent) = claude_md.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            return left_alone(format!("can't create {} ({e})", parent.display()));
        }
    }
    match graphmind_config::write_atomic(&claude_md, new_content.as_bytes()) {
        Ok(()) => {
            println!("    {} instruction block installed", "✓".green());
            Outcome::Written
        }
        Err(e) => left_alone(format!("failed to write {} ({e}); left unchanged", claude_md.display())),
    }
}

#[doc(hidden)]
pub fn uninstall_claude_md_block() {
    let claude_md = home_dir().join(".claude").join("CLAUDE.md");
    if !claude_md.exists() {
        return;
    }

    let content = fs::read_to_string(&claude_md).unwrap_or_default();
    let Some(start) = content.find("<!-- GM:START -->") else {
        return;
    };

    if let Err(reason) = graphmind_config::back_up(&claude_md) {
        println!("    {} {reason}", "⊘".yellow());
        return;
    }

    let end = content.find("<!-- GM:END -->")
        .map(|i| i + "<!-- GM:END -->".len())
        .unwrap_or(content.len());

    let mut new_content = format!("{}{}", &content[..start], &content[end..]);

    // Collapse any run of 3+ consecutive newlines into exactly 2.
    while new_content.contains("\n\n\n") {
        new_content = new_content.replace("\n\n\n", "\n\n");
    }

    match graphmind_config::write_atomic(&claude_md, new_content.as_bytes()) {
        Ok(()) => println!("    {} instruction block removed", "✓".green()),
        Err(e) => println!("    {} failed to write CLAUDE.md: {e}", "✗".red()),
    }
}

/// The instructions of the GM block, shared by the global block (setup) and the per-project
/// section (`graphmind sync`). Routes by question, cheapest tool first: measured on real repos,
/// `rg` + Read find code as accurately as the graph tools, and graph-first routing only added
/// calls and context. The graph tools earn their place on callers, callees and blast radius, and
/// on searches with no names to grep for. Memory stays small and current, since recall drops as
/// a store bloats.
pub(crate) const GM_INSTRUCTIONS: &str = r#"## Code exploration and memory (graphmind)

Use the cheapest tool that answers the question; no tool has to come first.

1. "Why is it like this / did we already decide this": search memory (`graphmind memory search "<terms>"` or `gm_memory_search`) and the repo's ADRs before reading code.
2. Exact strings, config values, env vars, routes, migrations: `rg` (or the Grep tool), then Read.
3. A vague "where is the thing that does X", with no names to search for: `gm_search` (or `/gm <query>`), then Read.
4. Callers, callees or blast radius of one symbol: `gm_fn` (`/gm-fn <symbol>`) or `gm_who_calls_chain`, then Read what you'll edit.
5. Memory and code disagree: say so and show both; don't silently pick one.

Pass `project=<slug>` to `gm_*` tools, spelled as `graphmind list` shows it; in a git worktree, pass the checkout's absolute path. Graph answers reflect the last build: run `graphmind build` before querying uncommitted changes.

Outside a registered project (`graphmind which` prints nothing and exits with code 1), use `/gm` for questions about a registered project: it lists the registered projects (`graphmind list`) and targets the one the question is about with `--slug`. For a question about the current folder when it is not registered, use your normal tools (and suggest `graphmind init` to index it).

Memory: save when something is decided or discovered, and only what helps a future session (no task details or temporary state). In a registered project, facts about it stay project-scoped (no `--global`); outside one, save with `--slug <project>` when the fact is about that project; `--global` is for cross-project facts. One fact per entry, under about 600 characters, with the exact identifiers someone would search for (paths, function, config and command names, ticket ids) in the text and the tags:
`graphmind memory add "<fact>" --type decision|pattern|convention|bug --tags <tag> <tag>` (the fact goes before `--tags`, which takes several values).
When a fact changes, rewrite it (`graphmind memory update <id> --content "<new text>"`) or delete it; never add a contradicting one next to it. Put the code names a fact is about in backticks: graphmind anchors the fact to that code and marks it ⚠ when that code changes or is gone; then read the code and rewrite the fact, or, if it is still true, confirm it (`graphmind memory update <id> --confirm`). Use `--priority` only for the few facts every session needs. A decision recorded in the repo (an ADR) needs no memory copy."#;

fn gm_block() -> String {
    let version = env!("CARGO_PKG_VERSION");
    format!("<!-- GM:START -->\n<!-- GM:VERSION:{version} -->\n\n{GM_INSTRUCTIONS}\n\n<!-- GM:END -->")
}

/// `gm_fingerprint(gm_block_body(..))` of every earlier stock block text, oldest first, from the
/// history of `gm_block`: 0.2.77 to 0.3.2, written before blocks carried a fingerprint, then the
/// text that invokes `Skill(skill: "gm")` without the outside-a-project line, then the "ALWAYS use
/// `/gm` as the FIRST step" text with it (0.3.3 to 0.3.7). A block without a fingerprint is
/// replaced only when its whole text is one of these: any other text was written or edited by
/// the person.
const STOCK_BLOCK_FINGERPRINTS: [&str; 9] = [
    "f3ddd91a594a5fd8",
    "6e566843a79d888f",
    "762c74aa1f1dca65",
    "badc817d7e6bb45b",
    "52a140c2072244b5",
    "c5869b2212e82172",
    "cd767b14b681f9cf",
    "a3525aa0ac26eaef",
    "9f04d679619395e4",
];

/// Lines of a GM block without its marker comments (START, VERSION, HASH, END).
fn gm_block_body(block: &str) -> String {
    block
        .lines()
        .filter(|l| !l.trim_start().starts_with("<!-- GM:"))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// FNV-1a: a fingerprint that is stable across Rust versions (DefaultHasher isn't).
fn gm_fingerprint(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

/// The GM block as written by this version, with a fingerprint of its text so a later setup can
/// tell whether the person has edited it.
fn gm_block_marked() -> String {
    let block = gm_block();
    let hash = gm_fingerprint(&gm_block_body(&block));
    block.replacen("<!-- GM:START -->", &format!("<!-- GM:START -->\n<!-- GM:HASH:{hash} -->"), 1)
}

/// True when the existing block's text is not what graphmind wrote: it doesn't match its
/// fingerprint or, for a block from before fingerprints, isn't one of the stock texts.
fn gm_block_edited(existing: &str) -> bool {
    let fingerprint = gm_fingerprint(&gm_block_body(existing));
    let recorded = existing
        .lines()
        .find_map(|l| l.trim().strip_prefix("<!-- GM:HASH:")?.strip_suffix(" -->"));
    match recorded {
        Some(recorded) => recorded != fingerprint,
        None => !STOCK_BLOCK_FINGERPRINTS.contains(&fingerprint.as_str()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 0.3.15 block, frozen: its text and the fingerprint 0.3.15 recorded in the blocks it
    /// wrote (`<!-- GM:HASH:a15c7a118b6aeb98 -->`). If `gm_fingerprint` or `gm_block_body` ever
    /// change, every installed block would read as edited and setup would keep it: this fails
    /// first. The fixture is not the current text, so it is never updated with it.
    const BLOCK_0_3_15: &str = include_str!("fixtures/gm_block_0.3.15.md");
    const BLOCK_0_3_15_FINGERPRINT: &str = "a15c7a118b6aeb98";

    /// A block graphmind wrote (its text matches its recorded fingerprint) is replaced by the
    /// current text; a block the person changed is kept. Checked on the real 0.3.15 block.
    #[test]
    fn an_installed_0_3_15_block_is_replaced_unless_edited() {
        let installed = format!(
            "<!-- GM:START -->\n<!-- GM:HASH:{BLOCK_0_3_15_FINGERPRINT} -->\n<!-- GM:VERSION:0.3.15 -->\n\n{BLOCK_0_3_15}\n\n<!-- GM:END -->"
        );
        assert_eq!(gm_fingerprint(&gm_block_body(&installed)), BLOCK_0_3_15_FINGERPRINT);
        assert!(!gm_block_edited(&installed), "an unedited 0.3.15 block is replaced");
        assert!(gm_block_edited(&installed.replace("ALWAYS use `/gm`", "prefer `/gm`")), "an edited one is kept");
        assert_ne!(gm_block_body(&installed), gm_block_body(&gm_block()), "the current text differs from 0.3.15");
        assert!(!gm_block_edited(&gm_block_marked()));
    }

    /// The 0.3.16 block, frozen like 0.3.15's: the fingerprint is the one 0.3.16 recorded in an
    /// installed ~/.claude/CLAUDE.md (`<!-- GM:HASH:3743442127dcc384 -->`).
    const BLOCK_0_3_16: &str = include_str!("fixtures/gm_block_0.3.16.md");
    const BLOCK_0_3_16_FINGERPRINT: &str = "3743442127dcc384";

    #[test]
    fn an_installed_0_3_16_block_is_replaced_unless_edited() {
        let installed = format!(
            "<!-- GM:START -->\n<!-- GM:HASH:{BLOCK_0_3_16_FINGERPRINT} -->\n<!-- GM:VERSION:0.3.16 -->\n\n{BLOCK_0_3_16}\n\n<!-- GM:END -->"
        );
        assert_eq!(gm_fingerprint(&gm_block_body(&installed)), BLOCK_0_3_16_FINGERPRINT);
        assert!(!gm_block_edited(&installed), "an unedited 0.3.16 block is replaced");
        assert!(gm_block_edited(&installed.replace("FIRST", "first")), "an edited one is kept");
        assert_ne!(gm_block_body(&installed), gm_block_body(&gm_block()), "the current text differs from 0.3.16");
    }

    /// The 0.3.17 to 0.3.20 block, frozen like 0.3.15's: the fingerprint is the one recorded in an
    /// installed ~/.claude/CLAUDE.md (`<!-- GM:HASH:d4795e7760edd400 -->`).
    const BLOCK_0_3_20: &str = include_str!("fixtures/gm_block_0.3.20.md");
    const BLOCK_0_3_20_FINGERPRINT: &str = "d4795e7760edd400";

    #[test]
    fn an_installed_0_3_20_block_is_replaced_unless_edited() {
        let installed = format!(
            "<!-- GM:START -->\n<!-- GM:HASH:{BLOCK_0_3_20_FINGERPRINT} -->\n<!-- GM:VERSION:0.3.20 -->\n\n{BLOCK_0_3_20}\n\n<!-- GM:END -->"
        );
        assert_eq!(gm_fingerprint(&gm_block_body(&installed)), BLOCK_0_3_20_FINGERPRINT);
        assert!(!gm_block_edited(&installed), "an unedited 0.3.20 block is replaced");
        assert!(gm_block_edited(&installed.replace("FIRST", "first")), "an edited one is kept");
        assert_ne!(gm_block_body(&installed), gm_block_body(&gm_block()), "the current text differs from 0.3.20");
    }

    /// Auto-setup rewrites installed blocks only when `SETUP_VERSION` goes up (or the hooks
    /// change): a new block text without a bump would reach nobody who upgrades. When this fails,
    /// bump `SETUP_VERSION` (with its line in the history above it), then record the new pair.
    #[test]
    fn a_new_block_text_comes_with_a_setup_version_bump() {
        let current = (graphmind_config::SETUP_VERSION, gm_fingerprint(&gm_block_body(&gm_block())));
        assert_eq!(current, (11, "8b3a745053484e0b".to_string()), "the block changed: bump SETUP_VERSION");
    }

    /// Fork: the block routes by question (rg for exact strings, the graph tools for callers,
    /// blast radius and searches with no names), not the `/gm` skill first, and keeps priority for the few facts every session needs.
    #[test]
    fn the_block_routes_by_question() {
        let block = gm_block();
        for tool in ["gm_search", "gm_fn", "gm_who_calls_chain", "gm_memory_search"] {
            assert!(block.contains(tool), "{tool}");
        }
        assert!(block.contains("no tool has to come first"));
        assert!(block.contains("`rg`"));
        assert!(!block.contains("Skill(skill"));
        assert!(!block.contains("MUST"));
        assert!(block.contains("only for the few facts every session needs"));
    }

    /// Every `gm_*` name the block gives is a tool the MCP server defines, so a renamed or removed
    /// tool can't leave agents calling something that doesn't exist.
    #[test]
    fn every_tool_the_block_names_exists() {
        const SERVER: &str = include_str!("../../../../graphmind-mcp/src/server.rs");
        let block = gm_block();
        let mut named = 0;
        for (i, _) in block.match_indices("`gm_") {
            let name: String = block[i + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if name == "gm_" {
                continue; // `gm_*`: the tool family, not one tool
            }
            assert!(SERVER.contains(&format!("make_tool(\"{name}\"")), "the block names {name}, which the MCP server doesn't define");
            named += 1;
        }
        assert!(named >= 4, "{named} tools named");
    }

    /// The block stays short: it is read at the start of every session in every project.
    #[test]
    fn the_block_stays_short() {
        let words = GM_INSTRUCTIONS.split_whitespace().count();
        assert!(words <= 550, "{words} words");
    }

    /// The instructions of the 0.3.13 block, the last stock text before routing by question.
    const GM_INSTRUCTIONS_0_3_13: &str = r#"## Mandatory: Code exploration via graphmind

In any graphmind-registered project, ALWAYS use `/gm` as the FIRST step for ANY code exploration, architecture understanding, or symbol lookup. This applies to:
- Answering questions about how something works
- Finding symbols, callers, dependencies, outlines
- Understanding code before making changes
- Exploring architecture or blast radius

**Do NOT** spawn Explore agents, use grep/find/Glob for code structure, or delegate code search to sub-agents until `/gm` has been tried first.

To **read** a symbol's source code, use `/gm-fn <symbol>` — it returns full source + callers + callees in one call. Prefer it over Read when you already know the symbol name.

Only fall back to grep for: string literals, config values, env vars, non-code patterns.

Invoke: `Skill(skill: "gm", args: "<your query>")`

Outside a registered project (`graphmind which` prints nothing and exits with code 1), use `/gm` for questions about a registered project: it lists the registered projects (`graphmind list`) and targets the one the question is about with `--slug`. For a question about the current folder when it is not registered, use your normal tools (and suggest `graphmind init` to index it).

**Auto-memory — mandatory behavior**: You MUST proactively save knowledge to graphmind memory **during** and after every session, without waiting for the user to ask. Save immediately when something is decided or discovered — do not wait for the end of the session.

Categories and commands:
- Architectural decisions → `graphmind memory add "<decision>" --type decision`
- Patterns/conventions → `--type pattern` or `--type convention`
- Bugs found or fixed → `--type bug`
- Only the few facts every session needs → add `--priority` (injected every session, so each extra one crowds out the others)
- Cross-project or user-level facts → add `--global`

In a registered project: save without `--global` by default (project-scoped).
Outside a registered project: save with `--slug <project>` when the fact is about that project; use `--global` only for cross-project or personal facts.

Be selective — only facts useful in a future session. Skip task details and temporary state."#;

    fn block_with(instructions: &str) -> String {
        format!("<!-- GM:START -->\n<!-- GM:VERSION:0.3.13 -->\n\n{instructions}\n\n<!-- GM:END -->")
    }

    fn marked(block: &str) -> String {
        let hash = gm_fingerprint(&gm_block_body(block));
        block.replacen("<!-- GM:START -->", &format!("<!-- GM:START -->\n<!-- GM:HASH:{hash} -->"), 1)
    }

    /// Blocks written by 0.3.12 (`--priority` for critical facts) and 0.3.13 (priority for the
    /// few) carry their fingerprint, so they are unedited: setup replaces them with the current
    /// text, while a block the person changed is kept.
    #[test]
    fn a_block_with_the_previous_priority_line_is_replaced_unless_edited() {
        let current_line = "- Only the few facts every session needs → add `--priority` (injected every session, so each extra one crowds out the others)";
        let previous_line = "- Critical always-needed facts → add `--priority` (injected every session)";
        assert!(GM_INSTRUCTIONS_0_3_13.contains(current_line));
        let v0_3_13 = block_with(GM_INSTRUCTIONS_0_3_13);
        let v0_3_12 = v0_3_13.replace(current_line, previous_line);
        assert!(v0_3_12.contains(previous_line), "the previous line is in the block");
        // The fingerprint 0.3.12 recorded in the blocks it wrote.
        assert_eq!(gm_fingerprint(&gm_block_body(&v0_3_12)), "9f04d679619395e4");

        for previous in [&v0_3_12, &v0_3_13] {
            assert!(!gm_block_edited(&marked(previous)));
            assert!(gm_block_edited(&marked(previous).replace("Be selective", "Be very selective")));
        }
        assert!(!gm_block_edited(&gm_block_marked()));
        assert!(!gm_block().contains(previous_line));
    }
}
