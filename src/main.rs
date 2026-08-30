use is_executable::is_executable;
use std::fs::File;
#[allow(unused_imports)]
use std::io::{self, Write};
use std::mem;
use std::path::Path;
use std::process::Command;
use std::{env, path::PathBuf};

use TokenState::*;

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

// TODO: I don't like this, because I'd have to add every new command here and also handle it
// separately when parsing inputs.
// Perhaps using some sort of hashmap would make sense, mapping commands to return a function
// which can be later called with the command's arguments as input.
const BUILTIN: &[&str] = &["", "echo", "exit", "type", "pwd", "cd"];

fn main() {
    let mut cwd = env::current_dir().expect("cannot get cwd");
    loop {
        print!("$ ");
        io::stdout().flush().unwrap();

        let mut input_buff = String::new();
        io::stdin()
            .read_line(&mut input_buff)
            .expect("failed to read stdin");

        let trimmed_input = input_buff.trim();

        let lexer = lex(trimmed_input);
        // println!("tokens: {lexer:?}");

        let mut parser = Parser::parse(lexer);
        // let op = parser.op;
        // let args = parser.args.clone();
        // println!("Parse: {{");
        // println!("  cmd: {}", parser.cmd);
        // println!("  args: {args:?}",);
        // println!("  op: {op:?}");
        // println!("  is_cmd_parsed: {}", parser.is_cmd_parsed);
        // println!("  is_op_parsed: {}", parser.is_op_parsed);
        // println!("  is_op_filetrunc: {}", parser.is_op_filetrunc);
        // println!("  is_op_fileappend: {}", parser.is_op_fileappend);
        // println!("}}");

        let cmd = &parser.cmd;
        let opts = &parser.args;

        match get_cmd_type(&cmd) {
            CmdType::Builtin => {
                if cmd == "exit" {
                    break;
                } else if cmd == "" {
                    continue;
                } else if cmd == "echo" {
                    let proc_opts = opts.join(" ");
                    parser.write_stdout(&format!("{proc_opts}"));
                } else if cmd == "pwd" {
                    parser.write_stdout(&format!("{}", cwd.display()));
                } else if cmd == "cd" {
                    let proc_opts = opts.join(" ");
                    if env::set_current_dir(&proc_opts).is_err() {
                        parser
                            .write_stderr(&format!("cd: {}: No such file or directory", proc_opts));
                    } else {
                        cwd = env::current_dir().expect("failed to get cwd in the cd cmd");
                    }
                } else if cmd == "type" {
                    let proc_opts = opts.join(" ");
                    let cmd_type = get_cmd_type(&proc_opts);
                    match cmd_type {
                        CmdType::Builtin => {
                            parser.write_stdout(&format!("{proc_opts} is a shell builtin"));
                        }
                        CmdType::Executable => {
                            // we know this is in PATH and executable so won't panic
                            let path = find_in_path(&proc_opts).unwrap();
                            parser.write_stdout(&format!("{proc_opts} is {}", path.display()));
                        }
                        CmdType::Unknown => {
                            parser.write_stdout(&format!("{proc_opts}: not found"));
                        }
                    }
                }
            }
            CmdType::Unknown => {
                parser.write_stderr(&format!("{cmd}: command not found"));
            }
            CmdType::Executable => {
                let output = Command::new(cmd)
                    .args(opts)
                    .output()
                    .expect("failed to run executable cmd");
                parser
                    .stdout
                    .write_all(&output.stdout)
                    .expect("failed to write Command output into to stdout");
                parser
                    .stderr
                    .write_all(&output.stderr)
                    .expect("failed to write Command output into to stdout");
                // parser
                //     .stdout
                //     .write_all(b"\n")
                //     .expect("failed to add newline to Command output");
            }
        }
    }
}

#[derive(Copy, Clone, PartialEq)]
enum TokenState {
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
    /// a digit is found at the start of the string or after whitespace, potentially the start of an
    /// operator like 1>
    Digit,
    /// tokenizing > or >>
    RedirectOut,
    /// tokenizing < or <<
    RedirectIn,
}

