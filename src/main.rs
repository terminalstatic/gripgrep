use clap::Parser;
use ignore::WalkBuilder;
use regex::Regex;
use std::fs::File;
use std::io;
use std::io::IsTerminal;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::task::JoinSet;

macro_rules! once {
    ($flag:expr, $body:block) => {
        if $flag {
            $body
            $flag = false;
        }
    };
}
#[derive(Clone, Copy, Debug)]
struct StaticTheme {
    path: &'static str,
    line: &'static str,
    pos: &'static str,
    matched: &'static str,
    text: &'static str,
}

struct NamedTheme {
    name: &'static str,
    theme: StaticTheme,
}

const DEFAULT_THEME: StaticTheme = StaticTheme {
    path: "38;5;75",
    line: "38;5;009",
    pos: "38;5;141",
    matched: "38;5;214",
    text: "38;5;15",
};

const THEMES: &[NamedTheme] = &[
    NamedTheme {
        name: "tokyo night",
        theme: StaticTheme {
            path: "38;5;111",
            line: "38;5;203",
            pos: "38;5;176",
            matched: "38;5;220",
            text: "38;5;189",
        },
    },
    NamedTheme {
        name: "catppuccin",
        theme: StaticTheme {
            path: "38;5;147",
            line: "38;5;216",
            pos: "38;5;183",
            matched: "38;5;222",
            text: "38;5;189",
        },
    },
    NamedTheme {
        name: "ethereal",
        theme: StaticTheme {
            path: "38;5;159",
            line: "38;5;219",
            pos: "38;5;177",
            matched: "38;5;228",
            text: "38;5;195",
        },
    },
    NamedTheme {
        name: "osaka jade",
        theme: StaticTheme {
            path: "38;5;115",
            line: "38;5;150",
            pos: "38;5;108",
            matched: "38;5;120",
            text: "38;5;194",
        },
    },
    NamedTheme {
        name: "kanagawa",
        theme: StaticTheme {
            path: "38;5;110",
            line: "38;5;203",
            pos: "38;5;179",
            matched: "38;5;216",
            text: "38;5;187",
        },
    },
    NamedTheme {
        name: "nord",
        theme: StaticTheme {
            path: "38;5;110",
            line: "38;5;109",
            pos: "38;5;117",
            matched: "38;5;81",
            text: "38;5;188",
        },
    },
    NamedTheme {
        name: "miasma",
        theme: StaticTheme {
            path: "38;5;101",
            line: "38;5;143",
            pos: "38;5;100",
            matched: "38;5;184",
            text: "38;5;230",
        },
    },
    NamedTheme {
        name: "hackerman",
        theme: StaticTheme {
            path: "38;5;46",
            line: "38;5;40",
            pos: "38;5;82",
            matched: "38;5;46",
            text: "38;5;250",
        },
    },
    NamedTheme {
        name: "everforest",
        theme: StaticTheme {
            path: "38;5;108",
            line: "38;5;214",
            pos: "38;5;142",
            matched: "38;5;208",
            text: "38;5;230",
        },
    },
    NamedTheme {
        name: "gruvbox",
        theme: StaticTheme {
            path: "38;5;214",
            line: "38;5;167",
            pos: "38;5;142",
            matched: "38;5;208",
            text: "38;5;230",
        },
    },
    NamedTheme {
        name: "retro 82",
        theme: StaticTheme {
            path: "38;5;213",
            line: "38;5;51",
            pos: "38;5;226",
            matched: "38;5;201",
            text: "38;5;231",
        },
    },
    NamedTheme {
        name: "ristretto",
        theme: StaticTheme {
            path: "38;5;180",
            line: "38;5;173",
            pos: "38;5;137",
            matched: "38;5;209",
            text: "38;5;223",
        },
    },
    NamedTheme {
        name: "lumon",
        theme: StaticTheme {
            path: "38;5;239",
            line: "38;5;244",
            pos: "38;5;248",
            matched: "38;5;160",
            text: "38;5;235",
        },
    },
    NamedTheme {
        name: "matte black",
        theme: StaticTheme {
            path: "38;5;250",
            line: "38;5;244",
            pos: "38;5;240",
            matched: "38;5;255",
            text: "38;5;248",
        },
    },
    NamedTheme {
        name: "vantablack",
        theme: StaticTheme {
            path: "38;5;238",
            line: "38;5;242",
            pos: "38;5;240",
            matched: "38;5;255",
            text: "38;5;250",
        },
    },
    NamedTheme {
        name: "solitude",
        theme: StaticTheme {
            path: "38;5;109",
            line: "38;5;146",
            pos: "38;5;103",
            matched: "38;5;117",
            text: "38;5;188",
        },
    },
    NamedTheme {
        name: "last horizon",
        theme: StaticTheme {
            path: "38;5;68",
            line: "38;5;173",
            pos: "38;5;103",
            matched: "38;5;208",
            text: "38;5;187",
        },
    },
    NamedTheme {
        name: "flexoki light",
        theme: StaticTheme {
            path: "38;5;24",
            line: "38;5;130",
            pos: "38;5;95",
            matched: "38;5;160",
            text: "38;5;235",
        },
    },
    NamedTheme {
        name: "rose pine dawn",
        theme: StaticTheme {
            path: "38;5;61",
            line: "38;5;168",
            pos: "38;5;139",
            matched: "38;5;166",
            text: "38;5;237",
        },
    },
    NamedTheme {
        name: "catppuccin latte",
        theme: StaticTheme {
            path: "38;5;105",
            line: "38;5;202",
            pos: "38;5;134",
            matched: "38;5;166",
            text: "38;5;238",
        },
    },
    NamedTheme {
        name: "white",
        theme: StaticTheme {
            path: "38;5;21",
            line: "38;5;160",
            pos: "38;5;93",
            matched: "38;5;202",
            text: "38;5;16",
        },
    },
];

