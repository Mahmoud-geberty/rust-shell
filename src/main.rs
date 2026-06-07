#[allow(unused_imports)]
use std::io::{self, Write};

fn main() {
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
        } else if cmd == "echo" {
            println!("{opts}");
        } else {
            eprintln!("{cmd}: command not found");
        }
    }
}
