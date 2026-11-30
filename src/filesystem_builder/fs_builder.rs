// This program will take some number of input files and create a binary file with the binaries and a file table

// It has 3 sections
// KERNEL
// Always stored at 0x00


// File table
// Always stored at 0x10000
// File count at 0x10000
// Actual headers at 0x10004
const FILE_TABLE_ADDRESS: usize = 0x10000;
// Each file header will be formatted as:
/*
    0x00-17: file name          24 bytes
    0x18-1B: file size          4 bytes
    0x1C-1F: binary address     4 bytes
    very little data for now, if I need more data per header, just expand this
*/
const FILE_NAME_SIZE: usize = 24;
const FILE_SIZE_SIZE: usize = 4;
const FILE_BIN_ADDR_SIZE: usize = 4;
const FILE_HEADER_SIZE: usize = FILE_NAME_SIZE + FILE_SIZE_SIZE + FILE_BIN_ADDR_SIZE;



pub struct FileSystemBuilder {

}



impl FileSystemBuilder {
    pub fn new() -> Self {
        Self {

        }
    }

    pub fn build(&mut self) -> Result<(), String> {
        let Some(config) = crate::config_loader::load_config() else {
            return Err(
                "Failed to load config".to_string()
            );
        };

        let mut binary = Vec::new();

        let kernel_binary = self.get_file_binary(&config.kernel.path.as_path(), true)?;
        if kernel_binary.len() > FILE_TABLE_ADDRESS {
            return Err("Kernel binary is too large, no space for file headers".to_string());
        }

        binary.extend_from_slice(kernel_binary.as_slice());
        binary.resize(FILE_TABLE_ADDRESS, 0);


        let mut address_insertions = Vec::new();

        for (i, (name, path)) in config.programs.iter().chain(config.files.iter()).enumerate() {
            let file_binary = self.get_file_binary(path, i < config.programs.len())?;

            let pre_size = binary.len();
            if name.as_bytes().len() > FILE_NAME_SIZE {
                return Err(format!("File name is too long, max 24 characters: {}", name));
            }

            binary.extend_from_slice(name.as_bytes());
            binary.resize(pre_size + FILE_NAME_SIZE, 0);

            binary.extend_from_slice((file_binary.len() as u32).to_le_bytes().as_slice());
            binary.resize(pre_size + FILE_HEADER_SIZE, 0);

            address_insertions.push((pre_size + FILE_NAME_SIZE + FILE_SIZE_SIZE, file_binary));
        }


        for (address_insertion, file_bin) in address_insertions {
            let addr = &(binary.len() as u32).to_le_bytes();
            binary[address_insertion..address_insertion + FILE_BIN_ADDR_SIZE].copy_from_slice(addr);

            binary.extend_from_slice(file_bin.as_slice());
        }


        for (name, path) in config.programs.iter().chain(config.files.iter()) {
            println!("{} {}", name, path.display());
        }

        let Some(project_root) = crate::config_loader::find_project_root() else {
            return Err("Failed to find project root".to_string());
        };

        std::fs::write(project_root.join(config.paths.build.join("fs.bin")), binary).unwrap();

        Ok(())
    }

    fn get_file_binary(&self, path: &std::path::Path, is_program: bool) -> Result<Vec<u8>, String> {
        let Some(extension) = path.extension() else {
            return Err("File has no extension".to_string());
        };
        if !path.is_file() {
            return Err(format!("Path is not a file: {}", path.display()));
        };

        if !is_program {
            return Ok(std::fs::read(path).unwrap());
        }

        if extension == "bin" {
            return Ok(std::fs::read(path).unwrap());
        } else if extension == "nex" {
            let Ok(()) = crate::compiler::pipeline::compile_file(path.to_string_lossy().to_string(), Some("/tmp/fs_temp.bin".to_string()), Vec::new()) else {
                return Err(format!("Failed to compile file: {}", path.display()));
            };

            return Ok(std::fs::read("/tmp/fs_temp.bin").unwrap());
        };

        Err(format!("File extension is not bin, auto compilation not supported yet: {}", path.display()))
    }
}