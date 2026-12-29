use clap::{Parser, Subcommand};
use nirs4all_domains::structure::{
    characterize_structure, structure_markdown, StructureConfig, StructureReport,
};
use nirs4all_domains::{
    analyze, comparison_task, markdown, train_refit_stability, validate, Report, Task,
};
use std::{
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

#[derive(Parser)]
#[command(
    name = "n4domains",
    version,
    about = "Explicit NIRS train/test scientific audits"
)]
struct Args {
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand)]
enum Action {
    XProfileStream {
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: PathBuf,
    },
    XProfile {
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: PathBuf,
    },
    /// One explicit X-only PCA/HDBSCAN fit retaining original native hierarchy.
    HierarchyProfile {
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: PathBuf,
    },
    XStructure {
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: PathBuf,
    },
    SplitStress {
        task: PathBuf,
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value = "python")]
        python: String,
        #[arg(long)]
        audit_only: bool,
        #[arg(long)]
        reference_report: Option<PathBuf>,
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: PathBuf,
    },
    Dependence {
        task: PathBuf,
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value = "python")]
        python: String,
        #[arg(long)]
        audit_only: bool,
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: PathBuf,
    },
    GroupTarget {
        task: PathBuf,
        #[arg(long)]
        factor: String,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 200)]
        draws: usize,
        #[arg(long, default_value_t = 17)]
        seed: u64,
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: PathBuf,
    },
    Structure {
        task: PathBuf,
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: Option<PathBuf>,
    },
    Stability {
        task: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 100)]
        draws: usize,
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: PathBuf,
    },
    Represent {
        task: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: PathBuf,
    },
    Validate {
        task: PathBuf,
    },
    Analyze {
        task: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: Option<PathBuf>,
    },
    Schema {
        #[arg(long)]
        out: PathBuf,
    },
    Batch {
        #[arg(long)]
        catalog_config: PathBuf,
        #[arg(long)]
        catalog_root: Option<PathBuf>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value = "python")]
        python: String,
        #[arg(long, env = "N4DOMAINS_METHODS_LIBRARY")]
        methods_library: Option<PathBuf>,
    },
}
fn read(path: &Path) -> Result<Task, String> {
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 256_000_000 {
        return Err("TASK_FILE_BUDGET_EXCEEDED".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}
fn run() -> Result<u8, String> {
    match Args::parse().command {
        Action::XProfileStream { methods_library } => {
            use std::io::{BufRead, Read, Write};
            // Keep the DLL resident. Each request still executes the unchanged
            // characterization function in its own fresh Methods context.
            let _resident = nirs4all_domains::methods::Methods::load(&methods_library)?;
            let stdin = std::io::stdin();
            let mut reader = stdin.lock();
            let stdout = std::io::stdout();
            let mut output = stdout.lock();
            loop {
                let mut input = Vec::new();
                let read = reader
                    .by_ref()
                    .take(256_000_001)
                    .read_until(b'\n', &mut input)
                    .map_err(|e| e.to_string())?;
                if read == 0 {
                    break;
                }
                if input.len() > 256_000_000 {
                    return Err("X_INPUT_TRANSPORT_BUDGET_EXCEEDED".into());
                }
                let value = serde_json::from_slice::<
                    nirs4all_domains::unsupervised::UnsupervisedRequest,
                >(&input)
                .map_err(|e| e.to_string())
                .and_then(|request| {
                    nirs4all_domains::unsupervised::characterize(&request, &methods_library)
                });
                let response = match value {
                    Ok(value) => {
                        serde_json::json!({"status":"computed","reason":null,"value":value})
                    }
                    Err(reason) => {
                        serde_json::json!({"status":"failed","reason":reason,"value":null})
                    }
                };
                serde_json::to_writer(&mut output, &response).map_err(|e| e.to_string())?;
                output.write_all(b"\n").map_err(|e| e.to_string())?;
                output.flush().map_err(|e| e.to_string())?;
            }
            Ok(0)
        }
        Action::HierarchyProfile { methods_library } => {
            use std::io::Read;
            let mut input = Vec::new();
            std::io::stdin()
                .take(256_000_001)
                .read_to_end(&mut input)
                .map_err(|e| e.to_string())?;
            if input.len() > 256_000_000 {
                return Err("X_INPUT_TRANSPORT_BUDGET_EXCEEDED".into());
            }
            let request: nirs4all_domains::hierarchy_profile::HierarchyRequest =
                serde_json::from_slice(&input).map_err(|e| e.to_string())?;
            let report =
                nirs4all_domains::hierarchy_profile::characterize(&request, &methods_library)?;
            println!(
                "{}",
                serde_json::to_string(&report).map_err(|e| e.to_string())?
            );
            Ok(0)
        }
        Action::XProfile { methods_library } => {
            use std::io::Read;
            let mut input = Vec::new();
            std::io::stdin()
                .take(256_000_001)
                .read_to_end(&mut input)
                .map_err(|e| e.to_string())?;
            if input.len() > 256_000_000 {
                return Err("X_INPUT_TRANSPORT_BUDGET_EXCEEDED".into());
            }
            let request: nirs4all_domains::unsupervised::UnsupervisedRequest =
                serde_json::from_slice(&input).map_err(|e| e.to_string())?;
            let report = nirs4all_domains::unsupervised::characterize(&request, &methods_library)?;
            println!(
                "{}",
                serde_json::to_string(&report).map_err(|e| e.to_string())?
            );
            Ok(0)
        }
        Action::XStructure { methods_library } => {
            use std::io::Read;
            let mut bytes = Vec::new();
            std::io::stdin()
                .take(256_000_001)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() > 256_000_000 {
                return Err("X_INPUT_TRANSPORT_BUDGET_EXCEEDED".into());
            }
            let request: nirs4all_domains::x_structure::XRequest =
                serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            let report = nirs4all_domains::x_structure::characterize(&request, &methods_library)?;
            println!(
                "{}",
                serde_json::to_string(&report).map_err(|e| e.to_string())?
            );
            Ok(0)
        }
        Action::SplitStress {
            task,
            config,
            out,
            python,
            audit_only,
            reference_report,
            methods_library,
        } => {
            let mut command = Command::new(python);
            command
                .args(["-m", "nirs4all_domains.split_stress"])
                .arg(task)
                .arg("--config")
                .arg(config)
                .arg("--out")
                .arg(out)
                .arg("--methods-library")
                .arg(methods_library)
                .env(
                    "N4DOMAINS_BIN",
                    std::env::current_exe().map_err(|e| e.to_string())?,
                );
            if audit_only {
                command.arg("--audit-only");
            }
            if let Some(reference) = reference_report {
                command.arg("--reference-report").arg(reference);
            }
            Ok(command
                .status()
                .map_err(|e| e.to_string())?
                .code()
                .unwrap_or(2) as u8)
        }
        Action::Dependence {
            task,
            config,
            out,
            python,
            audit_only,
            methods_library,
        } => {
            let mut command = Command::new(python);
            command
                .args(["-m", "nirs4all_domains.dependence"])
                .arg(task)
                .arg("--config")
                .arg(config)
                .arg("--out")
                .arg(out)
                .arg("--methods-library")
                .arg(methods_library)
                .env(
                    "N4DOMAINS_BIN",
                    std::env::current_exe().map_err(|e| e.to_string())?,
                );
            if audit_only {
                command.arg("--audit-only");
            }
            Ok(command
                .status()
                .map_err(|e| e.to_string())?
                .code()
                .unwrap_or(2) as u8)
        }
        Action::GroupTarget {
            task,
            factor,
            out,
            draws,
            seed,
            methods_library,
        } => {
            let result = nirs4all_domains::association::group_target_association(
                &read(&task)?,
                &factor,
                &methods_library,
                draws,
                seed,
            )?;
            let file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(out)
                .map_err(|e| e.to_string())?;
            serde_json::to_writer_pretty(file, &result).map_err(|e| e.to_string())?;
            Ok(0)
        }
        Action::Structure {
            task,
            config,
            out,
            methods_library,
        } => {
            let task = read(&task)?;
            if std::fs::metadata(&config).map_err(|e| e.to_string())?.len() > 64_000 {
                return Err("STRUCTURE_CONFIG_FILE_BUDGET_EXCEEDED".into());
            }
            let config: StructureConfig =
                serde_json::from_slice(&std::fs::read(config).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            config.validate()?;
            if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::create_dir(&out)
                .map_err(|e| format!("A new structural output directory is required: {e}"))?;
            let report = characterize_structure(&task, &config, methods_library.as_deref());
            std::fs::write(
                out.join("report.json"),
                serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            std::fs::write(out.join("report.md"), structure_markdown(&report))
                .map_err(|e| e.to_string())?;
            println!(
                "{}: {:?} / {:?}",
                report.context.dataset_id, report.status, report.classification
            );
            Ok(if report.status == nirs4all_domains::Status::Error {
                2
            } else {
                0
            })
        }
        Action::Stability {
            task,
            out,
            draws,
            methods_library,
        } => {
            let result = train_refit_stability(&read(&task)?, &methods_library, draws)?;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(out)
                .map_err(|e| e.to_string())?;
            serde_json::to_writer_pretty(&mut file, &result).map_err(|e| e.to_string())?;
            Ok(0)
        }
        Action::Represent {
            task,
            out,
            methods_library,
        } => {
            let task = comparison_task(&read(&task)?, &methods_library)?;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(out)
                .map_err(|e| e.to_string())?;
            serde_json::to_writer(&mut file, &task).map_err(|e| e.to_string())?;
            Ok(0)
        }
        Action::Validate { task } => {
            validate(&read(&task)?)?;
            println!("valid");
            Ok(0)
        }
        Action::Analyze {
            task,
            out,
            methods_library,
        } => {
            let report = analyze(&read(&task)?, methods_library.as_deref());
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            std::fs::write(
                out.join("report.json"),
                serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            std::fs::write(out.join("report.md"), markdown(&report)).map_err(|e| e.to_string())?;
            println!("{}: {}", report.context.dataset_id, report.status);
            Ok(if report.status == "failed" { 2 } else { 0 })
        }
        Action::Schema { out } => {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            for (name, mut schema) in [
                ("task.v1.schema.json", schemars::schema_for!(Task)),
                (
                    "x-profile-input.v1.schema.json",
                    schemars::schema_for!(nirs4all_domains::unsupervised::UnsupervisedRequest),
                ),
                (
                    "x-structure-input.v1.schema.json",
                    schemars::schema_for!(nirs4all_domains::x_structure::XRequest),
                ),
                ("report.v1.schema.json", schemars::schema_for!(Report)),
                (
                    "structure-config.v1.schema.json",
                    schemars::schema_for!(StructureConfig),
                ),
                (
                    "structure-report.v1.schema.json",
                    schemars::schema_for!(StructureReport),
                ),
            ] {
                // Core enables serde_json's preserve_order feature. Keep published schema bytes stable.
                if let Some(object) = schema.as_object_mut() {
                    object.sort_keys();
                    object
                        .values_mut()
                        .for_each(serde_json::Value::sort_all_objects);
                }
                std::fs::write(
                    out.join(name),
                    serde_json::to_vec_pretty(&schema).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
            }
            Ok(0)
        }
        Action::Batch {
            catalog_config,
            catalog_root,
            out,
            python,
            methods_library,
        } => {
            let mut cmd = Command::new(python);
            cmd.args(["-m", "nirs4all_domains.batch", "--catalog-config"])
                .arg(catalog_config)
                .arg("--out")
                .arg(out)
                .env(
                    "N4DOMAINS_BIN",
                    std::env::current_exe().map_err(|e| e.to_string())?,
                );
            if let Some(path) = methods_library {
                cmd.arg("--methods-library").arg(path);
            }
            if let Some(path) = catalog_root {
                cmd.arg("--catalog-root").arg(path);
            }
            let status = cmd
                .status()
                .map_err(|e| format!("Python bridge unavailable: {e}; install bridges/python"))?;
            Ok(status.code().unwrap_or(2) as u8)
        }
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("n4domains: {e}");
            ExitCode::from(2)
        }
    }
}
