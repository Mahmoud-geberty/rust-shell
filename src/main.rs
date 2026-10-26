use is_executable::is_executable;
use std::fmt;
use std::fs::File;
#[allow(unused_imports)]
use std::io::{self, Write};
use std::process::Command;
use std::{env, path::PathBuf};

mod lexer;
// mod parser;
use lexer::*;

/// WARN: panics if the system has no PATH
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
        if let Some(path) = find_in_path(cmd) {
            CmdType::Executable(path)
        } else {
            CmdType::Unknown
        }
    }
}

enum CmdType {
    /// A builtin shell command implemented here
    Builtin,
    /// A system shell command registered in PATH, returned with the command's path
    Executable(PathBuf),
    /// unrecognized shell command
    Unknown,
}

// TODO: I don't like this, because I'd have to add every new command here and also handle it
// separately when parsing inputs.
// Perhaps using some sort of hashmap would make sense, mapping commands to return a function
// which can be later called with the command's arguments as input.
const BUILTIN: &[&str] = &["", "echo", "exit", "type", "pwd", "cd"];

fn main() -> std::io::Result<()> {
    let mut cwd = env::current_dir().expect("cannot get cwd");
    loop {
        print!("$ ");
        io::stdout().flush()?;

        let mut input_buff = String::new();
        // TODO: add a check here for incompleted commands like those terminated by a "separator" or
        // \ "escaped newline", if incomplete then prompt again before lexing, this way the lexer
        // doesn't need to own this stdin lock or the input buffer String object until it becomes
        // essentially immutable
        io::stdin().read_line(&mut input_buff)?;
        while input_buff.trim_end().ends_with(&['\\', '&', '|']) {
            print!("> ");
            io::stdout().flush()?;
            let trimmed_len = input_buff
                .trim_end_matches(|c: char| c.is_ascii_whitespace() || c == '\\')
                .len();
            input_buff.truncate(trimmed_len);
            input_buff.push(' ');
            io::stdin().read_line(&mut input_buff)?;
        }

        println!("final command: {input_buff}");
        let trimmed_input = input_buff.trim();

        let lexer = lexer::lex(&trimmed_input)?;
        println!("tokens: {lexer:?}");

        let mut parsed = Parser::parse(lexer);
        // dbg!("{parsed:#?}");

        let cmd = &parsed.cmd;
        let opts = &parsed.args;

        match get_cmd_type(&cmd) {
            CmdType::Builtin => {
                if cmd == "exit" {
                    break;
                } else if cmd == "" {
                    continue;
                } else if cmd == "echo" {
                    let proc_opts = opts.join(" ");
                    parsed.write_stdout(&format!("{proc_opts}"))?;
                } else if cmd == "pwd" {
                    parsed.write_stdout(&format!("{}", cwd.display()))?;
                } else if cmd == "cd" {
                    let proc_opts = opts.join(" ");
                    if env::set_current_dir(&proc_opts).is_err() {
                        parsed.write_stderr(&format!(
                            "cd: {}: No such file or directory",
                            proc_opts
                        ))?;
                    } else {
                        cwd = env::current_dir()?;
                    }
                } else if cmd == "type" {
                    let proc_opts = opts.join(" ");
                    let cmd_type = get_cmd_type(&proc_opts);
                    match cmd_type {
                        CmdType::Builtin => {
                            parsed.write_stdout(&format!("{proc_opts} is a shell builtin"))?;
                        }
                        CmdType::Executable(path) => {
                            // we know this is in PATH and executable so won't panic
                            parsed.write_stdout(&format!("{proc_opts} is {}", path.display()))?;
                        }
                        CmdType::Unknown => {
                            parsed.write_stdout(&format!("{proc_opts}: not found"))?;
                        }
                    }
                }
            }
            CmdType::Unknown => {
                parsed.write_stderr(&format!("{cmd}: command not found"))?;
            }
            CmdType::Executable(_) => {
                let output = Command::new(cmd).args(opts).output()?;
                parsed.stdout.write_all(&output.stdout)?;
                parsed.stderr.write_all(&output.stderr)?;
                // parser
                //     .stdout
                //     .write_all(b"\n")
                //     .expect("failed to add newline to Command output");
            }
        }
    }
    Ok(())
}

