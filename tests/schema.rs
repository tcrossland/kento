//! kento's two JSON Schemas are valid JSON Schema 2020-12 documents, each held to what kento does.
//!
//! The trace's, `schema/trace.schema.json`: every trace in `tests/fixtures/curves` is valid against it. The stage
//! test holds kento's own traces to those files byte for byte, so this covers what kento writes too.
//!
//! The settings', `schema/settings.schema.json`: it never refuses settings `settings::parse` reads, it names every
//! key the parser knows and no other, and it refuses what it can of what the parser refuses. What it can't say is
//! listed too, so the list of what only the parser refuses stays true.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The schema in `schema/{name}.schema.json`, checked against JSON Schema 2020-12.
fn validator(name: &str) -> jsonschema::Validator {
    let schema = read(&Path::new(ROOT).join(format!("schema/{name}.schema.json")));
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
    let validator = validator("trace");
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
    let validator = validator("trace");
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

/// Settings with every key kento reads, and its `least` and `speck` swapped between the line and the spray: between
/// them, every key the parser knows.
fn every_key() -> [Value; 2] {
    let one = json!({
        "version": 1,
        "frame": [600, 400],
        "inks": ["#F7E8D0", "#1B2A4A", "#c0392b"],
        "space": "Oklab",
        "rectify": {
            "region": [10, 20, 610, 420],
            "corners": {"points": [[0, 0], [590, 4], [596, 396], [2, 400]], "size": [600, 400]},
            "levelled": [2, 98],
            "saturation": 120
        },
        "blocks": {"width": 300, "height": 200, "median": 7, "mode": 5,
                   "only": [{"ink": 2, "boxes": [[0, 0, 100, 50.5]]}]},
        "key": {"width": 600, "height": 400, "smooth": 3, "window": 25},
        "line": {"threshold": 9},
        "spray": {"threshold": 9.5, "over": [0, 2]},
        "names": ["paper", "navy", "red"],
        "curves": {
            "grid": 2, "decimals": 1, "tolerance": 1.3, "min_area": 12, "coarseness": 1.4,
            "focus": {"boxes": [[64, 11.5, 79, 45]], "detail": 3},
            "line": {"fill": "#1B2A4A", "tolerance": 0.9, "min_area": 4, "least": 1.2},
            "spray": {"fill": "#F7E8D0", "tolerance": 0.9, "min_area": 2, "speck": 2}
        }
    });
    let mut other = one.clone();
    other["curves"]["line"] =
        json!({"fill": "#1B2A4A", "tolerance": 0.9, "min_area": 4, "speck": 1.2});
    other["curves"]["spray"] =
        json!({"fill": "#F7E8D0", "tolerance": 0.9, "min_area": 2, "least": 2});
    [one, other]
}

fn parsed(settings: &Value) -> Result<kento::settings::Settings, kento::error::Error> {
    kento::settings::parse(&settings.to_string())
}

/// The every-key settings, changed.
fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut settings = every_key()[0].clone();
    change(&mut settings);
    settings
}

fn removed(settings: &mut Value, path: &[&str]) {
    let (last, parents) = path.split_last().unwrap();
    let mut at = settings;
    for key in parents {
        at = &mut at[*key];
    }
    at.as_object_mut().unwrap().remove(*last);
}

/// `key` under the path `at`.
fn joined(at: &str, key: &str) -> String {
    if at.is_empty() {
        key.to_owned()
    } else {
        format!("{at}.{key}")
    }
}

/// Every key's path in a settings value: `a.b`, with `[]` for an array's items.
fn key_paths(value: &Value, at: &str, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                let path = joined(at, key);
                found.insert(path.clone());
                key_paths(inner, &path, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                key_paths(item, &format!("{at}[]"), found);
            }
        }
        _ => {}
    }
}

/// Every property's path in a schema, as `key_paths` writes a value's, through `properties` and `items` alone.
fn property_paths(schema: &Value, at: &str, found: &mut BTreeSet<String>) {
    if let Some(Value::Object(properties)) = schema.get("properties") {
        for (key, inner) in properties {
            let path = joined(at, key);
            found.insert(path.clone());
            property_paths(inner, &path, found);
        }
    }
    if let Some(items) = schema.get("items") {
        property_paths(items, &format!("{at}[]"), found);
    }
}

