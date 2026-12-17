use std::fs;
use std::path::Path;
extern crate config_loader;

pub fn assemble_file(input: String, output: Option<String>, base_address: usize) -> Result<(), String> {
    let input = Path::new(&input);
    let output_path = match output {
        Some(p) => Path::new(&p).to_path_buf(),
        None => {
            let config = config_loader::load_config().expect("Could not load config file");

            config.paths.build.to_path_buf().join(input.file_name().unwrap()).with_extension("bin").to_path_buf()
        },
    }.to_path_buf();

    let result = assemble_input(&fs::read_to_string(input).unwrap(), base_address);

    let output = match result {
        Err(e) => return Err(e),
        Ok(output) => output,
    };

    fs::write(output_path, output).expect("Failed to write to file");

    Ok(())
}

pub fn assemble_input(input: &str, base_address: usize) -> Result<Box<[u8]>, String> {
    fs::write("/tmp/tmp_nex.nesm", input).expect("Failed to write to file");

    let output = std::process::Command::new("python3")
        .arg("-m")
        .arg("nex.cli")
        .arg("asm")
        .arg("/tmp/tmp_nex.nesm")
        .arg("/tmp/tmp_nex.bin")
        .arg(format!("{}", base_address))
        .stdout(std::process::Stdio::piped())
        .spawn().unwrap();

    let output = output.wait_with_output().unwrap();
    if !output.status.success() {
        let output = String::from_utf8(output.stdout).unwrap();
        return Err(format!("Assembly failed:\n{}", output));
    }

    Ok(fs::read("/tmp/tmp_nex.bin").expect("Failed to read file").into_boxed_slice())
}

