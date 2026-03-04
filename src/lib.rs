use std::io;
use std::io::Write;
use ctor::ctor;

#[ctor]
fn entry() {
    println!("Injected!");
    io::stdout().flush();
}