const RESET: &str = "\x1b[0m";
const ABBREV_THRESHOLD: usize = 240;
const ABBREV_CONTEXT: usize = 80;
const ELLIPSIS: &str = "...";

#[derive(Parser, Debug)]
#[command(version, about = "A grep like tool")]
struct Args {
    // Highlighting Color
    #[arg(short, long)]
    colors: Option<String>,

    // Named theme palette
    #[arg(short, long)]
    theme: Option<String>,

    // List available named themes
    #[arg(long = "themes-list")]
    list_themes: bool,

    // Print full matched lines instead of abbreviating long lines
    #[arg(long = "no-abbrev")]
    no_abbrev: bool,

    // Disable ANSI color output
    #[arg(long = "no-color")]
    no_color: bool,

    // Respect .ignore and .gitignore files while walking directories
    #[arg(short = 'I', long = "respect-ignore")]
    respect_ignore: bool,

    // Print NUM lines before each matching line
    #[arg(short = 'B', long = "before")]
    before: Option<usize>,

    // Print NUM lines after each matching line
    #[arg(short = 'A', long = "after")]
    after: Option<usize>,

    // Print NUM lines before and after each matching line
    #[arg(short = 'C', long = "context")]
    context: Option<usize>,

    // The pattern to match
    #[arg(required_unless_present = "list_themes")]
    pattern: Option<String>,

    // File or directory to search
    search_path: Option<PathBuf>,
}

#[derive(Debug)]
struct Theme {
    path: String,
    line: String,
    pos: String,
    matched: String,
    text: String,
}

fn theme_for_name(name: &str) -> Option<Theme> {
    THEMES
        .iter()
        .find(|theme| theme.name.eq_ignore_ascii_case(name.trim()))
        .map(|theme| Theme::from(theme.theme))
}

fn formatted_theme_list() -> String {
    THEMES
        .iter()
        .map(|theme| format!("  - {}", theme.name))
        .collect::<Vec<_>>()
        .join("\n")
}

impl From<StaticTheme> for Theme {
    fn from(theme: StaticTheme) -> Self {
        Self {
            path: theme.path.to_string(),
            line: theme.line.to_string(),
            pos: theme.pos.to_string(),
            matched: theme.matched.to_string(),
            text: theme.text.to_string(),
        }
    }
}

