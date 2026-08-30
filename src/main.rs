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
const RESET: &str = "\x1b[0m";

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
    #[arg(long)]
    themes_list: bool,

    // The pattern to match
    #[arg(required_unless_present = "themes_list")]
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

fn theme_colors(name: &str) -> Option<&'static str> {
    THEMES
        .iter()
        .find(|(theme_name, _)| theme_name.eq_ignore_ascii_case(name.trim()))
        .map(|(_, colors)| *colors)
}

fn theme_list() -> String {
    THEMES
        .iter()
        .map(|(theme_name, _)| format!("  - {theme_name}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn read_match_file(path: &Path, pattern: &Regex, theme: &Arc<Theme>) -> io::Result<String> {
    let mut result = String::new();
    let contents = fs::read_to_string(path)?;

    let mut filename_show = true;
    let mut matched_lines: Vec<String> = Vec::new();
    let mut indexes_lines: Vec<(String, usize)> = Vec::new();

    for (line_number, line) in contents.lines().enumerate() {
        let mut matches = pattern.find_iter(line).peekable();
        if matches.peek().is_none() {
            continue;
        }

        let mut indexes = String::new();
        let mut indexes_len = 0;
        let mut matched = String::new();
        let mut last = 0;
        let mut prefix_show = true;

        once!(filename_show, {
            result.push_str(&format!(
                "{}{}{}\n",
                format!("\x1b[{}m", theme.path),
                path.to_string_lossy(),
                RESET
            ));
        });

        for m in matches {
            //print! print!
            once!(prefix_show, {
                indexes.push_str(&format!(
                    "\x1b[{}m{}{}:",
                    theme.line,
                    line_number + 1,
                    RESET
                ));
                indexes_len += (line_number + 1).to_string().len() + 1;
            });
            indexes.push_str(&format!("\x1b[{}m{}{}:", theme.pos, m.start(), RESET));
            indexes_len += m.start().to_string().len() + 1;
            matched.push_str(&format!(
                "\x1b[{}m{}{}",
                theme.text,
                &line[last..m.start()],
                RESET
            ));

            let formatted = format!(
                "{}{}{}",
                format!("\x1b[{}m", theme.matched),
                m.as_str(),
                RESET
            );
            matched.push_str(&formatted);
            last = m.end();
        }
        indexes_lines.push((indexes, indexes_len));
        matched_lines.push(format!(
            "{}\x1b[{}m{}{}",
            &matched,
            theme.text,
            &line[last..],
            RESET
        ));
    }

    let longest_index = indexes_lines.iter().map(|(_, len)| *len).max();

    let max_len = longest_index.unwrap_or(0);

    for ((index_line, index_len), matched_line) in indexes_lines.iter().zip(matched_lines.iter()) {
        let len_diff = (max_len + 1) - index_len;
        //println!("{}-{}-{}", max_len, index_len, len_diff);

        result.push_str(index_line);
        result.push_str(&" ".repeat(len_diff));
        result.push_str(matched_line);
        result.push('\n');
    }

    Ok(result)
}

fn collect_dirs(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();

    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            dirs.push(path.clone());
            dirs.extend(collect_dirs(&path)?);
        }
    }

    Ok(dirs)
}

async fn search_dir(
    path: PathBuf,
    pattern: Arc<Regex>,
    theme: Arc<Theme>,
    stdout_lock: Arc<Mutex<()>>,
) -> io::Result<()> {
    let mut entries = async_fs::read_dir(path).await?;

    while let Some(entry) = entries.next_entry().await? {
        let file_type = entry.file_type().await?;
        if file_type.is_file() && is_text(&entry.path())? {
            //println!("File: {:?}", entry.file_name());
            let output = read_match_file(&entry.path(), &pattern, &theme)?;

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
fn debug_print_dirs(dirs: &[PathBuf]) {
    for dir in dirs {
        println!("Directory: {}", dir.display());
    }
}

fn is_text(path: &Path) -> io::Result<bool> {
    let mut file = File::open(path)?;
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
            themes_list: args.themes_list,
            pattern: args.pattern.clone(),
        })
        .unwrap();

    if args.themes_list {
        for (theme_name, _) in THEMES {
            println!("{theme_name}");
        }

        return Ok(());
    }

    let pattern_arg = PARSED_ARGS.get().unwrap().pattern.clone().unwrap();

    let pattern =
        Regex::new(&pattern_arg).map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
    if pattern.is_match("") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "pattern must not match the empty string",
        ));
    }

    let mut dirs = vec![PathBuf::from(".")];
    dirs.extend(collect_dirs(Path::new("."))?);
    //#[cfg(debug_assertions)]
    //debug_print_dirs(&dirs);

    let colors = match (args.colors.clone(), args.theme.as_deref()) {
        (Some(colors), _) => colors,
        (None, Some(theme)) => match theme_colors(theme) {
            Some(colors) => colors.to_string(),
            None => {
                eprintln!("Unknown theme: {theme}");
                eprintln!("\nAvailable themes:\n{}", theme_list());
                process::exit(2);
            }
        },
        (None, None) => DEFAULT_COLORS.to_string(),
    };

    let default_colors_vec: Vec<&str> = DEFAULT_COLORS.split(':').collect();
    let mut colors_vec: Vec<&str> = colors.split(':').collect();

    for i in (colors_vec.len() - 1)..5 {
        colors_vec.push(default_colors_vec[i]);
    }

    let theme = Arc::new(Theme {
        path: colors_vec[0].to_string(),
        line: colors_vec[1].to_string(),
        pos: colors_vec[2].to_string(),
        matched: colors_vec[3].to_string(),
        text: colors_vec[4].to_string(),
    });

    let regex = Arc::new(pattern);
    let stdout_lock = Arc::new(Mutex::new(()));

    let mut set = JoinSet::new();
    let max_concurrent = std::thread::available_parallelism()?.get();

    for dir in dirs {
        let regex = Arc::clone(&regex);
        let theme = Arc::clone(&theme);
        let stdout_lock = Arc::clone(&stdout_lock);

        if set.len() >= max_concurrent {
            let res = set.join_next().await.expect("JoinSet unexpectedly empty");
            let inner = res.map_err(io::Error::other)?;
            inner?;
        }
        set.spawn(async move { search_dir(dir, regex, theme, stdout_lock).await });
    }

    while let Some(res) = set.join_next().await {
        let inner = res.map_err(io::Error::other)?;
        inner?;
    }

    Ok(())
}
