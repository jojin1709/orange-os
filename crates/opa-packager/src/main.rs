use std::path::PathBuf;

use clap::{Parser, Subcommand};
use opa_packager::{inspect_opa, install_opa, pack_opa};

#[derive(Debug, Parser)]
#[command(
    name = "opa",
    version,
    about = "Orange Package Archive (.opa) packager & installer"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Pack an app folder (manifest.toml, icon.png, bin/) into a .opa archive
    Pack {
        /// Source folder containing manifest.toml
        folder: PathBuf,
        /// Output .opa file path
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Inspect manifest.toml inside a .opa archive
    Inspect {
        /// Path to .opa file
        archive: PathBuf,
    },
    /// Install a .opa archive into the local OrangeOS app registry
    Install {
        /// Path to .opa file
        archive: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    let res = match cli.command {
        Commands::Pack { folder, output } => match pack_opa(&folder, &output) {
            Ok(m) => {
                println!(
                    "[opa] Packed {} ({}) v{} -> {}",
                    m.name,
                    m.package_id,
                    m.version,
                    output.display()
                );
                Ok(())
            }
            Err(e) => Err(e),
        },
        Commands::Inspect { archive } => match inspect_opa(&archive) {
            Ok(m) => {
                println!("Name:        {}", m.name);
                println!("Package ID:  {}", m.package_id);
                println!("Version:     {}", m.version);
                println!("Runtime:     {}", m.runtime.label());
                println!("Entrypoint:  {}", m.entrypoint);
                println!("Permissions: {:?}", m.permissions);
                Ok(())
            }
            Err(e) => Err(e),
        },
        Commands::Install { archive } => match install_opa(&archive) {
            Ok((m, dir)) => {
                println!(
                    "[opa] Installed {} ({}) v{} -> {}",
                    m.name,
                    m.package_id,
                    m.version,
                    dir.display()
                );
                Ok(())
            }
            Err(e) => Err(e),
        },
    };

    if let Err(err) = res {
        eprintln!("[opa] error: {err}");
        std::process::exit(1);
    }
}