fn theme_from_custom_colors(colors: &str) -> Theme {
    let default_color_parts = [
        DEFAULT_THEME.path,
        DEFAULT_THEME.line,
        DEFAULT_THEME.pos,
        DEFAULT_THEME.matched,
        DEFAULT_THEME.text,
    ];
    let mut color_parts: Vec<&str> = colors.split(':').collect();

    for i in 0..5 {
        if color_parts.get(i).is_none_or(|part| part.is_empty()) {
            if i < color_parts.len() {
                color_parts[i] = default_color_parts[i];
            } else {
                color_parts.push(default_color_parts[i]);
            }
        }
    }

    Theme {
        path: color_parts[0].to_string(),
        line: color_parts[1].to_string(),
        pos: color_parts[2].to_string(),
        matched: color_parts[3].to_string(),
        text: color_parts[4].to_string(),
    }
}

fn previous_char_boundary(text: &str, mut index: usize) -> usize {
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }

    index
}

fn next_char_boundary(text: &str, mut index: usize) -> usize {
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }

    index
}

fn push_themed_text(output: &mut String, theme: &Theme, text: &str, no_color: bool) {
    if no_color {
        output.push_str(text);
    } else {
        output.push_str(&format!("\x1b[{}m{}{}", theme.text, text, RESET));
    }
}

fn render_line_segment(
    output: &mut String,
    line: &str,
    match_ranges: &[(usize, usize)],
    theme: &Theme,
    no_color: bool,
    start: usize,
    end: usize,
) {
    let mut cursor = start;

    for &(match_start, match_end) in match_ranges {
        if match_end <= start {
            continue;
        }
        if match_start >= end {
            break;
        }

        push_themed_text(output, theme, &line[cursor..match_start], no_color);
        if no_color {
            output.push_str(&line[match_start..match_end]);
        } else {
            output.push_str(&format!(
                "\x1b[{}m{}{}",
                theme.matched,
                &line[match_start..match_end],
                RESET
            ));
        }
        cursor = match_end;
    }

    push_themed_text(output, theme, &line[cursor..end], no_color);
}

fn render_matched_line(
    line: &str,
    match_ranges: &[(usize, usize)],
    theme: &Theme,
    no_abbrev: bool,
    no_color: bool,
) -> String {
    if no_abbrev || line.len() <= ABBREV_THRESHOLD {
        let mut output = String::new();
        render_line_segment(
            &mut output,
            line,
            match_ranges,
            theme,
            no_color,
            0,
            line.len(),
        );
        return output;
    }

    let mut windows: Vec<(usize, usize)> = match_ranges
        .iter()
        .map(|&(match_start, match_end)| {
            let start = previous_char_boundary(line, match_start.saturating_sub(ABBREV_CONTEXT));
            let end = next_char_boundary(
                line,
                match_end.saturating_add(ABBREV_CONTEXT).min(line.len()),
            );
            (start, end)
        })
        .collect();

    windows.sort_unstable();

    let mut merged_windows: Vec<(usize, usize)> = Vec::new();
    for (start, end) in windows {
        if let Some((_, previous_end)) = merged_windows.last_mut()
            && start <= *previous_end
        {
            *previous_end = (*previous_end).max(end);
            continue;
        }

        merged_windows.push((start, end));
    }

    let mut output = String::new();

    for (index, (start, end)) in merged_windows.into_iter().enumerate() {
        if index == 0 {
            if start > 0 {
                push_themed_text(&mut output, theme, ELLIPSIS, no_color);
            }
        } else {
            push_themed_text(&mut output, theme, ELLIPSIS, no_color);
        }

        render_line_segment(&mut output, line, match_ranges, theme, no_color, start, end);
    }

    if match_ranges
        .last()
        .map(|(_, last_match_end)| last_match_end.saturating_add(ABBREV_CONTEXT) < line.len())
        .unwrap_or(false)
    {
        push_themed_text(&mut output, theme, ELLIPSIS, no_color);
    }

    output
}

