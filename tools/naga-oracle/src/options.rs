//! The options naga's tests ask of each back end.

use naga::{
    compact::{compact, KeepUnused},
    valid::{ModuleInfo, ValidationFlags, Validator},
};
use std::{fs, path::Path, process::ExitCode};

/// Every shader in `dir` that `extensions` has, without its extension, in order.
pub fn tests(dir: &Path, extensions: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("readable directory")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| extensions.iter().any(|e| x == *e)))
        .map(|p| p.file_name().unwrap().to_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

/// The options of the test `name`, a file in `dir`, as naga's own tests read them.
#[allow(dead_code, reason = "for the back ends")]
pub fn read(dir: &Path, name: &str) -> naga_test::Parameters {
    let (stem, extension) = name.rsplit_once('.').unwrap();
    naga_test::Input::new(dir.file_name().unwrap().to_str().unwrap(), stem, extension)
        .read_parameters(dir.parent().unwrap().to_str().unwrap())
}

/// Validates `module` as naga's tests do before they hand it to a back end.
#[allow(dead_code, reason = "for the back ends")]
pub fn prepare(module: &mut naga::Module) -> Result<ModuleInfo, String> {
    let validate = |m: &naga::Module| {
        Validator::new(ValidationFlags::all(), naga::valid::Capabilities::all()).validate(m).map_err(|e| format!("{:?}", e.as_inner()))
    };
    validate(module)?;
    compact(module, KeepUnused::No);
    validate(module)
}

fn text_of(path: &Path) -> Option<toml::Value> {
    toml::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn number(v: &toml::Value) -> String {
    match v.as_float().or_else(|| v.as_integer().map(|i| i as f64)) {
        Some(x) if x.is_nan() => "NaN".into(),
        Some(x) => x.to_string(),
        None => v.to_string(),
    }
}

pub fn convert(shaders: &Path, out: &Path) -> ExitCode {
    fs::create_dir_all(out).expect("writable directory");
    for name in tests(shaders, &["wgsl", "vert", "frag", "comp", "spv", "spvasm"]) {
        let toml = shaders.join(&name).with_extension("toml");
        let value: toml::Value = match fs::read_to_string(&toml) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", toml.display())),
            Err(_) => toml::Value::Table(Default::default()),
        };
        let mut value = serde_json::to_value(&value).unwrap();
        // JSON has no NaN, so these numbers go as text.
        if let Some(constants) = text_of(&toml).and_then(|t| t.get("pipeline_constants")?.as_table().cloned()) {
            value["pipeline_constants"] = constants.iter().map(|(k, v)| (k.clone(), number(v).into())).collect::<serde_json::Map<_, _>>().into();
        }
        // An empty list is how one test writes the defaults.
        if value["bounds_check_policies"].is_array() {
            value["bounds_check_policies"] = serde_json::json!({});
        }
        fs::write(out.join(format!("{name}.json")), value.to_string()).expect("writable file");
    }
    ExitCode::SUCCESS
}
