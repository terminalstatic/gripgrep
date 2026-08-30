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

const RED_BOLD: &str = "\x1b[1;31m";
const RESET: &str = "\x1b[0m";

#[derive(Parser, Debug)]
#[command(version, about = "A grep like tool")]
struct Args {
    // Highlighting Color
    #[arg(short, long)]
    color: Option<String>,

    // The pattern to match
    pattern: String,
}

pub(crate) static PARSED_ARGS: OnceLock<Args> = OnceLock::new();

fn read_match_file(path: &Path, pattern: &Regex, color: &Arc<String>) -> io::Result<String> {
    let mut result = String::new();
    let contents = fs::read_to_string(path)?;

    let mut filename_show = true;
    let mut matched_lines: Vec<String> = Vec::new();
    let mut indexes_lines: Vec<String> = Vec::new();

    for (line_number, line) in contents.lines().enumerate() {
        let mut matches = pattern.find_iter(line).peekable();
        if matches.peek().is_none() {
            continue;
        }

        let mut indexes = String::new();
        let mut matched = String::new();
        let mut last = 0;
        let mut prefix_show = true;

        once!(filename_show, {
            result.push_str(&format!("{}{}{}\n", color, path.to_string_lossy(), RESET));
        });

        for m in matches {
            //print! print!
            once!(prefix_show, {
                indexes.push_str(&format!("{}:", line_number + 1));
            });
            indexes.push_str(&format!("{}:", m.start()));
            matched.push_str(&format!("{}", &line[last..m.start()]));
            //print!("{}{}{}", color, m.as_str(), RESET);

            let formatted = format!("{}{}{}", color, m.as_str(), RESET);
            matched.push_str(&formatted);
            last = m.end();
        }
        indexes_lines.push(indexes);
        matched_lines.push(format!("{}{}", &matched, &line[last..]));
    }

    let longest_index = indexes_lines.iter().max_by_key(|i| i.len());

    let max_len = longest_index.map(|i| i.len()).unwrap_or(0);

    for (index_line, matched_line) in indexes_lines.iter().zip(matched_lines.iter()) {
        let index_len = index_line.len();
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
    color: Arc<String>,
    stdout_lock: Arc<Mutex<()>>,
) -> io::Result<()> {
    let mut entries = async_fs::read_dir(path).await?;

    while let Some(entry) = entries.next_entry().await? {
        let file_type = entry.file_type().await?;
        if file_type.is_file() && is_text(&entry.path())? {
            //println!("File: {:?}", entry.file_name());
            let output = read_match_file(&entry.path(), &pattern, &color)?;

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
    let mut args = Args::parse();

    if args.color.is_none() {
        args.color = Some(RED_BOLD.to_string());
    } else if let Some(color) = args.color.as_mut() {
        *color = format!("\x1b[{}m", color);
    }

    PARSED_ARGS
        .set(Args {
            color: args.color.clone(),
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

    let regex = Arc::new(pattern);
    let color = Arc::new(args.color.clone().unwrap());

    let stdout_lock = Arc::new(Mutex::new(()));

    let mut set = JoinSet::new();
    let max_concurrent = std::thread::available_parallelism()?.get();

    for dir in dirs {
        let regex = Arc::clone(&regex);
        let color = Arc::clone(&color);
        let stdout_lock = Arc::clone(&stdout_lock);

        if set.len() >= max_concurrent {
            let res = set.join_next().await.expect("JoinSet unexpectedly empty");
            let inner = res.map_err(io::Error::other)?;
            inner?;
        }
        set.spawn(async move { search_dir(dir, regex, color, stdout_lock).await });
    }

    while let Some(res) = set.join_next().await {
        let inner = res.map_err(io::Error::other)?;
        inner?;
    }

    Ok(())
}
