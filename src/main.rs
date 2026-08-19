use clap::Parser;
use regex::Regex;
use std::env::args;
use std::fs;
use std::fs::File;
use std::io;
use std::io::Read;
use std::path::Path;

#[derive(Parser, Debug)]
#[command(version, about = "A grep like tool")]
struct Args {
    // Highlighting Color
    #[arg(short, long)]
    color: String,

    // The pattern to match
    pattern: String,
}

fn read_match_file(path: &Path, pattern: &Regex) -> io::Result<()> {
    let contents = fs::read_to_string(path)?;

    for (line_number, line) in contents.lines().enumerate() {
        if pattern.is_match(line) {
            println!("{}:{}:{}", path.display(), line_number + 1, line);
        }
    }

    Ok(())
}

fn walk_dir(path: &Path, pattern: &Regex) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            walk_dir(&path, pattern)?;
        } else {
            let is_text = is_text(&path);
            match is_text {
                Ok(true) => read_match_file(&path, pattern)?,
                Ok(false) => {}
                Err(_) => {}
            }
        }
    }

    Ok(())
}

fn is_text(path: &Path) -> io::Result<bool> {
    let mut file = File::open(path)?;
    let mut buf = [0u8; 8192];

    let n = file.read(&mut buf)?;
    let buf = &buf[..n];

    Ok(!buf.contains(&0) && std::str::from_utf8(buf).is_ok())
}

fn main() -> io::Result<()> {
    let args = Args::parse();
    let pattern = args.pattern.clone();

    let pattern =
        Regex::new(&pattern).map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;

    walk_dir(Path::new("."), &pattern)?;
    Ok(())
}
