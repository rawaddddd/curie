use clap::Parser;
use lalrpop_util::lalrpop_mod;

lalrpop_mod!(pub grammar);

mod ast;
mod resolver;
mod instruction;
mod codegen;

/// MARIE script compiler
#[derive(Parser, Debug)]
struct Args {
    /// MARIE script file path
    path: String
}

fn main() {
    let args = Args::parse();
    let source_code = std::fs::read_to_string(args.path).expect("Error occurred while reading file.");

    let program_parser = grammar::ProgramParser::new();
    let mut ast = program_parser.parse(&source_code).unwrap();

    dbg!(&ast);

    resolver::Resolver::new().resolve(&mut ast);

    dbg!(&ast);

    let code_gen = codegen::CodeGen::new();
    let instructions = code_gen.generate_code(ast);
    println!("{}", instructions.iter().map(|i| format!("{}", i)).collect::<Vec<String>>().join("\n"));
}