fn render_context_line(line: &str, theme: &Theme, no_abbrev: bool, no_color: bool) -> String {
    let mut output = String::new();

    if no_abbrev || line.len() <= ABBREV_THRESHOLD {
        push_themed_text(&mut output, theme, line, no_color);
        return output;
    }

    let end = previous_char_boundary(line, ABBREV_THRESHOLD - ELLIPSIS.len());
    push_themed_text(&mut output, theme, &line[..end], no_color);
    push_themed_text(&mut output, theme, ELLIPSIS, no_color);

    output
}

struct LineMatch<'a> {
    number: usize,
    text: &'a str,
    match_ranges: Vec<(usize, usize)>,
}

fn read_match_file(
    file_path: &Path,
    pattern: &Regex,
    theme: &Arc<Theme>,
    no_abbrev: bool,
    no_color: bool,
    before: usize,
    after: usize,
) -> io::Result<String> {
    let mut result = String::new();
    let mut file = File::open(file_path)?;
    let mut bytes = Vec::new();

    let mut prefix = [0u8; 8192];
    let prefix_len = file.read(&mut prefix)?;
    let prefix = &prefix[..prefix_len];

    if prefix.contains(&0) {
        return Ok(String::new());
    }

    bytes.extend_from_slice(prefix);
    file.read_to_end(&mut bytes)?;

    if bytes.contains(&0) {
        return Ok(String::new());
    }

    let contents = match String::from_utf8(bytes) {
        Ok(contents) => contents,
        Err(_) => return Ok(String::new()),
    };

    let lines: Vec<LineMatch<'_>> = contents
        .lines()
        .enumerate()
        .map(|(index, line)| LineMatch {
            number: index + 1,
            text: line,
            match_ranges: pattern
                .find_iter(line)
                .map(|matched| (matched.start(), matched.end()))
                .collect(),
        })
        .collect();

    let mut ranges = Vec::new();

    for (index, line) in lines.iter().enumerate() {
        if line.match_ranges.is_empty() {
            continue;
        }

        let start = index.saturating_sub(before);
        let end = index
            .saturating_add(after)
            .min(lines.len().saturating_sub(1));
        ranges.push((start, end));
    }

    if ranges.is_empty() {
        return Ok(result);
    }

    ranges.sort_unstable();

    let mut merged_ranges: Vec<(usize, usize)> = Vec::new();
    for (start, end) in ranges {
        if let Some((_, previous_end)) = merged_ranges.last_mut()
            && start <= previous_end.saturating_add(1)
        {
            *previous_end = (*previous_end).max(end);
            continue;
        }

        merged_ranges.push((start, end));
    }

    if no_color {
        result.push_str(&format!("{}\n", file_path.to_string_lossy()));
    } else {
        result.push_str(&format!(
            "\x1b[{}m{}{}\n",
            theme.path,
            file_path.to_string_lossy(),
            RESET
        ));
    }

    let mut rendered_lines: Vec<(String, usize, Option<String>)> = Vec::new();

    for (group_index, (start, end)) in merged_ranges.iter().copied().enumerate() {
        if group_index > 0 {
            rendered_lines.push(("--".to_string(), 2, None));
        }

        for line in &lines[start..=end] {
            let mut index_prefix = String::new();
            let mut index_prefix_len = 0;

            if line.match_ranges.is_empty() {
                if no_color {
                    index_prefix.push_str(&format!("{}-", line.number));
                } else {
                    index_prefix
                        .push_str(&format!("\x1b[{}m{}{}-", theme.line, line.number, RESET));
                }
                index_prefix_len += line.number.to_string().len() + 1;

                rendered_lines.push((
                    index_prefix,
                    index_prefix_len,
                    Some(render_context_line(line.text, theme, no_abbrev, no_color)),
                ));
                continue;
            }

            let mut show_prefix = true;

            for &(match_start, _) in &line.match_ranges {
                let display_pos = line.text[..match_start].chars().count() + 1;

                once!(show_prefix, {
                    if no_color {
                        index_prefix.push_str(&format!("{}:", line.number));
                    } else {
                        index_prefix
                            .push_str(&format!("\x1b[{}m{}{}:", theme.line, line.number, RESET));
                    }
                    index_prefix_len += line.number.to_string().len() + 1;
                });
                if no_color {
                    index_prefix.push_str(&format!("{}:", display_pos));
                } else {
                    index_prefix.push_str(&format!("\x1b[{}m{}{}:", theme.pos, display_pos, RESET));
                }
                index_prefix_len += display_pos.to_string().len() + 1;
            }

            rendered_lines.push((
                index_prefix,
                index_prefix_len,
                Some(render_matched_line(
                    line.text,
                    &line.match_ranges,
                    theme,
                    no_abbrev,
                    no_color,
                )),
            ));
        }
    }

    let max_index_prefix_len = rendered_lines
        .iter()
        .map(|(_, len, _)| *len)
        .max()
        .unwrap_or(0);

    for (index_prefix, index_prefix_len, rendered_line) in rendered_lines {
        let Some(rendered_line) = rendered_line else {
            result.push_str(&index_prefix);
            result.push('\n');
            continue;
        };

        let padding_len = (max_index_prefix_len + 1) - index_prefix_len;

        result.push_str(&index_prefix);
        result.push_str(&" ".repeat(padding_len));
        result.push_str(&rendered_line);
        result.push('\n');
    }

    Ok(result)
}

