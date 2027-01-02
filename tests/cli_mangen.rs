//! ATDD for man-page generation (#117).
//!
//! Renders the clap command tree through `clap_mangen` and asserts the
//! produced roff contains the binary name, a SYNOPSIS section, and one
//! page per declared subcommand. Pure in-memory check — no disk I/O —
//! so CI doesn't depend on `target/man/` layout. The
//! `examples/mangen.rs` binary uses the same `Cli::command()` entrypoint
//! to write the actual files.

use clap::CommandFactory;
use clap_mangen::Man;

use upskill::cli::Cli;

fn render(cmd: clap::Command) -> String {
    let mut buffer = Vec::new();
    Man::new(cmd).render(&mut buffer).unwrap();
    String::from_utf8(buffer).unwrap()
}

#[test]
fn root_man_page_has_synopsis_and_name() {
    let page = render(Cli::command());
    assert!(page.contains("upskill"), "missing binary name: {page}");
    assert!(page.contains("SYNOPSIS"), "missing SYNOPSIS section");
    assert!(page.contains("DESCRIPTION"), "missing DESCRIPTION section");
}

#[test]
fn every_subcommand_renders_a_man_page() {
    let root = Cli::command();
    let names: Vec<String> = root
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .collect();

    // Sanity: the CLI ships a fixed number of commands. If this drifts,
    // update the assert and the docs.
    assert_eq!(
        names.len(),
        12,
        "expected 12 subcommands, got {}: {names:?}",
        names.len()
    );

    for sub in root.get_subcommands() {
        let page = render(sub.clone());
        let name = sub.get_name();
        assert!(
            page.contains("SYNOPSIS"),
            "{name} man page missing SYNOPSIS"
        );
        assert!(page.contains(name), "{name} man page missing its own name");
    }
}

#[test]
fn root_man_page_documents_quiet_flag() {
    // Smoke check that global flags surface in the rendered roff —
    // `--quiet` was just added, so its presence proves the generator
    // tracks the live `Cli` definition rather than a stale snapshot.
    let page = render(Cli::command());
    // roff escapes hyphens: `--quiet` is rendered as `\-\-quiet`.
    assert!(
        page.contains(r"\-\-quiet"),
        "expected --quiet in root man page, got:\n{page}"
    );
}

#[test]
fn pack_man_page_documents_client_selection() {
    let root = Cli::command();
    let pack = root.find_subcommand("pack").unwrap();
    let page = render(pack.clone());
    for text in [
        "Claude Code, Copilot CLI and Codex plugin directories.",
        "Without a client flag, writes the Claude Code and Copilot CLI directories.",
        "Codex requires",
        "Write the Codex plugin directory (experimental)",
        "Write the Claude Code plugin directory",
        "Write the GitHub Copilot CLI plugin directory",
    ] {
        assert!(page.contains(text), "missing {text}: {page}");
    }
}

#[test]
fn pack_man_page_documents_the_catalog_flags() {
    let root = Cli::command();
    let page = render(root.find_subcommand("pack").unwrap().clone());
    assert!(page.contains(r"\-\-catalog\-name"), "{page}");
    assert!(
        page.contains("Write the marketplace files below this root directory"),
        "{page}"
    );
}
