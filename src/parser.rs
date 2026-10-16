use crate::lexer::Token;
use AST::*;
enum AST {
    Input {
        linebreak: Linebreak,
        list: Option<List>,
        eof: Token,
    },
    List {},
    AndOr {},
    Pipeline {},
    Command {},
    Prefix {},
    Element {},
    Redirect {},
    FileOp {},
    DupOp {},
    Separator {},
    Linebreak,
}
