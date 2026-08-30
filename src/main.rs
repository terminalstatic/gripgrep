use clap::Parser;
use regex::Regex;
use std::fs;
use std::fs::File;
use std::io;
use std::io::IsTerminal;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;
use tokio::fs as async_fs;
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
const DEFAULT_COLORS: &str = "38;5;75:38;5;009:38;5;141:38;5;214:38;5;15";
const THEMES: &[(&str, &str)] = &[
    (
        "tokyo night",
        "38;5;111:38;5;203:38;5;176:38;5;220:38;5;189",
    ),
    ("catppuccin", "38;5;147:38;5;216:38;5;183:38;5;222:38;5;189"),
    ("ethereal", "38;5;159:38;5;219:38;5;177:38;5;228:38;5;195"),
    ("osaka jade", "38;5;115:38;5;150:38;5;108:38;5;120:38;5;194"),
    ("kanagawa", "38;5;110:38;5;203:38;5;179:38;5;216:38;5;187"),
    ("nord", "38;5;110:38;5;109:38;5;117:38;5;81:38;5;188"),
    ("miasma", "38;5;101:38;5;143:38;5;100:38;5;184:38;5;230"),
    ("hackerman", "38;5;46:38;5;40:38;5;82:38;5;46:38;5;250"),
    ("everforest", "38;5;108:38;5;214:38;5;142:38;5;208:38;5;230"),
    ("gruvbox", "38;5;214:38;5;167:38;5;142:38;5;208:38;5;230"),
    ("retro 82", "38;5;213:38;5;51:38;5;226:38;5;201:38;5;231"),
    ("ristretto", "38;5;180:38;5;173:38;5;137:38;5;209:38;5;223"),
    ("lumon", "38;5;239:38;5;244:38;5;248:38;5;160:38;5;235"),
    (
        "matte black",
        "38;5;250:38;5;244:38;5;240:38;5;255:38;5;248",
    ),
    ("vantablack", "38;5;238:38;5;242:38;5;240:38;5;255:38;5;250"),
    ("solitude", "38;5;109:38;5;146:38;5;103:38;5;117:38;5;188"),
    (
        "last horizon",
        "38;5;68:38;5;173:38;5;103:38;5;208:38;5;187",
    ),
    (
        "flexoki light",
        "38;5;24:38;5;130:38;5;95:38;5;160:38;5;235",
    ),
    (
        "rose pine dawn",
        "38;5;61:38;5;168:38;5;139:38;5;166:38;5;237",
    ),
    (
        "catppuccin latte",
        "38;5;105:38;5;202:38;5;134:38;5;166:38;5;238",
    ),
    ("white", "38;5;21:38;5;160:38;5;93:38;5;202:38;5;16"),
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

    // The pattern to match
    #[arg(required_unless_present = "list_themes")]
    pattern: Option<String>,
}

#[derive(Debug)]
struct Theme {
    path: String,
    line: String,
    pos: String,
    matched: String,
    text: String,
}

fn theme_colors_for(name: &str) -> Option<&'static str> {
    THEMES
        .iter()
        .find(|(theme_name, _)| theme_name.eq_ignore_ascii_case(name.trim()))
        .map(|(_, colors)| *colors)
}

