use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

struct Fixture {
    path: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("grgr-{name}-{}-{nanos}", std::process::id()));

        fs::create_dir_all(&path).unwrap();

        Self { path }
    }

    fn write(&self, relative_path: &str, contents: impl AsRef<[u8]>) {
        let path = self.path.join(relative_path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }

        fs::write(path, contents).unwrap();
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_grgr"))
            .args(args)
            .current_dir(&self.path)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn stdout(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn prints_basic_match_output() {
    let fixture = Fixture::new("basic");
    fixture.write("alpha.txt", "one\ntwo needle here\nthree\n");

    let output = fixture.run(&["--no-color", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "./alpha.txt\n2:5: two needle here\n");
}

#[test]
fn prints_multiple_positions_for_one_line() {
    let fixture = Fixture::new("multiple-positions");
    fixture.write("repeat.txt", "abc abc abc\n");

    let output = fixture.run(&["--no-color", "abc"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "./repeat.txt\n1:1:5:9: abc abc abc\n");
}

#[test]
fn reports_unicode_positions_as_character_counts() {
    let fixture = Fixture::new("unicode-position");
    fixture.write("unicode.txt", "åbc needle\n");

    let output = fixture.run(&["--no-color", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "./unicode.txt\n1:5: åbc needle\n");
}

#[test]
fn ignores_binary_files_with_nul_bytes() {
    let fixture = Fixture::new("binary-nul");
    fixture.write("binary.bin", b"abc\0needle\n");

    let output = fixture.run(&["--no-color", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "");
}

#[test]
fn ignores_invalid_utf8_files_without_nul_bytes() {
    let fixture = Fixture::new("invalid-utf8");
    fixture.write("invalid.txt", b"valid prefix needle \xff invalid utf8\n");

    let output = fixture.run(&["--no-color", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "");
}

#[test]
fn searches_nested_directories() {
    let fixture = Fixture::new("recursive");
    fixture.write("nested/deep.txt", "needle inside\n");

    let output = fixture.run(&["--no-color", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "./nested/deep.txt\n1:1: needle inside\n");
}

#[test]
fn searches_explicit_directory() {
    let fixture = Fixture::new("explicit-directory");
    fixture.write("outside.txt", "needle outside\n");
    fixture.write("nested/deep.txt", "needle inside\n");

    let output = fixture.run(&["--no-color", "needle", "nested"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "nested/deep.txt\n1:1: needle inside\n");
}

#[test]
fn searches_explicit_file() {
    let fixture = Fixture::new("explicit-file");
    fixture.write("first.txt", "needle first\n");
    fixture.write("second.txt", "needle second\n");

    let output = fixture.run(&["--no-color", "needle", "second.txt"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "second.txt\n1:1: needle second\n");
}

#[test]
fn searches_gitignored_files_by_default() {
    let fixture = Fixture::new("gitignore-default");
    fixture.write(".gitignore", "ignored.txt\n");
    fixture.write("ignored.txt", "needle inside\n");

    let output = fixture.run(&["--no-color", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "./ignored.txt\n1:1: needle inside\n");
}

#[test]
fn respect_ignore_skips_gitignored_files() {
    let fixture = Fixture::new("respect-gitignore");
    fixture.write(".gitignore", "ignored.txt\n");
    fixture.write("ignored.txt", "needle inside\n");

    let output = fixture.run(&["--no-color", "--respect-ignore", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "");
}

#[test]
fn respect_ignore_skips_dot_ignore_files() {
    let fixture = Fixture::new("respect-dot-ignore");
    fixture.write(".ignore", "ignored.txt\n");
    fixture.write("ignored.txt", "needle inside\n");

    let output = fixture.run(&["--no-color", "--respect-ignore", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "");
}

#[test]
fn searches_hidden_files_by_default() {
    let fixture = Fixture::new("hidden-default");
    fixture.write(".hidden.txt", "needle inside\n");

    let output = fixture.run(&["--no-color", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "./.hidden.txt\n1:1: needle inside\n");
}

#[test]
fn abbreviates_long_matched_lines_by_default() {
    let fixture = Fixture::new("abbrev");
    let long_line = format!("{}needle{}", "x".repeat(300), "y".repeat(300));
    fixture.write("long.txt", format!("{long_line}\n"));

    let output = fixture.run(&["--no-color", "needle"]);
    let stdout = stdout(&output);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout.contains("..."));
    assert!(stdout.contains("needle"));
    assert!(!stdout.contains(&long_line));
}

#[test]
fn no_abbrev_prints_full_matched_lines() {
    let fixture = Fixture::new("no-abbrev");
    let long_line = format!("{}needle{}", "x".repeat(300), "y".repeat(300));
    fixture.write("long.txt", format!("{long_line}\n"));

    let output = fixture.run(&["--no-color", "--no-abbrev", "needle"]);
    let stdout = stdout(&output);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout.contains(&long_line));
    assert!(!stdout.contains("..."));
}

#[test]
fn before_prints_leading_context() {
    let fixture = Fixture::new("before-context");
    fixture.write("alpha.txt", "one\ntwo needle here\nthree\n");

    let output = fixture.run(&["--no-color", "--before", "1", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "./alpha.txt\n1-   one\n2:5: two needle here\n"
    );
}

#[test]
fn after_prints_trailing_context() {
    let fixture = Fixture::new("after-context");
    fixture.write("alpha.txt", "one\ntwo needle here\nthree\n");

    let output = fixture.run(&["--no-color", "--after", "1", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "./alpha.txt\n2:5: two needle here\n3-   three\n"
    );
}

#[test]
fn context_prints_before_and_after() {
    let fixture = Fixture::new("context");
    fixture.write("alpha.txt", "one\ntwo needle here\nthree\n");

    let output = fixture.run(&["--no-color", "--context", "1", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "./alpha.txt\n1-   one\n2:5: two needle here\n3-   three\n"
    );
}

#[test]
fn context_alias_prints_before_and_after() {
    let fixture = Fixture::new("context-alias");
    fixture.write("alpha.txt", "one\ntwo needle here\nthree\n");

    let output = fixture.run(&["--no-color", "-C", "1", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "./alpha.txt\n1-   one\n2:5: two needle here\n3-   three\n"
    );
}

#[test]
fn before_and_after_override_context_independently() {
    let fixture = Fixture::new("context-override");
    fixture.write("alpha.txt", "one\ntwo needle here\nthree\n");

    let output = fixture.run(&["--no-color", "-C", "1", "-A", "0", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "./alpha.txt\n1-   one\n2:5: two needle here\n"
    );
}

#[test]
fn overlapping_context_windows_do_not_duplicate_lines() {
    let fixture = Fixture::new("context-overlap");
    fixture.write("alpha.txt", "one\nneedle two\nthree\nneedle four\nfive\n");

    let output = fixture.run(&["--no-color", "-C", "1", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "./alpha.txt\n1-   one\n2:1: needle two\n3-   three\n4:1: needle four\n5-   five\n"
    );
}

#[test]
fn separated_context_windows_print_separator() {
    let fixture = Fixture::new("context-separator");
    fixture.write(
        "alpha.txt",
        "one\nneedle two\nthree\nfour\nfive\nneedle six\nseven\n",
    );

    let output = fixture.run(&["--no-color", "-C", "1", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "./alpha.txt\n1-   one\n2:1: needle two\n3-   three\n--\n5-   five\n6:1: needle six\n7-   seven\n"
    );
}

#[test]
fn context_clamps_at_file_boundaries() {
    let fixture = Fixture::new("context-boundaries");
    fixture.write("alpha.txt", "needle one\ntwo\nneedle three\n");

    let output = fixture.run(&["--no-color", "-C", "5", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "./alpha.txt\n1:1: needle one\n2-   two\n3:1: needle three\n"
    );
}

#[test]
fn empty_context_lines_are_rendered_with_prefixes() {
    let fixture = Fixture::new("empty-context-line");
    fixture.write("alpha.txt", "needle\n\nthree\n");

    let output = fixture.run(&["--no-color", "--after", "1", "needle"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "./alpha.txt\n1:1: needle\n2-   \n");
}

#[test]
fn long_non_matching_context_lines_abbreviate_from_start() {
    let fixture = Fixture::new("long-context");
    let long_line = format!("{}tail", "x".repeat(300));
    fixture.write("alpha.txt", format!("{long_line}\nneedle\n"));

    let output = fixture.run(&["--no-color", "--before", "1", "needle"]);
    let stdout = stdout(&output);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout.contains(&format!("{}...", "x".repeat(237))));
    assert!(!stdout.contains("tail"));
}

#[test]
fn no_abbrev_prints_full_context_lines() {
    let fixture = Fixture::new("long-context-no-abbrev");
    let long_line = format!("{}tail", "x".repeat(300));
    fixture.write("alpha.txt", format!("{long_line}\nneedle\n"));

    let output = fixture.run(&["--no-color", "--no-abbrev", "--before", "1", "needle"]);
    let stdout = stdout(&output);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout.contains(&long_line));
    assert!(!stdout.contains("..."));
}

#[test]
fn lists_themes_without_pattern() {
    let fixture = Fixture::new("themes-list");

    let output = fixture.run(&["--themes-list"]);
    let stdout = stdout(&output);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout.contains("tokyo night"));
    assert!(stdout.contains("catppuccin"));
    assert!(stdout.contains("gruvbox"));
}

#[test]
fn reports_unknown_theme() {
    let fixture = Fixture::new("unknown-theme");

    let output = fixture.run(&["--theme", "nope", "needle"]);
    let stderr = stderr(&output);

    assert!(!output.status.success());
    assert!(stderr.contains("Unknown theme: nope"));
    assert!(stderr.contains("Available themes:"));
}

#[test]
fn disables_color_when_stdout_is_not_a_terminal() {
    let fixture = Fixture::new("non-tty-color");
    fixture.write("plain.txt", "needle\n");

    let output = fixture.run(&["needle"]);
    let stdout = stdout(&output);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stdout.contains("./plain.txt\n1:1: needle\n"));
    assert!(!stdout.contains("\x1b["));
}
