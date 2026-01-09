use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

use excel_printer_rs::generate::{generate_xlsx_file_from_config_file, generate_xlsx_files_from_config_dir};

#[derive(Parser, Debug)]
#[command(name = "excel-printer-rs")]
struct Args {
    #[arg(long, default_value = "config.json")]
    config: String,

    #[arg(long, default_value = "output.xlsx")]
    out: String,

    #[arg(long = "config-dir")]
    config_dir: Option<String>,

    #[arg(long = "out-dir", default_value = "out")]
    out_dir: String,
}

fn main() -> Result<()> {
    let args = Args::parse();

    if let Some(dir) = args.config_dir {
        let config_dir = PathBuf::from(dir);
        let out_dir = PathBuf::from(args.out_dir);
        let results = generate_xlsx_files_from_config_dir(&config_dir, &out_dir)?;
        if results.is_empty() {
            println!("No JSON config files found.");
            return Ok(());
        }
        for (config_path, out_path) in results {
            println!("Generated: {} (from {})", out_path.display(), config_path.display());
        }
        return Ok(());
    }

    let config_path = PathBuf::from(args.config);
    let out_path = PathBuf::from(args.out);
    let out_path = generate_xlsx_file_from_config_file(&config_path, &out_path)?;
    println!("Generated: {}", out_path.display());
    Ok(())
}
