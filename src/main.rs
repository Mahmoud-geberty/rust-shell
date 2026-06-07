use is_executable::is_executable;
#[allow(unused_imports)]
use std::io::{self, Write};
use std::{env, path::PathBuf};

fn find_in_path(exec: &str) -> Option<PathBuf> {
    let path_key = "PATH";
    let path = env::var_os(path_key).expect("PATH not found");
    let path_iter = env::split_paths(&path);
    for dir in path_iter {
        let exec_path = dir.join(exec);
        if exec_path.is_file() && is_executable(&exec_path) {
            return Some(exec_path);
        }
    }
    None
}

fn main() {
    // TODO: I don't like this, because I'd have to add every new command here and also handle it
    // separately when parsing inputs
    const BUILTIN: &[&str] = &["echo", "exit", "type"];
    loop {
        print!("$ ");
        io::stdout().flush().unwrap();

        let mut input_buff = String::new();
        io::stdin()
            .read_line(&mut input_buff)
            .expect("failed to read stdin");

        let trimmed_input = input_buff.trim();
        let (cmd, opts) = trimmed_input
            .split_once(" ")
            .unwrap_or_else(|| (trimmed_input, ""));

        if cmd == "exit" {
            break;
        } else if cmd == "" {
            continue;
        } else if cmd == "type" {
            if BUILTIN.contains(&opts) {
                println!("{opts} is a shell builtin");
            } else {
                if let Some(path) = find_in_path(opts) {
                    println!("{opts} is {}", path.display())
                } else {
                    println!("{opts}: not found");
                }
            }
        } else if cmd == "echo" {
            println!("{opts}");
        } else {
            eprintln!("{cmd}: command not found");
        }
    }
}
