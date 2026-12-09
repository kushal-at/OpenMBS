//! Background engineering jobs own immutable input snapshots.
use openmbs_core::{EngineeringProject, EngineeringRun, optimize_peb_frame, process_peb};
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub struct ExportJob {
    receiver: Receiver<Result<String, String>>,
}

impl ExportJob {
    pub fn spawn(
        project: EngineeringProject,
        run: Option<EngineeringRun>,
        path: std::path::PathBuf,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| {
                if let Some(run) = run {
                    openmbs_core::export_peb_bundle(&project, &run, &path)?;
                } else {
                    let run = openmbs_core::project::process_project(&project)?;
                    openmbs_core::project::export_project(&project, &run, &path)?;
                }
                Ok(format!("Export complete: {}", path.display()))
            })
            .unwrap_or_else(|_| Err("Export worker stopped unexpectedly".into()));
            let _ = sender.send(result);
        });
        Self { receiver }
    }
    pub fn poll(&self) -> Option<Result<String, String>> {
        match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("Export worker disconnected".into())),
        }
    }
}

pub struct CompletedJob {
    pub input: EngineeringProject,
    pub output: EngineeringProject,
    pub run: EngineeringRun,
}

pub struct EngineeringJob {
    receiver: Receiver<Result<CompletedJob, String>>,
}

impl EngineeringJob {
    pub fn spawn(input: EngineeringProject, optimize: bool) -> Self {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| {
                let mut output = input.clone();
                if optimize {
                    let (column, rafter) = optimize_peb_frame(&output)?;
                    output.column_section_id = column;
                    output.rafter_section_id = rafter;
                }
                let run = process_peb(&output)?;
                Ok(CompletedJob { input, output, run })
            })
            .unwrap_or_else(|_| Err("Engineering worker stopped unexpectedly".into()));
            let _ = sender.send(result);
        });
        Self { receiver }
    }

    pub fn poll(&self) -> Option<Result<CompletedJob, String>> {
        match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("Engineering worker disconnected".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker_returns_input_bound_results() {
        let input = EngineeringProject::default();
        let job = EngineeringJob::spawn(input.clone(), false);
        let result = job
            .receiver
            .recv_timeout(std::time::Duration::from_secs(30))
            .unwrap()
            .unwrap();
        assert_eq!(result.input, input);
        assert!(result.run.is_current(&result.output));
    }
    #[test]
    fn worker_reports_invalid_input() {
        let mut input = EngineeringProject::default();
        input.building.width_m = -1.0;
        let job = EngineeringJob::spawn(input, false);
        assert!(
            job.receiver
                .recv_timeout(std::time::Duration::from_secs(30))
                .unwrap()
                .is_err()
        );
    }

    #[test]
    fn export_worker_writes_project_bundle() {
        let root = std::env::temp_dir().join(format!(
            "openmbs-worker-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let job = ExportJob::spawn(EngineeringProject::default(), None, root.clone());
        let result = job
            .receiver
            .recv_timeout(std::time::Duration::from_secs(30))
            .unwrap();
        assert!(result.is_ok(), "{result:?}");
        assert!(root.join("combined_bom.csv").exists());
        assert!(root.join("building-002/manifest.json").exists());
        // Output is kept in the OS temporary folder for inspection.
    }
}