fn formatted_theme_list() -> String {
    THEMES
        .iter()
        .map(|(theme_name, _)| format!("  - {theme_name}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn theme_from_colors(colors: &str) -> Theme {
    let default_color_parts: Vec<&str> = DEFAULT_COLORS.split(':').collect();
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

fn read_match_file(
    file_path: &Path,
    pattern: &Regex,
    theme: &Arc<Theme>,
    no_abbrev: bool,
    no_color: bool,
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

    let mut show_filename = true;
    let mut matched_lines: Vec<String> = Vec::new();
    let mut index_prefix_lines: Vec<(String, usize)> = Vec::new();

    for (line_number, line) in contents.lines().enumerate() {
        let match_ranges: Vec<(usize, usize)> = pattern
            .find_iter(line)
            .map(|matched| (matched.start(), matched.end()))
            .collect();
        if match_ranges.is_empty() {
            continue;
        }

        let mut index_prefix = String::new();
        let mut index_prefix_len = 0;
        let mut show_prefix = true;

        once!(show_filename, {
            if no_color {
                result.push_str(&format!("{}\n", file_path.to_string_lossy()));
            } else {
                result.push_str(&format!(
                    "{}{}{}\n",
                    format!("\x1b[{}m", theme.path),
                    file_path.to_string_lossy(),
                    RESET
                ));
            }
        });

        for &(match_start, _) in &match_ranges {
            let display_pos = line[..match_start].chars().count() + 1;

            once!(show_prefix, {
                if no_color {
                    index_prefix.push_str(&format!("{}:", line_number + 1));
                } else {
                    index_prefix.push_str(&format!(
                        "\x1b[{}m{}{}:",
                        theme.line,
                        line_number + 1,
                        RESET
                    ));
                }
                index_prefix_len += (line_number + 1).to_string().len() + 1;
            });
            if no_color {
                index_prefix.push_str(&format!("{}:", display_pos));
            } else {
                index_prefix.push_str(&format!("\x1b[{}m{}{}:", theme.pos, display_pos, RESET));
            }
            index_prefix_len += display_pos.to_string().len() + 1;
        }
        index_prefix_lines.push((index_prefix, index_prefix_len));
        matched_lines.push(render_matched_line(
            line,
            &match_ranges,
            theme,
            no_abbrev,
            no_color,
        ));
    }

    let longest_index_prefix_len = index_prefix_lines.iter().map(|(_, len)| *len).max();

    let max_index_prefix_len = longest_index_prefix_len.unwrap_or(0);

    for ((index_prefix, index_prefix_len), matched_line) in
        index_prefix_lines.iter().zip(matched_lines.iter())
    {
        let padding_len = (max_index_prefix_len + 1) - index_prefix_len;

        result.push_str(index_prefix);
        result.push_str(&" ".repeat(padding_len));
        result.push_str(matched_line);
        result.push('\n');
    }

    Ok(result)
}

fn collect_dirs(root_dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut dir_paths = Vec::new();

    for entry in fs::read_dir(root_dir)? {
        let entry = entry?;
        let entry_path = entry.path();

        if entry_path.is_dir() {
            dir_paths.push(entry_path.clone());
            dir_paths.extend(collect_dirs(&entry_path)?);
        }
    }

    Ok(dir_paths)
}

async fn search_dir(
    dir_path: PathBuf,
    pattern: Arc<Regex>,
    theme: Arc<Theme>,
    stdout_lock: Arc<Mutex<()>>,
    no_abbrev: bool,
    no_color: bool,
) -> io::Result<()> {
    let mut entries = async_fs::read_dir(dir_path).await?;

    while let Some(entry) = entries.next_entry().await? {
        let file_type = entry.file_type().await?;
        let entry_path = entry.path();

        if file_type.is_file() {
            let pattern = Arc::clone(&pattern);
            let theme = Arc::clone(&theme);

            let output = tokio::task::spawn_blocking(move || -> io::Result<String> {
                read_match_file(&entry_path, &pattern, &theme, no_abbrev, no_color)
            })
            .await
            .map_err(io::Error::other)??;

            if !output.is_empty() {
                let _guard = stdout_lock.lock().await;
                print!("{output}");
            }
        }
    }

    Ok(())
}

#[allow(dead_code)]
#[cfg(debug_assertions)]
fn debug_print_dirs(dir_paths: &[PathBuf]) {
    for dir_path in dir_paths {
        println!("Directory: {}", dir_path.display());
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_from_colors_uses_all_custom_parts() {
        let theme = theme_from_colors("path:line:pos:matched:text");

        assert_eq!(theme.path, "path");
        assert_eq!(theme.line, "line");
        assert_eq!(theme.pos, "pos");
        assert_eq!(theme.matched, "matched");
        assert_eq!(theme.text, "text");
    }

    #[test]
    fn theme_from_colors_fills_missing_parts_from_matching_defaults() {
        let theme = theme_from_colors("path:line:pos");
        let default_parts: Vec<&str> = DEFAULT_COLORS.split(':').collect();

        assert_eq!(theme.path, "path");
        assert_eq!(theme.line, "line");
        assert_eq!(theme.pos, "pos");
        assert_eq!(theme.matched, default_parts[3]);
        assert_eq!(theme.text, default_parts[4]);
    }

    #[test]
    fn theme_from_colors_uses_defaults_for_empty_input() {
        let theme = theme_from_colors("");
        let default_parts: Vec<&str> = DEFAULT_COLORS.split(':').collect();

        assert_eq!(theme.path, default_parts[0]);
        assert_eq!(theme.line, default_parts[1]);
        assert_eq!(theme.pos, default_parts[2]);
        assert_eq!(theme.matched, default_parts[3]);
        assert_eq!(theme.text, default_parts[4]);
    }

    #[test]
    fn theme_from_colors_uses_defaults_for_empty_parts() {
        let theme = theme_from_colors("path::pos");
        let default_parts: Vec<&str> = DEFAULT_COLORS.split(':').collect();

        assert_eq!(theme.path, "path");
        assert_eq!(theme.line, default_parts[1]);
        assert_eq!(theme.pos, "pos");
        assert_eq!(theme.matched, default_parts[3]);
        assert_eq!(theme.text, default_parts[4]);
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

#[tokio::main]
async fn main() -> io::Result<()> {
    let args = Args::parse();

    if args.list_themes {
        for (theme_name, _) in THEMES {
            println!("{theme_name}");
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

    let mut dir_paths = vec![PathBuf::from(".")];
    dir_paths.extend(collect_dirs(Path::new("."))?);
    //#[cfg(debug_assertions)]
    //debug_print_dirs(&dir_paths);

    let colors = match (args.colors.clone(), args.theme.as_deref()) {
        (Some(colors), _) => colors,
        (None, Some(theme)) => match theme_colors_for(theme) {
            Some(colors) => colors.to_string(),
            None => {
                eprintln!("Unknown theme: {theme}");
                eprintln!("\nAvailable themes:\n{}", formatted_theme_list());
                process::exit(2);
            }
        },
        (None, None) => DEFAULT_COLORS.to_string(),
    };

    let theme = Arc::new(theme_from_colors(&colors));

    let regex = Arc::new(pattern);
    let stdout_lock = Arc::new(Mutex::new(()));

    let mut set = JoinSet::new();
    let max_concurrent = std::thread::available_parallelism()?.get();
    let no_color = args.no_color || !terminal_supports_color();

    for dir_path in dir_paths {
        let regex = Arc::clone(&regex);
        let theme = Arc::clone(&theme);
        let stdout_lock = Arc::clone(&stdout_lock);

        if set.len() >= max_concurrent {
            let res = set.join_next().await.expect("JoinSet unexpectedly empty");
            let inner = res.map_err(io::Error::other)?;
            inner?;
        }
        set.spawn(async move {
            search_dir(
                dir_path,
                regex,
                theme,
                stdout_lock,
                args.no_abbrev,
                no_color,
            )
            .await
        });
    }

    while let Some(res) = set.join_next().await {
        let inner = res.map_err(io::Error::other)?;
        inner?;
    }

    Ok(())
}
