use openmbs_core::{peb::*, storage::ProjectFile, *};
use std::path::Path;

const USAGE: &str = "\
OpenMBS — Pre-Engineered Metal Building (PEB) design, analysis & drafting CLI

v2 PEB (ASCE 7-22 / AISC 360-16 / Tapered FEA / Connections / IFC4) commands:
  openmbs peb-new PROJECT_V2
  openmbs peb-run PROJECT_V2 NEW_OUTPUT_FOLDER
  openmbs project-run PROJECT_V2 NEW_OUTPUT_FOLDER
  openmbs peb-demo NEW_OUTPUT_FOLDER
  openmbs verify PROJECT_V2
  openmbs dbcheck PROJECT_V2

v1 preliminary commands:
  openmbs new PROJECT
  openmbs validate PROJECT
  openmbs run PROJECT NEW_OUTPUT_FOLDER
  openmbs demo NEW_OUTPUT_FOLDER
  openmbs optimize PROJECT CATALOG_JSON MAX_TRANSLATION_M OUTPUT_PROJECT

Options:
  -h, --help     Show this help message
  -V, --version  Show version information

Desktop: cargo run -p openmbs-desktop --release";

fn load_v2_project(path: &str) -> Result<EngineeringProject> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let proj: EngineeringProject = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    proj.validate_document()?;
    Ok(proj)
}

fn execute() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("project-run") if args.len() == 3 => {
            let project = load_v2_project(&args[1])?;
            let run = openmbs_core::project::process_project(&project)?;
            openmbs_core::project::export_project(&project, &run, Path::new(&args[2]))?;
            println!(
                "{} buildings | {:.1} kg | {} {:.2}\n{}",
                run.buildings.len(),
                run.steel_mass_kg,
                project.base_rates.currency,
                run.total_minor as f64 / 100.0,
                run.analysis_scope
            );
        }
        Some("new") if args.len() == 2 => {
            let path = Path::new(&args[1]);
            if path.exists() {
                return Err("File exists".into());
            }
            let mut f = ProjectFile::default();
            f.commit(&Project::default(), "Initial example")?;
            f.save(path)?;
            println!("Created {}", path.display());
        }
        Some("validate") if args.len() == 2 => {
            let f = ProjectFile::load(Path::new(&args[1]))?;
            println!("Valid project, {} revisions", f.revisions.len());
        }
        Some("run") if args.len() == 3 => {
            let p = ProjectFile::load(Path::new(&args[1]))?.latest()?;
            let r = process(&p)?;
            export::bundle(&p, &r, Path::new(&args[2]))?;
            println!(
                "Preliminary export: {}\nSteel {:.2} kg | {} {:.2} | Elastic yield ratio {:.3}\nProduction blocked: {} findings",
                args[2],
                r.steel_mass_kg(),
                p.rates.currency,
                r.total_minor as f64 / 100.0,
                r.governing_ratio(),
                r.blockers.len()
            );
        }
        Some("demo") if args.len() == 2 => {
            let p = Project::default();
            let r = process(&p)?;
            export::bundle(&p, &r, Path::new(&args[1]))?;
            println!("Demonstration exported to {}", args[1]);
        }
        Some("optimize") if args.len() == 5 => {
            let mut file = ProjectFile::load(Path::new(&args[1]))?;
            let mut p = file.latest()?;
            let catalog: Vec<Section> =
                serde_json::from_slice(&std::fs::read(&args[2]).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            let limit = args[3].parse::<f64>().map_err(|e| e.to_string())?;
            if Path::new(&args[4]).exists() {
                return Err("Output project already exists".into());
            }
            p.section = select_section(&p, &catalog, limit)?
                .ok_or("No candidate passes preliminary constraints")?;
            file.commit(&p, "Preliminary section enumeration; not code design")?;
            file.save(Path::new(&args[4]))?;
            println!("Selected {} (preliminary only)", p.section.id);
        }
        Some("peb-new") if args.len() == 2 => {
            let path = Path::new(&args[1]);
            if path.exists() {
                return Err("File exists".into());
            }
            let proj = EngineeringProject::default();
            let bytes = serde_json::to_vec_pretty(&proj).map_err(|e| e.to_string())?;
            std::fs::write(path, bytes).map_err(|e| e.to_string())?;
            println!("Created v2 PEB engineering project: {}", path.display());
        }
        Some("peb-run") if args.len() == 3 => {
            let proj = load_v2_project(&args[1])?;
            let run = openmbs_core::process_peb(&proj)?;
            export_peb_bundle(&proj, &run, Path::new(&args[2]))?;
            println!(
                "PEB Export: {}\nSteel {:.1} kg | {} {:.2} | AISC Unity {:.3} | Drift/Limit {:.3} | Clashes {}\nQA Findings: {}",
                args[2],
                run.steel_mass_kg(),
                proj.base_rates.currency,
                run.total_minor as f64 / 100.0,
                run.max_aisc_ratio,
                run.max_drift_ratio,
                run.detail.clashes.len(),
                run.qa_findings.len()
            );
        }
        Some("peb-demo") if args.len() == 2 => {
            let mut proj = EngineeringProject::default();
            if let Ok((c, r)) = optimize_peb_frame(&proj) {
                proj.column_section_id = c;
                proj.rafter_section_id = r;
            }
            let run = process_peb(&proj)?;
            export_peb_bundle(&proj, &run, Path::new(&args[1]))?;
            println!(
                "Full PEB demonstration exported to {} (IFC4, E1/RF1 SVG+DXF, Verify, BOMCHECK, Clashes)",
                args[1]
            );
        }
        Some("verify") if args.len() == 2 => {
            let proj = load_v2_project(&args[1])?;
            let run = process_peb(&proj)?;
            println!("{}", format_verify_report(&proj, &run));
        }
        Some("dbcheck") if args.len() == 2 => {
            let proj = load_v2_project(&args[1])?;
            let issues = openmbs_core::inventory::dbcheck(
                &proj.database,
                proj.unit_system,
                proj.anchor_scope,
            );
            if issues.is_empty() {
                println!("DBCHECK passed: 0 issues.");
            } else {
                for i in &issues {
                    println!(
                        "[{:?}] {} {}::{}: actual='{}', expected='{}'",
                        i.severity, i.rule_id, i.table, i.field, i.actual, i.expected
                    );
                }
                if issues
                    .iter()
                    .any(|i| i.severity == openmbs_core::inventory::DbSeverity::Error)
                {
                    return Err("DBCHECK failed with error-severity findings".into());
                }
            }
        }
        Some("--version") | Some("-V") => {
            println!("openmbs-cli {}", env!("CARGO_PKG_VERSION"));
        }
        Some("--help") | Some("-h") | Some("help") => {
            println!("{USAGE}");
        }
        _ => {
            println!("{USAGE}");
            if !args.is_empty() {
                return Err("Unknown command or invalid arguments".into());
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = execute() {
        eprintln!("OpenMBS: {e}");
        std::process::exit(1);
    }
}
