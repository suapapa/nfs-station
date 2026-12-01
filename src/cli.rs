use crate::i18n::{Locale, tr};
use crate::model::{MountPoint, validate_mount_point};
use crate::nfs::{
    build_applescript, build_mount_command, build_unmount_command, is_mounted_in_output,
    resolve_path,
};
use crate::storage::parse_flutter_plist_json;
use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use std::io::{self, Read};
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(name = "nfs-station", version, about = "Pure Rust + GPUI NFS Station")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Expand leading ~ in a path.
    ResolvePath {
        path: String,
        #[arg(long)]
        home: Option<String>,
    },
    /// Build macOS mount/unmount shell or AppleScript commands.
    Cmd {
        #[command(subcommand)]
        kind: CmdKind,
    },
    /// Check whether a local path appears mounted in `mount` stdout (read from stdin).
    CheckMountOutput {
        #[arg(long)]
        local_path: String,
        #[arg(long)]
        home: Option<String>,
    },
    /// Convert Flutter/NFS-Station YAML (stdin) to JSON array (stdout).
    YamlToJson,
    /// Convert JSON array of mount points (stdin) to YAML (stdout).
    JsonToYaml,
    /// Validate a candidate MountPoint JSON against an optional existing JSON array.
    Validate {
        #[arg(long)]
        candidate: String,
        #[arg(long)]
        existing: Option<String>,
        #[arg(long)]
        editing_id: Option<String>,
    },
    /// Migrate `plutil -convert json` output (stdin) to `AppConfig` JSON (stdout).
    MigratePlistJson,
    /// Print a localized string for a given locale and key.
    L10n {
        #[arg(long, value_enum)]
        locale: CliLocale,
        #[arg(long)]
        key: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum CmdKind {
    Mount {
        #[arg(long)]
        server_address: String,
        #[arg(long)]
        server_path: String,
        #[arg(long)]
        local_path: String,
        #[arg(long, default_value_t = 4)]
        nfs_version: u8,
        #[arg(long)]
        home: Option<String>,
        #[arg(long)]
        applescript: bool,
    },
    Unmount {
        #[arg(long)]
        local_path: String,
        #[arg(long)]
        home: Option<String>,
        #[arg(long)]
        applescript: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliLocale {
    En,
    Ko,
    Pl,
}

impl From<CliLocale> for Locale {
    fn from(value: CliLocale) -> Self {
        match value {
            CliLocale::En => Self::En,
            CliLocale::Ko => Self::Ko,
            CliLocale::Pl => Self::Pl,
        }
    }
}

fn read_stdin_to_string() -> Result<String> {
    let mut buf = String::new();
    io::stdin()
        .read_to_string(&mut buf)
        .context("failed to read stdin")?;
    Ok(buf)
}

/// Execute a CLI subcommand and return the desired process exit code.
pub fn run_command(cmd: Commands) -> ExitCode {
    match run_inner(cmd) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn run_inner(cmd: Commands) -> Result<ExitCode> {
    match cmd {
        Commands::ResolvePath { path, home } => {
            println!("{}", resolve_path(&path, home.as_deref()));
            Ok(ExitCode::SUCCESS)
        }
        Commands::Cmd { kind } => {
            match kind {
                CmdKind::Mount {
                    server_address,
                    server_path,
                    local_path,
                    nfs_version,
                    home,
                    applescript,
                } => {
                    if nfs_version != 3 && nfs_version != 4 {
                        bail!("unsupported NFS version {nfs_version}; expected 3 or 4");
                    }
                    let resolved = resolve_path(&local_path, home.as_deref());
                    let mp = MountPoint {
                        id: String::new(),
                        name: String::new(),
                        server_address,
                        server_path,
                        local_path,
                        is_mounted: false,
                        nfs_version,
                    };
                    let shell_cmd = build_mount_command(&mp, &resolved);
                    if applescript {
                        println!("{}", build_applescript(&shell_cmd));
                    } else {
                        println!("{shell_cmd}");
                    }
                }
                CmdKind::Unmount {
                    local_path,
                    home,
                    applescript,
                } => {
                    let resolved = resolve_path(&local_path, home.as_deref());
                    let shell_cmd = build_unmount_command(&resolved);
                    if applescript {
                        println!("{}", build_applescript(&shell_cmd));
                    } else {
                        println!("{shell_cmd}");
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::CheckMountOutput { local_path, home } => {
            let stdin = read_stdin_to_string()?;
            let resolved = resolve_path(&local_path, home.as_deref());
            if is_mounted_in_output(&stdin, &resolved) {
                println!("mounted");
                Ok(ExitCode::SUCCESS)
            } else {
                println!("unmounted");
                Ok(ExitCode::FAILURE)
            }
        }
        Commands::YamlToJson => {
            let stdin = read_stdin_to_string()?;
            let points = MountPoint::mount_points_from_yaml_with_ids(&stdin, |i| {
                format!("import-{}", i + 1)
            })?;
            println!("{}", serde_json::to_string_pretty(&points)?);
            Ok(ExitCode::SUCCESS)
        }
        Commands::JsonToYaml => {
            let stdin = read_stdin_to_string()?;
            let points: Vec<MountPoint> = serde_json::from_str(&stdin)?;
            print!("{}", MountPoint::mount_points_to_yaml(&points)?);
            Ok(ExitCode::SUCCESS)
        }
        Commands::Validate {
            candidate,
            existing,
            editing_id,
        } => {
            let cand: MountPoint = serde_json::from_str(&candidate)?;
            let existing_list: Vec<MountPoint> = match existing {
                Some(raw) => serde_json::from_str(&raw)?,
                None => Vec::new(),
            };
            validate_mount_point(&cand, &existing_list, editing_id.as_deref())?;
            println!("ok");
            Ok(ExitCode::SUCCESS)
        }
        Commands::MigratePlistJson => {
            let stdin = read_stdin_to_string()?;
            let cfg = parse_flutter_plist_json(&stdin)
                .context("no Flutter mount_points or theme_mode keys found")?;
            println!("{}", serde_json::to_string_pretty(&cfg)?);
            Ok(ExitCode::SUCCESS)
        }
        Commands::L10n { locale, key } => {
            let loc: Locale = locale.into();
            let value = tr(loc)
                .by_key(&key)
                .with_context(|| format!("unknown l10n key: {key}"))?;
            println!("{value}");
            Ok(ExitCode::SUCCESS)
        }
    }
}