// tell rust the Write objects we use will implement Debug
pub trait DbgWrite: Write + fmt::Debug {}
impl<T: Write + fmt::Debug> DbgWrite for T {}

#[derive(Debug)]
struct Parser {
    cmd: String,
    args: Vec<String>,
    op: Token,
    /// the operand of Self::op
    stdout: Box<dyn DbgWrite>,
    stderr: Box<dyn DbgWrite>,
    is_cmd_parsed: bool,
    /// indicate the previous token was an operator,
    /// should work nice so long as operators take one operand
    is_op_parsed: bool,
    /// indicate the operation is an append or a redirect op
    is_op_file_io: bool,
    is_src_stdout: bool,
    is_src_stderr: bool,
    // does the operator overwrite a target file
    is_op_filetrunc: bool,
    // does the operator append to an existing file
    is_op_fileappend: bool,
}

// TODO: explore making a CMD type that encapsulates its own execution so that the if-else doesn't
// grow into a monolithic monstrosity
impl Parser {
    fn parse(lexer: Lexer) -> Parser {
        let mut parser = Parser {
            cmd: String::new(),
            args: vec![],
            op: Token::Nop,
            stdout: Box::new(io::stdout()),
            stderr: Box::new(io::stderr()),
            is_cmd_parsed: false,
            is_op_parsed: false,
            is_op_file_io: false,
            is_src_stdout: true,
            is_src_stderr: false,
            is_op_filetrunc: false,
            is_op_fileappend: false,
        };
        for token in lexer.tokens {
            match token {
                Token::Word(val) => {
                    if parser.is_op_file_io {
                        let file_op_src = if parser.is_src_stdout {
                            &mut parser.stdout
                        } else {
                            &mut parser.stderr
                        };

                        *file_op_src = Box::new(
                            File::options()
                                .write(true)
                                .append(parser.is_op_fileappend)
                                .create(true)
                                .open(&val)
                                .ok()
                                .expect("failed to create file"),
                        );
                        parser.is_op_file_io = false;
                    } else if !parser.is_cmd_parsed {
                        parser.cmd = val.to_string();
                        parser.is_cmd_parsed = true;
                    } else {
                        parser.args.push(val.to_string());
                    }
                }
                Token::RedirectStdout => {
                    parser.is_op_parsed = true;
                    parser.is_op_file_io = true;
                    parser.is_op_filetrunc = true;
                    parser.is_src_stdout = true;
                    parser.is_src_stderr = false;
                    parser.op = Token::RedirectStdout;
                }
                Token::AppendStdout => {
                    parser.is_op_parsed = true;
                    parser.is_op_file_io = true;
                    parser.is_op_fileappend = true;
                    parser.is_src_stdout = true;
                    parser.is_src_stderr = false;
                    parser.op = Token::AppendStdout;
                }
                Token::RedirectStderr => {
                    parser.is_op_parsed = true;
                    parser.is_op_file_io = true;
                    parser.is_op_filetrunc = true;
                    parser.is_src_stdout = false;
                    parser.is_src_stderr = true;
                    parser.op = Token::RedirectStderr;
                }
                Token::AppendStderr => {
                    parser.is_op_parsed = true;
                    parser.is_op_file_io = true;
                    parser.is_op_fileappend = true;
                    parser.is_src_stdout = false;
                    parser.is_src_stderr = true;
                    parser.op = Token::AppendStderr;
                }
                _ => unimplemented!(),
            }
        }
        parser
    }

    fn write_stdout(&mut self, payload: &str) -> io::Result<()> {
        writeln!(self.stdout, "{}", payload)?;
        Ok(())
    }
    fn write_stderr(&mut self, payload: &str) -> io::Result<()> {
        writeln!(self.stderr, "{}", payload)?;
        Ok(())
    }
}