#[derive(Debug)]
enum Token {
    /// just a name
    Identifier(String),
    /// > or 1> operator
    RedirectStdout,
    /// >> or 1>> operator
    AppendStdout,
    /// 2> operator
    RedirectStderr,
    /// 2>> operator
    AppendStderr,
    /// just a default value for when there is no operator
    Nop,
}

// TODO: implement the parser, something that can take the populated
// lexer and identify command, operators, and operands etc, with execution in mind

struct Parser {
    cmd: String,
    args: Vec<String>,
    op: Token,
    /// the operand of Self::op
    stdout: Box<dyn Write>,
    stderr: Box<dyn Write>,
    is_cmd_parsed: bool,
    /// indicate the previous token was an operator,
    /// should work nice so long as operators take one operand
    is_op_parsed: bool,
    is_src_stdout: bool,
    is_src_stderr: bool,
    // does the operator overwrite a target file
    is_op_filetrunc: bool,
    // does the operator append to an existing file
    is_op_fileappend: bool,
}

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
            is_src_stdout: true,
            is_src_stderr: false,
            is_op_filetrunc: false,
            is_op_fileappend: false,
        };
        for token in lexer.tokens {
            match token {
                Token::Identifier(val) => {
                    if parser.is_op_parsed {
                        if parser.is_op_filetrunc {
                            if parser.is_src_stdout {
                                parser.stdout = Box::new(
                                    File::create(&val).ok().expect("failed to create file"),
                                );
                            } else if parser.is_src_stderr {
                                parser.stderr = Box::new(
                                    File::create(&val).ok().expect("failed to create file"),
                                );
                            }
                        } else if parser.is_op_fileappend {
                            if parser.is_src_stdout {
                                parser.stdout = Box::new(
                                    File::options()
                                        .append(true)
                                        .create(true)
                                        .open(&val)
                                        .ok()
                                        .expect("failed to open file with append option "),
                                );
                            } else if parser.is_src_stderr {
                                parser.stderr = Box::new(
                                    File::options()
                                        .append(true)
                                        .create(true)
                                        .open(&val)
                                        .ok()
                                        .expect("failed to open file with append option "),
                                );
                            }
                        }
                        parser.is_op_parsed = false;
                    } else if !parser.is_cmd_parsed {
                        parser.cmd = val.to_string();
                        parser.is_cmd_parsed = true;
                    } else {
                        parser.args.push(val.to_string());
                    }
                }
                Token::RedirectStdout => {
                    parser.is_op_parsed = true;
                    parser.is_op_filetrunc = true;
                    parser.is_src_stdout = true;
                    parser.is_src_stderr = false;
                    parser.op = Token::RedirectStdout;
                }
                Token::AppendStdout => {
                    parser.is_op_parsed = true;
                    parser.is_op_fileappend = true;
                    parser.is_src_stdout = true;
                    parser.is_src_stderr = false;
                    parser.op = Token::AppendStdout;
                }
                Token::RedirectStderr => {
                    parser.is_op_parsed = true;
                    parser.is_op_filetrunc = true;
                    parser.is_src_stdout = false;
                    parser.is_src_stderr = true;
                    parser.op = Token::RedirectStderr;
                }
                Token::AppendStderr => {
                    parser.is_op_parsed = true;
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

    fn write_stdout(&mut self, payload: &str) {
        // TODO: should return a Result<> sometime later
        writeln!(self.stdout, "{}", payload).expect("failed to write payload into parser.stdout");
    }
    fn write_stderr(&mut self, payload: &str) {
        writeln!(self.stderr, "{}", payload).expect("failed to write payload into parser.stderr");
    }
}

#[derive(Debug)]
struct Lexer {
    tokens: Vec<Token>,
}

impl Lexer {
    fn new() -> Self {
        Lexer { tokens: vec![] }
    }
    /// wraps the input string into an Identifier token
    fn identifier(&mut self, token: &mut String) {
        let token_str = mem::replace(token, String::new());
        self.tokens.push(Token::Identifier(token_str));
    }

    fn redirect_stdout(&mut self) {
        self.tokens.push(Token::RedirectStdout);
    }

    fn append_stdout(&mut self) {
        self.tokens.push(Token::AppendStdout);
    }

    fn redirect_stderr(&mut self) {
        self.tokens.push(Token::RedirectStderr);
    }

    fn append_stderr(&mut self) {
        self.tokens.push(Token::AppendStderr);
    }
}

struct State {
    current: TokenState,
    prev: TokenState,
    /// flag to prevent expanding ~ twice in the same token
    is_home_expanded: bool,
    /// the first char in the string
    is_first_char: bool,
    /// the operator detected recently, used in states where this is relevent
    operator: char,
    /// the so far collected operator digits, used to support something like 30>
    /// in the future, as of now only 1> and 2> are supported
    digits: u32,
}

// TODO: figure out the proper return type
fn lex<'a>(trimmed_input: &'a str) -> Lexer {
    let mut state = State {
        current: Normal,
        prev: Normal,
        is_home_expanded: false,
        is_first_char: true,
        // stores last operator seen, used for tokenizing things like >>
        operator: '\\',
        digits: 0,
    };

    let mut word = String::new();
    let mut lexer = Lexer::new();
    let mut chars = trimmed_input.chars();

    // TODO: look into abstracting the common behaviour in these states,
    // to make it easier to then add or adjust the behaviour
    loop {
        match state.current {
            Normal => {
                // TODO: match digit at start of string to support commands that start with the
                // operator since that is supported in bash
                match chars.next() {
                    Some('\'') => {
                        state.current = SingleQuote;
                        state.prev = Normal;
                    }
                    Some('"') => {
                        state.current = DoubleQuote;
                        state.prev = Normal;
                    }
                    Some('\\') => {
                        state.current = Escape;
                        state.prev = Normal;
                    }
                    Some('~') if !state.is_home_expanded => state.current = HomeCheck,
                    Some(c) if c.is_ascii_whitespace() => {
                        if word.len() > 0 {
                            lexer.identifier(&mut word);
                        }
                        state.current = WhiteSpace
                    }
                    Some(c @ '>') => {
                        if !state.is_first_char {
                            lexer.identifier(&mut word);
                        }
                        word.push(c);
                        state.current = RedirectOut;
                    }
                    Some(c @ '<') => {
                        if !state.is_first_char {
                            lexer.identifier(&mut word);
                        }
                        word.push(c);
                        state.current = RedirectIn;
                    }
                    Some(c) => word.push(c),
                    None => {
                        lexer.identifier(&mut word);
                        break;
                    }
                }
                state.is_first_char = false;
            }
            WhiteSpace => match chars.next() {
                Some('\'') => {
                    state.current = SingleQuote;
                    state.prev = Normal;
                }
                Some('"') => {
                    state.current = DoubleQuote;
                    state.prev = Normal;
                }
                Some('\\') => {
                    state.current = Escape;
                    state.prev = Normal;
                }
                Some('~') => state.current = HomeCheck,
                // TODO: everything upto this point can be identical Normal
                Some(digit) if digit.is_numeric() => {
                    word.push(digit);
                    state.digits = digit.to_digit(10).unwrap_or(1);
                    state.current = Digit;
                }
                Some(op @ '>') => {
                    word.push(op);
                    state.operator = op;
                    state.current = RedirectOut;
                }
                Some(op @ '<') => {
                    word.push(op);
                    state.operator = op;
                    state.current = RedirectIn;
                }
                Some(c) if !c.is_ascii_whitespace() => {
                    word.push(c);
                    state.current = Normal;
                }
                Some(_) => {
                    // do nothing for more whitespace chars
                }
                None => {
                    // shouldn't really happen since the input is trimmed
                    // state.current = Normal;
                    break;
                }
            },
            Digit => match chars.next() {
                Some(c) if c.is_ascii_whitespace() => {
                    lexer.identifier(&mut word);
                    state.digits = 0;
                    state.current = WhiteSpace;
                }
                Some(digit) if digit.is_numeric() => {
                    word.push(digit);
                    state.digits = 0;
                    state.current = Digit;
                }
                Some(c @ '>') => {
                    word.push(c);
                    state.operator = c;
                    state.current = RedirectOut;
                }
                Some(c @ '<') => {
                    word.push(c);
                    state.operator = c;
                    state.current = RedirectIn;
                }
                Some(c) => {
                    word.push(c);
                    state.digits = 0;
                    state.current = Normal;
                }
                None => {
                    lexer.identifier(&mut word);
                    break;
                }
            },
            RedirectOut => match chars.next() {
                Some('>') => {
                    word = String::new();
                    if state.digits == 2 {
                        lexer.append_stderr();
                    } else {
                        // for now 1 or any digit other than 2 will mean stdout
                        lexer.append_stdout();
                    }
                    state.digits = 0;
                    state.current = Normal;
                }
                Some(c) => {
                    word = String::new();
                    if state.digits == 2 {
                        lexer.redirect_stderr();
                    } else {
                        // for now 1 or any digit other than 2 will mean stdout
                        lexer.redirect_stdout();
                    }
                    state.digits = 0;
                    if c.is_ascii_whitespace() {
                        state.current = WhiteSpace;
                    } else {
                        state.current = Normal
                    }
                }
                None => {
                    // NOTE: this is technically an error, the command can't end with an operator
                    lexer.identifier(&mut word);
                    break;
                }
            },
            RedirectIn => match chars.next() {
                // treat it like a regular identifier till I figure out how to handle redirecting
                // stdin
                Some(c @ '<') => {
                    word.push(c);
                    lexer.identifier(&mut word);
                }
                Some(c) if c.is_ascii_whitespace() => {
                    lexer.identifier(&mut word);
                    state.current = WhiteSpace;
                }
                Some(c) => {
                    lexer.identifier(&mut word);
                    word.push(c);
                    state.current = Normal;
                }
                None => {
                    // NOTE: this is technically an error, the command can't end with an operator
                    lexer.identifier(&mut word);
                    break;
                }
            },
            SingleQuote => match chars.next() {
                Some('\'') => state.current = state.prev,
                Some(c) => word.push(c),
                None => {
                    // TODO: handle this error, non matched quotes
                    // for now just adding the missing quote
                    word.push('\'');
                    lexer.identifier(&mut word);
                    break;
                }
            },
            DoubleQuote => match chars.next() {
                Some('"') => state.current = state.prev,
                Some('\\') => {
                    state.current = EscapeDoubleQuote;
                }
                Some(c) => word.push(c),
                None => {
                    // TODO: handle this error, non matched quotes
                    // for now just adding the missing quote
                    word.push('"');
                    lexer.identifier(&mut word);
                    break;
                }
            },
            Escape => match chars.next() {
                Some(c) => {
                    word.push(c);
                    state.current = state.prev;
                }
                None => break,
            },
            EscapeDoubleQuote => match chars.next() {
                Some(c) => {
                    word.push(c);
                    // TODO: can add a separate flag instead of a standalone state
                    state.current = DoubleQuote;
                }
                None => break,
            },
            HomeCheck => match chars.next() {
                Some('/') => {
                    // expand $HOME then go to Normal after setting state.is_home_expanded
                    let home = env::home_dir()
                        .expect("failed to get homedir")
                        .to_string_lossy()
                        .into_owned();
                    word.push_str(&format!("{home}/"));
                    state.current = Normal;
                    state.is_home_expanded = true;
                }
                Some(c) if c.is_ascii_whitespace() => {
                    // expand $HOME then go to Normal
                    let home = env::home_dir()
                        .expect("failed to get homedir")
                        .to_string_lossy()
                        .into_owned();
                    word.push_str(&home);
                    state.current = Normal;
                }
                Some(c) => {
                    // push ~ without expanding, then push the char that followed
                    word.push('~');
                    word.push(c);
                    state.current = Normal;
                }
                None => {
                    let home = env::home_dir()
                        .expect("failed to get homedir")
                        .to_string_lossy()
                        .into_owned();
                    word.push_str(&home);
                    lexer.identifier(&mut word);
                    // state.current = Normal;
                    break;
                }
            },
        }
    }
    lexer
}