fn file_walker(search_path: &Path, respect_ignore: bool) -> ignore::Walk {
    let mut builder = WalkBuilder::new(search_path);
    builder
        .standard_filters(false)
        .hidden(false)
        .ignore(respect_ignore)
        .git_ignore(respect_ignore)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .parents(false);

    builder.build()
}

async fn join_search_task(
    set: &mut JoinSet<io::Result<String>>,
    stdout_lock: &Arc<Mutex<()>>,
) -> io::Result<()> {
    let Some(res) = set.join_next().await else {
        return Ok(());
    };
    let output = res.map_err(io::Error::other)??;

    if !output.is_empty() {
        let _guard = stdout_lock.lock().await;
        print!("{output}");
    }

    Ok(())
}

fn terminal_supports_color_for_env(
    stdout_is_terminal: bool,
    no_color_env: bool,
    term: Option<&str>,
    colorterm: Option<&str>,
) -> bool {
    if !stdout_is_terminal || no_color_env {
        return false;
    }

    if term.is_some_and(|term| term == "dumb") {
        return false;
    }

    let colorterm = colorterm.unwrap_or_default().to_lowercase();
    if colorterm == "truecolor" || colorterm == "24bit" {
        return true;
    }

    let term = term.unwrap_or_default().to_lowercase();
    term.contains("256color")
}

