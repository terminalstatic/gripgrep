use clap::Parser;
use regex::Regex;
use std::fs;
use std::fs::File;
use std::io;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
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

#[derive(Parser, Debug)]
#[command(version, about = "A grep like tool")]
struct Args {
    // Highlighting Color
    #[arg(short, long)]
    colors: Option<String>,

    // The pattern to match
    pattern: String,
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
            pattern: args.pattern.clone(),
        })
        .unwrap();

    let pattern_arg = PARSED_ARGS.get().unwrap().pattern.clone();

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

    let colors = args.colors.clone().unwrap_or(DEFAULT_COLORS.to_string());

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
