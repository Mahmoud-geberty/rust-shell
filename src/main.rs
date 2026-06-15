use is_executable::is_executable;
#[allow(unused_imports)]
use std::io::{self, Write};
use std::mem;
use std::process::Command;
use std::{env, path::PathBuf};

use ParseState::*;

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

#[derive(Copy, Clone, PartialEq)]
enum ParseState {
    /// regular characters
    Normal,
    /// whitespace character detected
    WhiteSpace,
    /// characteres within single quotes
    SingleQuote,
    /// characters within double quotes
    DoubleQuote,
    /// character following the escape sequence
    Escape,
    /// Escape within double quotes
    EscapeDoubleQuote,
    /// after a ~ is seen, if / or whitespace follows then expand $HOME
    HomeCheck,
    /// $HOME was expanded but no whitespace seen yet
    HomePath,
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

        // TODO: parse the args a bit more to handle quotes and symbols etc, later it becomes its
        // own fn or smt
        let mut state = Normal;
        let mut prev_state = Normal;
        let mut word = String::new();
        let mut words: Vec<String> = vec![];
        let mut chars = trimmed_input.chars();

        loop {
            match state {
                Normal => match chars.next() {
                    Some('\'') => {
                        state = SingleQuote;
                        prev_state = Normal;
                    }
                    Some('"') => {
                        state = DoubleQuote;
                    }
                    Some('\\') => {
                        state = Escape;
                    }
                    Some('~') => state = HomeCheck,
                    Some(c) if c.is_ascii_whitespace() => {
                        words.push(mem::replace(&mut word, String::new()));
                        state = WhiteSpace
                    }
                    Some(c) => word.push(c),
                    None => {
                        words.push(mem::replace(&mut word, String::new()));
                        break;
                    }
                },
                WhiteSpace => match chars.next() {
                    Some('\'') => {
                        state = SingleQuote;
                        prev_state = Normal;
                    }
                    Some('"') => {
                        state = DoubleQuote;
                        prev_state = Normal;
                    }
                    Some('\\') => {
                        state = Escape;
                        prev_state = Normal;
                    }
                    Some('~') => state = HomeCheck,
                    Some(c) if !c.is_ascii_whitespace() => {
                        word.push(c);
                        state = Normal;
                    }
                    Some(_) => {
                        // do nothing for more whitespace chars
                    }
                    None => {
                        // shouldn't really happen since the input is trimmed
                        // state = Normal;
                        break;
                    }
                },
                SingleQuote => match chars.next() {
                    Some('\'') => state = prev_state,
                    Some(c) => word.push(c),
                    None => {
                        // TODO: handle this error, non matched quotes
                        // for now just adding the missing quote
                        word.push('\'');
                        words.push(mem::replace(&mut word, String::new()));
                        break;
                    }
                },
                DoubleQuote => match chars.next() {
                    Some('"') => state = prev_state,
                    Some('\\') => {
                        state = EscapeDoubleQuote;
                    }
                    Some(c) => word.push(c),
                    None => {
                        // TODO: handle this error, non matched quotes
                        // for now just adding the missing quote
                        word.push('"');
                        words.push(mem::replace(&mut word, String::new()));
                        break;
                    }
                },
                Escape => match chars.next() {
                    Some(c) => {
                        word.push(c);
                        state = prev_state;
                    }
                    None => break,
                },
                EscapeDoubleQuote => match chars.next() {
                    Some(c) => {
                        word.push(c);
                        state = DoubleQuote;
                    }
                    None => break,
                },
                HomeCheck => match chars.next() {
                    Some('/') => {
                        // expand $HOME then go to HomePath
                        let home = env::home_dir()
                            .expect("failed to get homedir")
                            .to_string_lossy()
                            .into_owned();
                        word.push_str(&format!("{home}/"));
                        state = HomePath;
                    }
                    Some(c) if c.is_ascii_whitespace() => {
                        // expand $HOME then go to Normal
                        let home = env::home_dir()
                            .expect("failed to get homedir")
                            .to_string_lossy()
                            .into_owned();
                        word.push_str(&home);
                        state = Normal;
                    }
                    Some(c) => {
                        // push ~ without expanding, then push the char that followed
                        word.push('~');
                        word.push(c);
                        state = Normal;
                    }
                    None => {
                        let home = env::home_dir()
                            .expect("failed to get homedir")
                            .to_string_lossy()
                            .into_owned();
                        word.push_str(&home);
                        words.push(mem::replace(&mut word, String::new()));
                        // state = Normal;
                        break;
                    }
                },
                HomePath => match chars.next() {
                    // same as Normal, except we ignore ~
                    Some('\'') => {
                        state = SingleQuote;
                        prev_state = HomePath;
                    }
                    Some('"') => {
                        state = DoubleQuote;
                        prev_state = HomePath;
                    }
                    Some('\\') => {
                        state = Escape;
                        prev_state = HomePath;
                    }
                    Some(c) if c.is_ascii_whitespace() => {
                        words.push(mem::replace(&mut word, String::new()));
                        state = WhiteSpace
                    }
                    Some(c) => word.push(c),
                    None => {
                        words.push(mem::replace(&mut word, String::new()));
                        // state = Normal;
                        break;
                    }
                },
            }
        }

        let (cmd, opts): (&str, &[String]) = match words.as_slice() {
            [] => ("", &[]),
            [first] => (first.as_str(), &[]),
            [first, rest @ ..] => (first.as_str(), rest),
        };

        match get_cmd_type(cmd) {
            CmdType::Builtin => {
                if cmd == "exit" {
                    break;
                } else if cmd == "" {
                    continue;
                } else if cmd == "echo" {
                    let proc_opts = opts.join(" ");
                    println!("{proc_opts}");
                } else if cmd == "pwd" {
                    println!("{}", cwd.display());
                } else if cmd == "cd" {
                    let proc_opts = opts.join(" ");
                    if env::set_current_dir(&proc_opts).is_err() {
                        eprintln!("cd: {}: No such file or directory", proc_opts);
                    } else {
                        cwd = env::current_dir().expect("failed to get cwd in the cd cmd");
                    }
                } else if cmd == "type" {
                    let proc_opts = opts.join(" ");
                    let cmd_type = get_cmd_type(&proc_opts);
                    match cmd_type {
                        CmdType::Builtin => {
                            println!("{proc_opts} is a shell builtin");
                        }
                        CmdType::Executable => {
                            // we know this is in PATH and executable so won't panic
                            let path = find_in_path(&proc_opts).unwrap();
                            println!("{proc_opts} is {}", path.display())
                        }
                        CmdType::Unknown => {
                            println!("{proc_opts}: not found");
                        }
                    }
                }
            }
            CmdType::Unknown => {
                eprintln!("{cmd}: command not found");
            }
            CmdType::Executable => {
                Command::new(cmd)
                    .args(opts)
                    .status()
                    .expect("failed to run executable cmd");
            }
        }
    }
}