fn terminal_supports_color() -> bool {
    terminal_supports_color_for_env(
        std::io::stdout().is_terminal(),
        std::env::var_os("NO_COLOR").is_some(),
        std::env::var("TERM").ok().as_deref(),
        std::env::var("COLORTERM").ok().as_deref(),
    )
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let args = Args::parse();

    if args.list_themes {
        for theme in THEMES {
            println!("{}", theme.name);
        }

        return Ok(());
    }

    let pattern_text = args.pattern.clone().unwrap();

    let pattern = Regex::new(&pattern_text)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
    if pattern.is_match("") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "pattern must not match the empty string",
        ));
    }

    let theme = match (args.colors.as_deref(), args.theme.as_deref()) {
        (Some(colors), _) => theme_from_custom_colors(colors),
        (None, Some(theme)) => match theme_for_name(theme) {
            Some(theme) => theme,
            None => {
                eprintln!("Unknown theme: {theme}");
                eprintln!("\nAvailable themes:\n{}", formatted_theme_list());
                process::exit(2);
            }
        },
        (None, None) => Theme::from(DEFAULT_THEME),
    };

    let theme = Arc::new(theme);

    let regex = Arc::new(pattern);
    let stdout_lock = Arc::new(Mutex::new(()));
    let search_path = args.search_path.as_deref().unwrap_or(Path::new("."));

    let mut set = JoinSet::new();
    let max_concurrent = std::thread::available_parallelism()?.get();
    let no_color = args.no_color || !terminal_supports_color();
    let no_abbrev = args.no_abbrev;
    let before = args.before.or(args.context).unwrap_or(0);
    let after = args.after.or(args.context).unwrap_or(0);

    for entry in file_walker(search_path, args.respect_ignore) {
        let entry = entry.map_err(io::Error::other)?;
        if !entry
            .file_type()
            .is_some_and(|file_type| file_type.is_file())
        {
            continue;
        }

        let entry_path = entry.path().to_path_buf();
        let regex = Arc::clone(&regex);
        let theme = Arc::clone(&theme);

        if set.len() >= max_concurrent {
            join_search_task(&mut set, &stdout_lock).await?;
        }

        set.spawn_blocking(move || {
            read_match_file(
                &entry_path,
                &regex,
                &theme,
                no_abbrev,
                no_color,
                before,
                after,
            )
        });
    }

    while !set.is_empty() {
        join_search_task(&mut set, &stdout_lock).await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_from_colors_uses_all_custom_parts() {
        let theme = theme_from_custom_colors("path:line:pos:matched:text");

        assert_eq!(theme.path, "path");
        assert_eq!(theme.line, "line");
        assert_eq!(theme.pos, "pos");
        assert_eq!(theme.matched, "matched");
        assert_eq!(theme.text, "text");
    }

    #[test]
    fn theme_from_colors_fills_missing_parts_from_matching_defaults() {
        let theme = theme_from_custom_colors("path:line:pos");

        assert_eq!(theme.path, "path");
        assert_eq!(theme.line, "line");
        assert_eq!(theme.pos, "pos");
        assert_eq!(theme.matched, DEFAULT_THEME.matched);
        assert_eq!(theme.text, DEFAULT_THEME.text);
    }

    #[test]
    fn theme_from_colors_uses_defaults_for_empty_input() {
        let theme = theme_from_custom_colors("");

        assert_eq!(theme.path, DEFAULT_THEME.path);
        assert_eq!(theme.line, DEFAULT_THEME.line);
        assert_eq!(theme.pos, DEFAULT_THEME.pos);
        assert_eq!(theme.matched, DEFAULT_THEME.matched);
        assert_eq!(theme.text, DEFAULT_THEME.text);
    }

    #[test]
    fn theme_from_colors_uses_defaults_for_empty_parts() {
        let theme = theme_from_custom_colors("path::pos");

        assert_eq!(theme.path, "path");
        assert_eq!(theme.line, DEFAULT_THEME.line);
        assert_eq!(theme.pos, "pos");
        assert_eq!(theme.matched, DEFAULT_THEME.matched);
        assert_eq!(theme.text, DEFAULT_THEME.text);
    }

    #[test]
    fn terminal_supports_color_for_env_rejects_non_terminal_stdout() {
        assert!(!terminal_supports_color_for_env(
            false,
            false,
            Some("xterm-256color"),
            None,
        ));
    }

    #[test]
    fn terminal_supports_color_for_env_rejects_no_color_env() {
        assert!(!terminal_supports_color_for_env(
            true,
            true,
            Some("xterm-256color"),
            None,
        ));
    }

    #[test]
    fn terminal_supports_color_for_env_rejects_dumb_term() {
        assert!(!terminal_supports_color_for_env(
            true,
            false,
            Some("dumb"),
            Some("truecolor"),
        ));
    }

    #[test]
    fn terminal_supports_color_for_env_accepts_truecolor_colorterm() {
        assert!(terminal_supports_color_for_env(
            true,
            false,
            Some("xterm"),
            Some("truecolor"),
        ));
    }

    #[test]
    fn terminal_supports_color_for_env_accepts_24bit_colorterm() {
        assert!(terminal_supports_color_for_env(
            true,
            false,
            Some("xterm"),
            Some("24bit"),
        ));
    }

    #[test]
    fn terminal_supports_color_for_env_accepts_256color_term() {
        assert!(terminal_supports_color_for_env(
            true,
            false,
            Some("xterm-256color"),
            None,
        ));
    }

    #[test]
    fn terminal_supports_color_for_env_rejects_basic_color_term() {
        assert!(!terminal_supports_color_for_env(
            true,
            false,
            Some("xterm"),
            None,
        ));
    }
}
