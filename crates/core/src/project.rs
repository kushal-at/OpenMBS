//! Independent-building project orchestration. No inter-building load transfer.
use crate::{EngineeringProject, EngineeringRun, Result, export_peb_bundle, process_peb};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fmt::Write as _, path::Path};

impl EngineeringProject {
    pub fn validate_document(&self) -> Result<()> {
        if self.schema_version != 2 {
            return Err("Unsupported project schema version".into());
        }
        if !self.buildings.is_empty() && self.active_building_index >= self.buildings.len() {
            return Err("Active building index is out of range".into());
        }
        if self.buildings.is_empty() && self.active_building_index != 0 {
            return Err("A single-building document must use active index zero".into());
        }
        self.building.validate()?;
        let mut ids = BTreeSet::new();
        for (index, entry) in self.buildings.iter().enumerate() {
            if entry.id.trim().is_empty() || !ids.insert(&entry.id) {
                return Err("Building IDs must be nonempty and unique".into());
            }
            if !entry.rotation_deg.is_finite() || entry.position_m.iter().any(|v| !v.is_finite()) {
                return Err(format!("{}: invalid placement", entry.id));
            }
            // Active geometry is held in the working copy until synchronization.
            if index != self.active_building_index {
                entry
                    .building
                    .validate()
                    .map_err(|e| format!("{}: {e}", entry.id))?;
            }
        }
        Ok(())
    }
    /// The editable building is the working copy of the active collection entry.
    pub fn sync_active_building(&mut self) -> Result<()> {
        if self.buildings.is_empty() {
            return Ok(());
        }
        let entry = self
            .buildings
            .get_mut(self.active_building_index)
            .ok_or("Active building index is out of range")?;
        entry.building = self.building.clone();
        Ok(())
    }

    pub fn activate_building(&mut self, index: usize) -> Result<()> {
        if index >= self.buildings.len() {
            return Err("Building index is out of range".into());
        }
        self.sync_active_building()?;
        self.building = self.buildings[index].building.clone();
        self.active_building_index = index;
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildingRun {
    pub id: String,
    pub name: String,
    pub project: EngineeringProject,
    pub run: EngineeringRun,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectRun {
    pub revision: String,
    pub buildings: Vec<BuildingRun>,
    pub total_minor: u64,
    pub steel_mass_kg: f64,
    pub analysis_scope: String,
}

fn revision(p: &EngineeringProject) -> Result<String> {
    let source = canonical(p)?;
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&source).map_err(|e| e.to_string())?)
    ))
}

fn canonical(p: &EngineeringProject) -> Result<EngineeringProject> {
    p.validate_document()?;
    let mut source = p.clone();
    source.sync_active_building()?;
    Ok(source)
}