#[test]
fn the_settings_schema_names_every_key_the_parser_knows_and_no_other() {
    let validator = validator("settings");
    let mut keys = BTreeSet::new();
    for settings in every_key() {
        assert!(parsed(&settings).is_ok(), "{:?}", parsed(&settings));
        assert!(validator.is_valid(&settings), "{settings}");
        key_paths(&settings, "", &mut keys);
    }
    let mut properties = BTreeSet::new();
    property_paths(
        &read(&Path::new(ROOT).join("schema/settings.schema.json")),
        "",
        &mut properties,
    );
    assert_eq!(keys, properties);
}

#[test]
fn the_settings_schema_takes_every_settings_kento_reads() {
    let validator = validator("settings");
    let mut accepted: Vec<Value> = Vec::new();
    for case in std::fs::read_dir(Path::new(ROOT).join("tests/fixtures/curves")).unwrap() {
        let file = case.unwrap().path().join("settings.json");
        if file.exists() {
            accepted.push(read(&file));
        }
    }
    // eight cases
    assert_eq!(accepted.len(), 8);
    accepted.extend([
        json!({"version": 1, "frame": [600, 400]}),
        json!({"version": 1, "frame": [600, 400], "inks": []}),
        // an optional key given as null is left out
        changed(|s| {
            s["rectify"]["region"] = Value::Null;
            s["rectify"]["corners"] = Value::Null;
            s["rectify"]["levelled"] = Value::Null;
            s["blocks"] = Value::Null;
            s["curves"]["focus"] = Value::Null;
            s["curves"]["line"]["least"] = Value::Null;
            s["curves"]["spray"]["speck"] = Value::Null;
        }),
        changed(|s| {
            for key in ["line", "spray"] {
                s[key] = Value::Null;
                s["curves"][key] = Value::Null;
            }
            s["key"] = Value::Null;
            s["curves"] = Value::Null;
            s["names"] = Value::Null;
        }),
        changed(|s| s["curves"]["line"]["speck"] = Value::Null),
        // a window of none where none is allowed, and the bounds themselves
        changed(|s| {
            s["blocks"]["median"] = json!(0);
            s["blocks"]["mode"] = json!(255);
            s["key"]["smooth"] = json!(0);
            s["key"]["window"] = json!(1);
            s["rectify"]["saturation"] = json!(0);
            s["rectify"]["levelled"] = json!([0, 100]);
            s["curves"]["grid"] = json!(256);
            s["curves"]["decimals"] = json!(4);
            s["curves"]["coarseness"] = json!(1000);
            s["curves"]["focus"]["detail"] = json!(16);
            s["blocks"]["width"] = json!(16_384);
            s["blocks"]["height"] = json!(10);
        }),
    ]);
    for settings in accepted {
        assert!(
            parsed(&settings).is_ok(),
            "{settings}: {:?}",
            parsed(&settings)
        );
        assert!(validator.is_valid(&settings), "{settings}");
    }
}

