use std::env;
use std::mem;

#[derive(Copy, Clone, PartialEq)]
pub enum TokenState {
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
use TokenState::*;

// TODO: handle lexing new tokens like Linebreak and EOF
#[derive(Debug)]
pub enum Token {
    /// just a name
    Word(String),
    /// zero or more newlines
    Linebreak,
    /// end of the command
    EOF,
    /// the io number in redirects, like 1 in 1>
    IoNumber(i32),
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

#[derive(Debug)]
pub struct Lexer {
    pub tokens: Vec<Token>,
}

impl Lexer {
    fn new() -> Self {
        Lexer { tokens: vec![] }
    }
    /// wraps the input string into an Identifier token
    fn identifier(&mut self, token: &mut String) {
        let token_str = mem::replace(token, String::new());
        self.tokens.push(Token::Word(token_str));
    }

    /// record a Linebreak token for untrimmed newlines
    fn linebreak(&mut self) {
        self.tokens.push(Token::Linebreak);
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

pub fn lex<'a>(input_fmt: &str) -> std::io::Result<Lexer> {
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
    let mut chars = input_fmt.chars().peekable();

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
                        println!("found backslash in Normal");
                        state.current = Escape;
                        state.prev = Normal;
                    }
                    Some('~') if !state.is_home_expanded => state.current = HomeCheck,
                    Some(c) if c.is_ascii_whitespace() => {
                        println!("found whitespace in Normal");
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
                        println!("complete a word in Normal");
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
                Some('\n') => {
                    println!("found newline");
                    if word.len() > 0 {
                        lexer.identifier(&mut word);
                    }
                    lexer.linebreak();
                }
                Some(c) => {
                    println!("entered Escape and matched regular char {c}");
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
    Ok(lexer)
}
