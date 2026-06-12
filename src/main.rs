use is_executable::is_executable;
#[allow(unused_imports)]
use std::io::{self, Write};
use std::process::Command;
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

fn get_cmd_type(cmd: &str) -> CmdType {
    if BUILTIN.contains(&cmd) {
        CmdType::Builtin
    } else {
        if let Some(_) = find_in_path(cmd) {
            CmdType::Executable
        } else {
            CmdType::Unknown
        }
    }
}

enum CmdType {
    Builtin,
    Executable,
    Unknown,
}

const BUILTIN: &[&str] = &["", "echo", "exit", "type", "pwd", "cd"];

fn main() {
    // TODO: I don't like this, because I'd have to add every new command here and also handle it
    // separately when parsing inputs.
    // Perhaps using some sort of hashmap would make sense, mapping commands to return a function
    // which can be later called with the command's arguments as input.
    let mut cwd = env::current_dir().expect("cannot get cwd");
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

        match get_cmd_type(cmd) {
            CmdType::Builtin => {
                if cmd == "exit" {
                    break;
                } else if cmd == "" {
                    continue;
                } else if cmd == "echo" {
                    println!("{opts}");
                } else if cmd == "pwd" {
                    println!("{}", cwd.display());
                } else if cmd == "cd" {
                    // get the first argument that doesn't start with -, and if it is ~ or starts
                    // with ~ then replace the ~ with $HOME, else return the arg as a PathBuf
                    let target_path = opts.split(" ").find(|opt| !opt.starts_with("-")).map_or(
                        PathBuf::new(),
                        |path| {
                            if path.len() > 2 && path.starts_with("~/") {
                                env::home_dir()
                                    .expect("failed to get homedir")
                                    .join(&path[2..])
                            } else if path == "~" || path == "~/" {
                                env::home_dir().expect("failed to get homedir")
                            } else {
                                PathBuf::from(path)
                            }
                        },
                    );
                    if env::set_current_dir(&target_path).is_err() {
                        eprintln!("cd: {}: No such file or directory", target_path.display());
                    } else {
                        cwd = env::current_dir().expect("failed to get cwd in the cd cmd");
                    }
                } else if cmd == "type" {
                    let cmd_type = get_cmd_type(opts);
                    match cmd_type {
                        CmdType::Builtin => {
                            println!("{opts} is a shell builtin");
                        }
                        CmdType::Executable => {
                            // we know this is in PATH and executable so won't panic
                            let path = find_in_path(opts).unwrap();
                            println!("{opts} is {}", path.display())
                        }
                        CmdType::Unknown => {
                            println!("{opts}: not found");
                        }
                    }
                }
            }
            CmdType::Unknown => {
                eprintln!("{cmd}: command not found");
            }
            CmdType::Executable => {
                Command::new(cmd)
                    .args(opts.split(" "))
                    .status()
                    .expect("failed to run executable cmd");
            }
        }
    }
}
