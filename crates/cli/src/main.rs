extern crate clap;
extern crate colored;
extern crate compiler;
extern crate config_loader;
extern crate emulator;
extern crate assembler;
extern crate filesystem_builder;


use clap::builder::styling::AnsiColor;
use clap::builder::Styles;
use clap::{Args, Parser, Subcommand};
use colored::Colorize;
use crossterm::style::Stylize;

const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Yellow.on_default().bold())
    .usage(AnsiColor::Yellow.on_default().bold())
    .literal(AnsiColor::Green.on_default().bold())
    .placeholder(AnsiColor::Cyan.on_default())
    .error(AnsiColor::Red.on_default().bold())
    .valid(AnsiColor::Green.on_default())
    .invalid(AnsiColor::Yellow.on_default());

#[derive(Parser, Debug)]
#[command(version, about, long_about = None, styles = STYLES)]
struct Cli {
    #[clap(short, long)]
    elapsed: bool,

    #[command(subcommand)]
    command: Commands,
}



#[derive(Args, Debug)]
struct AssembleArgs {
    input_path: String,
    output_path: Option<String>,

    #[arg(long, default_value_t = 0)]
    base_address: usize,
}


#[derive(Args, Debug)]
struct CompileArgs {
    input_path: String,
    output_path: Option<String>,

    #[arg(long, value_enum, value_delimiter = ',')]
    dump: Vec<compiler::pipeline::DumpKind>,
}


#[derive(Args, Debug)]
struct BuildArgs;


#[derive(Args, Debug)]
struct EmuArgs {
    ram_path: Option<String>,
    rom_path: Option<String>,
}


#[derive(Args, Debug)]
struct RunArgs {
    #[arg(long)]
    auto_run: bool,
}



#[derive(Subcommand, Debug)]
enum Commands {
    Asm(AssembleArgs),
    Compile(CompileArgs),
    Build(BuildArgs),
    Emu(EmuArgs),
    Run(RunArgs),
}


fn main() -> std::process::ExitCode {

    let args = Cli::parse();

    let start_time = std::time::Instant::now();

    let result = match args.command {
        Commands::Asm(args) => { assemble(&args) },
        Commands::Compile(args) => { compile(&args) },
        Commands::Build(_args) => { build() },
        Commands::Emu(args) => { emulate(&args) },
        Commands::Run(args) => { run(&args) },
    };

    if args.elapsed {
        println!("{}", format!("Execution time: {:.3}s", start_time.elapsed().as_secs_f64()).yellow().bold());
    }

    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", Colorize::red(format!("error: {}", e).as_str()));
            std::process::ExitCode::FAILURE
        }
    }
}


fn compile(args: &CompileArgs) -> Result<(), String> {
    compiler::pipeline::compile_file(args.input_path.clone(), args.output_path.clone(), args.dump.clone())
}

fn assemble(args: &AssembleArgs) -> Result<(), String> {
    assembler::assemble_file(args.input_path.clone(), args.output_path.clone(), args.base_address)
}

fn build() -> Result<(), String> {
     filesystem_builder::build()
}

fn emulate(args: &EmuArgs) -> Result<(), String> {
    emulator::run_emulator(args.ram_path.clone(), args.rom_path.clone(), false)
}

fn run(args: &RunArgs) -> Result<(), String> {
    filesystem_builder::build()?;

    let Some(project_root) = config_loader::find_project_root() else {
        return Err("Failed to find project root".to_string());
    };
    let Some(config) = config_loader::load_config() else {
        return Err("Failed to load config".to_string());
    };

    let ram_path = project_root.join(config.paths.build.join("bootloader.bin"));
    let rom_path = project_root.join(config.paths.build.join("fs.bin"));

    // build the bootloader
    let output = std::process::Command::new("python3")
        .arg("-m")
        .arg("nex.cli")
        .arg("asm")
        .arg(project_root.join("os/bootloader.nesm"))
        .arg(&ram_path)
        .stdout(std::process::Stdio::piped())
        .spawn().unwrap();

    let output = output.wait_with_output().unwrap();
    if !output.status.success() {
        let output = String::from_utf8(output.stdout).unwrap();
        return Err(format!("Bootloader compilation failed:\n{}", output));
    }

    emulator::run_emulator(Some(ram_path.to_string_lossy().to_string()), Some(rom_path.to_string_lossy().to_string()), args.auto_run)
}