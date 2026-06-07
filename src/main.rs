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

        let cmd = input_buff.trim();
        if cmd == "exit" {
            break;
        }
        eprintln!("{cmd}: command not found");
    }
}
