//! The trace's JSON Schema, `schema/trace.schema.json`, is a valid JSON Schema 2020-12 document, and every trace in
//! `tests/fixtures/curves` is valid against it. The stage test holds kento's own traces to those files byte for
//! byte, so this covers what kento writes too.

use std::path::Path;

use serde_json::{Value, json};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn validator() -> jsonschema::Validator {
    let schema = read(&Path::new(ROOT).join("schema/trace.schema.json"));
    if let Err(e) = jsonschema::meta::validate(&schema) {
        panic!("the schema is no valid JSON Schema: {e}");
    }
    jsonschema::draft202012::new(&schema).unwrap()
}

/// Every trace among the fixtures, by its path.
fn traces() -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for case in std::fs::read_dir(Path::new(ROOT).join("tests/fixtures/curves")).unwrap() {
        let case = case.unwrap().path();
        if !case.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&case).unwrap() {
            let file = file.unwrap().path();
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            if name.starts_with("trace-") && name.ends_with(".json") {
                found.push(file);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_fixture_trace_is_valid_against_the_schema() {
    let validator = validator();
    let traces = traces();
    // eight cases, four traces each
    assert_eq!(traces.len(), 32);
    for path in traces {
        let errors: Vec<String> = validator
            .iter_errors(&read(&path))
            .map(|e| format!("{} at {}", e, e.instance_path()))
            .collect();
        assert!(errors.is_empty(), "{}: {errors:?}", path.display());
    }
}

#[test]
fn the_schema_refuses_what_kento_never_writes() {
    let validator = validator();
    let good = json!({"width": 12, "height": 8, "layers": [
        {"name": "paper", "fill": "#F7E8D0", "d": "M0 0h12v8h-12z"},
        {"name": "sea", "fill": "#6F9FB5", "d": "M10 0l2 2-2 2-2-2 2-2zM2 4c.5 1 1-.5 2 2z"},
        {"name": "line", "fill": "#1B2A4A", "d": ""}]});
    assert!(validator.is_valid(&good));
    let changed = |change: &dyn Fn(&mut Value)| {
        let mut trace = good.clone();
        change(&mut trace);
        trace
    };
    let bad = [
        changed(&|t| t["width"] = json!(12.5)),
        changed(&|t| t["height"] = json!(0)),
        changed(&|t| {
            t.as_object_mut().unwrap().remove("width");
        }),
        changed(&|t| t["version"] = json!(1)),
        changed(&|t| t["layers"] = json!([])),
        changed(&|t| t["layers"][0]["fill"] = json!("#f7e8d0")),
        changed(&|t| t["layers"][0]["grade"] = json!([0, 1])),
        changed(&|t| t["layers"][1]["name"] = json!("deep sea")),
        changed(&|t| t["layers"][1]["d"] = json!("M0 0L1 1z")),
        changed(&|t| t["layers"][1]["d"] = json!("M0 0l1 1")),
        // numbers kento writes shorter, and two with nothing between them
        changed(&|t| t["layers"][1]["d"] = json!("M0.5 0z")),
        changed(&|t| t["layers"][1]["d"] = json!("M1.50 0z")),
        changed(&|t| t["layers"][1]["d"] = json!("M-0 0z")),
        changed(&|t| t["layers"][1]["d"] = json!("M1.5.5z")),
    ];
    for trace in bad {
        assert!(!validator.is_valid(&trace), "{trace}");
    }
}
