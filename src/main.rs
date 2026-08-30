use clap::Parser;
use regex::Regex;
use std::fs;
use std::fs::File;
use std::io;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;
use std::sync::OnceLock;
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
const DEFAULT_COLORS: &str = "38;5;75:38;5;009:38;5;141:38;5;208:38;5;15";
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

pub(crate) static PARSED_ARGS: OnceLock<Args> = OnceLock::new();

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

fn read_match_file(file_path: &Path, pattern: &Regex, theme: &Arc<Theme>) -> io::Result<String> {
    let mut result = String::new();
    let contents = fs::read_to_string(file_path)?;

    let mut show_filename = true;
    let mut matched_lines: Vec<String> = Vec::new();
    let mut index_prefix_lines: Vec<(String, usize)> = Vec::new();

    for (line_number, line) in contents.lines().enumerate() {
        let mut matches = pattern.find_iter(line).peekable();
        if matches.peek().is_none() {
            continue;
        }

        let mut index_prefix = String::new();
        let mut index_prefix_len = 0;
        let mut line_output = String::new();
        let mut last = 0;
        let mut show_prefix = true;

        once!(show_filename, {
            result.push_str(&format!(
                "{}{}{}\n",
                format!("\x1b[{}m", theme.path),
                file_path.to_string_lossy(),
                RESET
            ));
        });

        for m in matches {
            //print! print!
            once!(show_prefix, {
                index_prefix.push_str(&format!(
                    "\x1b[{}m{}{}:",
                    theme.line,
                    line_number + 1,
                    RESET
                ));
                index_prefix_len += (line_number + 1).to_string().len() + 1;
            });
            index_prefix.push_str(&format!("\x1b[{}m{}{}:", theme.pos, m.start(), RESET));
            index_prefix_len += m.start().to_string().len() + 1;
            line_output.push_str(&format!(
                "\x1b[{}m{}{}",
                theme.text,
                &line[last..m.start()],
                RESET
            ));

            let formatted_match = format!(
                "{}{}{}",
                format!("\x1b[{}m", theme.matched),
                m.as_str(),
                RESET
            );
            line_output.push_str(&formatted_match);
            last = m.end();
        }
        index_prefix_lines.push((index_prefix, index_prefix_len));
        matched_lines.push(format!(
            "{}\x1b[{}m{}{}",
            &line_output,
            theme.text,
            &line[last..],
            RESET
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
) -> io::Result<()> {
    let mut entries = async_fs::read_dir(dir_path).await?;

    while let Some(entry) = entries.next_entry().await? {
        let file_type = entry.file_type().await?;
        let entry_path = entry.path();

        if file_type.is_file() && is_text(&entry_path)? {
            //println!("File: {:?}", entry.file_name());
            let output = read_match_file(&entry_path, &pattern, &theme)?;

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

fn is_text(file_path: &Path) -> io::Result<bool> {
    let mut file = File::open(file_path)?;
    let mut buf = [0u8; 8192];

    let n = file.read(&mut buf)?;
    let buf = &buf[..n];

    Ok(!buf.contains(&0) && std::str::from_utf8(buf).is_ok())
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let args = Args::parse();

    PARSED_ARGS
        .set(Args {
            colors: args.colors.clone(),
            theme: args.theme.clone(),
            list_themes: args.list_themes,
            pattern: args.pattern.clone(),
        })
        .unwrap();

    if args.list_themes {
        for (theme_name, _) in THEMES {
            println!("{theme_name}");
        }

        return Ok(());
    }

    let pattern_text = PARSED_ARGS.get().unwrap().pattern.clone().unwrap();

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

    let default_color_parts: Vec<&str> = DEFAULT_COLORS.split(':').collect();
    let mut color_parts: Vec<&str> = colors.split(':').collect();

    for i in (color_parts.len() - 1)..5 {
        color_parts.push(default_color_parts[i]);
    }

    let theme = Arc::new(Theme {
        path: color_parts[0].to_string(),
        line: color_parts[1].to_string(),
        pos: color_parts[2].to_string(),
        matched: color_parts[3].to_string(),
        text: color_parts[4].to_string(),
    });

    let regex = Arc::new(pattern);
    let stdout_lock = Arc::new(Mutex::new(()));

    let mut set = JoinSet::new();
    let max_concurrent = std::thread::available_parallelism()?.get();

    for dir_path in dir_paths {
        let regex = Arc::clone(&regex);
        let theme = Arc::clone(&theme);
        let stdout_lock = Arc::clone(&stdout_lock);

        if set.len() >= max_concurrent {
            let res = set.join_next().await.expect("JoinSet unexpectedly empty");
            let inner = res.map_err(io::Error::other)?;
            inner?;
        }
        set.spawn(async move { search_dir(dir_path, regex, theme, stdout_lock).await });
    }

    while let Some(res) = set.join_next().await {
        let inner = res.map_err(io::Error::other)?;
        inner?;
    }

    Ok(())
}
