#[test]
fn dbcheck_exit_status_distinguishes_error_from_clean_database() {
    let root = std::env::temp_dir().join(format!(
        "openmbs-dbcheck-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let file = root.join("project.json");
    let mut p = openmbs_core::EngineeringProject::default();
    std::fs::write(&file, serde_json::to_vec(&p).unwrap()).unwrap();
    let command = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_openmbs"))
            .arg("dbcheck")
            .arg(&file)
            .output()
            .unwrap()
    };
    assert!(command().status.success());
    p.database.anchor_rods[0].length_m = 0.0;
    std::fs::write(&file, serde_json::to_vec(&p).unwrap()).unwrap();
    assert!(!command().status.success());
}