pub fn process_project(p: &EngineeringProject) -> Result<ProjectRun> {
    let source = canonical(p)?;
    let mut ids = BTreeSet::new();
    for entry in &source.buildings {
        if entry.id.trim().is_empty() || !ids.insert(entry.id.clone()) {
            return Err("Building IDs must be nonempty and unique".into());
        }
        if !entry.rotation_deg.is_finite() || entry.position_m.iter().any(|v| !v.is_finite()) {
            return Err(format!("{}: invalid placement", entry.id));
        }
        entry
            .building
            .validate()
            .map_err(|e| format!("{}: {e}", entry.id))?;
    }
    let mut result = ProjectRun {
        revision: revision(p)?,
        buildings: Vec::new(),
        total_minor: 0,
        steel_mass_kg: 0.0,
        analysis_scope:
            "Independent buildings; placement is metadata, no adjacent snow or reaction transfer"
                .into(),
    };
    for index in 0..source.buildings.len().max(1) {
        let mut single = source.clone();
        let (id, name) = if let Some(entry) = source.buildings.get(index) {
            single.building = entry.building.clone();
            (entry.id.clone(), entry.name.clone())
        } else {
            ("BLD-001".into(), p.name.clone())
        };
        single.name = format!("{} / {}", p.name, name);
        single.buildings.clear();
        single.active_building_index = 0;
        let run = process_peb(&single).map_err(|e| format!("{id}: {e}"))?;
        result.total_minor = result
            .total_minor
            .checked_add(run.total_minor)
            .ok_or("Project cost overflow")?;
        result.steel_mass_kg += run.steel_mass_kg();
        result.buildings.push(BuildingRun {
            id,
            name,
            project: single,
            run,
        });
    }
    Ok(result)
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

pub fn export_project(p: &EngineeringProject, r: &ProjectRun, path: &Path) -> Result<()> {
    if revision(p)? != r.revision {
        return Err("Project run is stale".into());
    }
    let source = canonical(p)?;
    let total = r.buildings.iter().try_fold(0u64, |total, b| {
        total
            .checked_add(b.run.total_minor)
            .ok_or("Project cost overflow")
    })?;
    let mass: f64 = r.buildings.iter().map(|b| b.run.steel_mass_kg()).sum();
    if total != r.total_minor
        || (mass - r.steel_mass_kg).abs() > 1e-6 * r.steel_mass_kg.abs().max(1.0)
    {
        return Err("Project run totals mismatch".into());
    }
    if r.buildings.len() != source.buildings.len().max(1) {
        return Err("Project run building count mismatch".into());
    }
    for (index, building) in r.buildings.iter().enumerate() {
        let mut expected = source.clone();
        let (id, name) = if let Some(entry) = source.buildings.get(index) {
            expected.building = entry.building.clone();
            (entry.id.clone(), entry.name.clone())
        } else {
            ("BLD-001".into(), source.name.clone())
        };
        expected.name = format!("{} / {}", source.name, name);
        expected.buildings.clear();
        expected.active_building_index = 0;
        if building.id != id
            || building.name != name
            || building.project != expected
            || !building.run.is_current(&expected)
        {
            return Err("Project run building inputs mismatch".into());
        }
        building.run.validate_integrity()?;
    }
    if path.exists() {
        return Err("Export directory exists".into());
    }
    let parent = path
        .parent()
        .filter(|v| !v.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let staging = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
    let mut summary = "building_id,name,folder,steel_mass_kg,total_minor,currency\n".to_string();
    let mut bom = "building_id,mark,category,count,length_each_m,total_mass_kg\n".to_string();
    for (index, building) in r.buildings.iter().enumerate() {
        // Generated directory names prevent project IDs becoming filesystem paths.
        let folder = format!("building-{:03}", index + 1);
        export_peb_bundle(
            &building.project,
            &building.run,
            &staging.path().join(&folder),
        )?;
        let _ = writeln!(
            summary,
            "{},{},{},{:.6},{},{}",
            quoted(&building.id),
            quoted(&building.name),
            folder,
            building.run.steel_mass_kg(),
            building.run.total_minor,
            quoted(&p.base_rates.currency)
        );
        for line in &building.run.bom {
            let _ = writeln!(
                bom,
                "{},{},{},{},{:.6},{:.6}",
                quoted(&building.id),
                quoted(&line.mark),
                quoted(&line.category),
                line.count,
                line.length_each_m,
                line.total_mass_kg
            );
        }
    }
    for (name, bytes) in [
        ("buildings.csv", summary.into_bytes()),
        ("combined_bom.csv", bom.into_bytes()),
        (
            "project.json",
            serde_json::to_vec_pretty(&source).map_err(|e| e.to_string())?,
        ),
        (
            "project_run.json",
            serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?,
        ),
    ] {
        crate::storage::atomic_write(&staging.path().join(name), &bytes)?;
    }
    std::fs::rename(staging.path(), path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_export_preserves_working_geometry_and_rejects_substitution() {
        let mut p = EngineeringProject::default();
        p.building.bay_lengths_m[0] += 1.0;
        let mut run = process_project(&p).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("canonical");
        export_project(&p, &run, &out).unwrap();
        let saved: EngineeringProject =
            serde_json::from_slice(&std::fs::read(out.join("project.json")).unwrap()).unwrap();
        assert_eq!(
            saved.building,
            saved.buildings[saved.active_building_index].building
        );
        assert_eq!(revision(&saved).unwrap(), run.revision);
        run.buildings.swap(0, 1);
        assert!(export_project(&p, &run, &dir.path().join("swapped")).is_err());
        p.active_building_index = 100;
        assert!(p.validate_document().is_err());
        assert!(process_project(&p).is_err());
    }
    #[test]
    fn switching_preserves_edits_and_rejects_invalid_index() {
        let mut p = EngineeringProject::default();
        p.building.bay_lengths_m[0] += 1.0;
        let edited = p.building.clone();
        p.activate_building(1).unwrap();
        p.activate_building(0).unwrap();
        assert_eq!(p.building, edited);
        let before = p.clone();
        assert!(p.activate_building(usize::MAX).is_err());
        assert_eq!(p, before);
    }
    #[test]
    fn project_export_reconciles_buildings_and_rejects_stale_results() {
        let mut p = EngineeringProject::default();
        let r = process_project(&p).unwrap();
        assert_eq!(r.buildings.len(), p.buildings.len());
        assert_eq!(
            r.total_minor,
            r.buildings.iter().map(|b| b.run.total_minor).sum::<u64>()
        );
        assert_eq!(
            r.steel_mass_kg,
            r.buildings
                .iter()
                .map(|b| b.run.steel_mass_kg())
                .sum::<f64>()
        );
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("bundle");
        export_project(&p, &r, &out).unwrap();
        assert!(out.join("building-002/manifest.json").exists());
        assert!(out.join("combined_bom.csv").exists());
        assert!(export_project(&p, &r, &out).is_err());
        p.building.bay_lengths_m[0] += 1.0;
        assert!(export_project(&p, &r, &dir.path().join("stale")).is_err());
        p.buildings[1].id = p.buildings[0].id.clone();
        assert!(process_project(&p).is_err());
    }
}