#[test]
fn the_settings_schema_refuses_what_it_can_of_what_kento_refuses() {
    let validator = validator("settings");
    // refused by kento and by the schema
    let both = [
        changed(|s| s["version"] = json!(2)),
        changed(|s| s["median"] = json!(7)),
        changed(|s| s["blocks"]["meadian"] = json!(7)),
        changed(|s| s["curves"]["focus"]["least"] = json!(1)),
        changed(|s| s["curves"]["line"]["ink"] = json!(1)),
        changed(|s| removed(s, &["frame"])),
        changed(|s| s["frame"] = json!([0, 400])),
        changed(|s| s["frame"] = json!([600])),
        changed(|s| s["inks"] = json!(["#FFFFFF"])),
        changed(|s| s["inks"][1] = json!("#12345")),
        changed(|s| s["inks"][1] = json!("1B2A4A")),
        changed(|s| s["space"] = json!("srgb")),
        changed(|s| s["rectify"]["saturation"] = json!(1000.5)),
        changed(|s| s["rectify"]["levelled"] = json!([-1, 50])),
        changed(|s| s["rectify"]["region"] = json!([-1, 20, 610, 420])),
        changed(|s| s["rectify"]["corners"]["points"][1] = json!([2e6, 4])),
        changed(|s| s["rectify"]["corners"]["size"] = json!([0, 10])),
        changed(|s| s["blocks"]["width"] = json!(16_385)),
        changed(|s| s["blocks"]["median"] = json!(6)),
        changed(|s| s["blocks"]["mode"] = json!(257)),
        changed(|s| s["blocks"]["only"][0]["ink"] = json!(0)),
        changed(|s| removed(s, &["blocks", "mode"])),
        changed(|s| s["key"]["window"] = json!(0)),
        changed(|s| s["line"]["threshold"] = json!(101)),
        changed(|s| s["spray"]["over"] = json!([-1])),
        changed(|s| s["names"][1] = json!("deep sea")),
        changed(|s| s["names"][1] = json!("paper")),
        changed(|s| s["names"][1] = json!("line")),
        changed(|s| s["names"][1] = json!("a".repeat(65))),
        changed(|s| s["names"][1] = json!("navy\n")),
        changed(|s| s["inks"][1] = json!("#1B2A4A\n")),
        changed(|s| s["curves"]["grid"] = json!(0)),
        changed(|s| s["curves"]["grid"] = json!(257)),
        changed(|s| s["curves"]["decimals"] = json!(5)),
        changed(|s| s["curves"]["tolerance"] = json!(-0.1)),
        changed(|s| s["curves"]["min_area"] = json!(1e13)),
        changed(|s| s["curves"]["coarseness"] = json!(1001)),
        changed(|s| s["curves"]["focus"]["detail"] = json!(0.5)),
        changed(|s| s["curves"]["focus"]["boxes"][0][2] = json!(2e6)),
        changed(|s| s["curves"]["line"]["speck"] = json!(1)),
        changed(|s| s["curves"]["line"]["fill"] = json!("black")),
        changed(|s| s["curves"]["spray"]["least"] = json!(-1)),
        // what one key needs of another
        changed(|s| removed(s, &["names"])),
        changed(|s| s["names"] = Value::Null),
        changed(|s| removed(s, &["key"])),
        changed(|s| {
            s["key"] = Value::Null;
            s["spray"] = Value::Null;
            s["curves"]["spray"] = Value::Null;
        }),
        changed(|s| s["line"] = Value::Null),
        changed(|s| removed(s, &["spray"])),
        // null where kento has a default, not an absence
        changed(|s| s["inks"] = Value::Null),
        changed(|s| s["space"] = Value::Null),
        changed(|s| s["rectify"] = Value::Null),
        changed(|s| s["rectify"]["saturation"] = Value::Null),
        changed(|s| s["blocks"]["only"] = Value::Null),
        changed(|s| s["key"]["smooth"] = Value::Null),
        changed(|s| s["curves"]["decimals"] = Value::Null),
        changed(|s| s["curves"]["coarseness"] = Value::Null),
    ];
    for settings in both {
        assert!(parsed(&settings).is_err(), "kento read {settings}");
        assert!(!validator.is_valid(&settings), "the schema took {settings}");
    }
    // refused by kento alone, as the schema's description says
    let kento_alone = [
        changed(|s| s["names"] = json!(["paper", "navy"])),
        changed(|s| s["blocks"]["only"][0]["ink"] = json!(3)),
        changed(|s| s["spray"]["over"] = json!([3])),
        changed(|s| {
            s["key"]["width"] = json!(10_001);
            s["key"]["height"] = json!(10_000);
        }),
        changed(|s| {
            s["frame"] = json!([4_000_000_000u32, 400]);
            s["curves"]["grid"] = json!(256);
            s["curves"]["decimals"] = json!(4);
        }),
        changed(|s| {
            s["rectify"]["corners"]["points"] = json!([[0, 0], [0, 10], [10, 10], [10, 0]])
        }),
        changed(|s| s["rectify"]["region"] = json!([10, 0, 10, 50])),
        changed(|s| s["curves"]["focus"]["boxes"][0] = json!([10, 0, 0, 10])),
        changed(|s| s["rectify"]["levelled"] = json!([60, 40])),
        changed(|s| s["rectify"]["levelled"] = json!([50.001, 50.004])),
        changed(|s| {
            s["blocks"]["only"] = json!([{"ink": 2, "boxes": []}, {"ink": 2, "boxes": []}])
        }),
        // JSON Schema counts 7.0 an integer, and serde refuses it for one
        changed(|s| s["blocks"]["median"] = json!(7.0)),
    ];
    for settings in kento_alone {
        assert!(parsed(&settings).is_err(), "kento read {settings}");
        assert!(
            validator.is_valid(&settings),
            "the schema refused {settings}"
        );
    }
}

/// The schema at `path` in the settings' schema: keys parted by `.`, `[]` for an array's items.
fn at<'a>(schema: &'a Value, path: &str) -> &'a Value {
    let mut here = schema;
    for part in path.split('.') {
        let (key, items) = (part.trim_end_matches("[]"), part.matches("[]").count());
        here = &here["properties"][key];
        for _ in 0..items {
            here = &here["items"];
        }
    }
    assert!(!here.is_null(), "the schema has nothing at {path}");
    here
}

#[test]
fn the_settings_schema_has_the_parsers_limits() {
    use kento::settings::*;
    let schema = read(&Path::new(ROOT).join("schema/settings.schema.json"));
    let side = f64::from(kento::decode::MOST_SIDE);
    let window = f64::from(kento::settings::MOST_WINDOW);
    let mut limits = vec![
        ("rectify.saturation".to_owned(), 0.0, MOST_SATURATION),
        (
            "rectify.corners.points[][]".to_owned(),
            -MOST_REACH,
            MOST_REACH,
        ),
        ("rectify.corners.size[]".to_owned(), 1.0, side),
        ("blocks.width".to_owned(), 1.0, side),
        ("blocks.height".to_owned(), 1.0, side),
        ("blocks.median".to_owned(), 0.0, window),
        ("blocks.mode".to_owned(), 0.0, window),
        ("key.width".to_owned(), 1.0, side),
        ("key.height".to_owned(), 1.0, side),
        ("key.smooth".to_owned(), 0.0, window),
        ("key.window".to_owned(), 1.0, window),
        ("curves.grid".to_owned(), 1.0, f64::from(MOST_GRID)),
        ("curves.decimals".to_owned(), 0.0, f64::from(MOST_DECIMALS)),
        ("curves.tolerance".to_owned(), 0.0, MOST_TOLERANCE),
        ("curves.min_area".to_owned(), 0.0, MOST_AREA),
        ("curves.coarseness".to_owned(), 0.0, MOST_COARSENESS),
        ("curves.focus.boxes[][]".to_owned(), -MOST_REACH, MOST_REACH),
        ("curves.focus.detail".to_owned(), 1.0, MOST_DETAIL),
    ];
    for over in OVERS {
        for (key, most) in [
            ("tolerance".to_owned(), MOST_TOLERANCE),
            ("min_area".to_owned(), MOST_AREA),
            ("least".to_owned(), MOST_AREA),
            ("speck".to_owned(), MOST_AREA),
        ] {
            limits.push((format!("curves.{over}.{key}"), 0.0, most));
        }
    }
    for (path, least, most) in limits {
        let bounds = at(&schema, &path);
        assert_eq!(bounds["minimum"].as_f64(), Some(least), "{path}");
        assert_eq!(bounds["maximum"].as_f64(), Some(most), "{path}");
    }
    assert_eq!(
        at(&schema, "names[]")["pattern"],
        json!(format!("^[A-Za-z0-9_-]{{1,{MOST_NAME}}}$"))
    );
    assert_eq!(at(&schema, "names[]")["not"]["enum"], json!(OVERS));
}
