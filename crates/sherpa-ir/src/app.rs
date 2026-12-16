//! `app.ts`, as far as `ir check` needs it: which form each target delivers a composition as, and its problems.

use crate::js::*;
use crate::workspace::{IrFile, Workspace};
use serde_json::Value as Json;
use sherpa_yaml::document::SourceDocument;
use std::path::Path as FsPath;

/// eemeli's `parse(text) ?? {}`: a YAML error throws through.
fn parse_plain(path: &FsPath) -> Result<Json, String> {
    let doc = SourceDocument::parse(&read_text(path)?)?;
    if let Some(d) = doc.diagnostics().first() {
        return Err(format!("YAMLParseError: {}", text(d.get("message"))));
    }
    Ok(if doc.value.is_null() {
        Json::Object(Obj::new())
    } else {
        doc.value
    })
}

/// `briefOf`.
pub fn brief_of(ws: &Workspace, composition: &IrFile) -> Result<Option<String>, String> {
    let Some(Json::String(log)) = composition.get("log").filter(|v| truthy(Some(v))) else {
        return Ok(None);
    };
    let log_path = ws.dir().join("decisions").join(format!("{log}.yaml"));
    let from_log = if log_path.exists() {
        at(&parse_plain(&log_path)?, "brief").cloned()
    } else {
        None
    };
    let id = match from_log {
        Some(Json::String(s)) => s,
        _ => log.clone(),
    };
    Ok(ws
        .dir()
        .join("briefs")
        .join(format!("{id}.brief.yaml"))
        .exists()
        .then_some(id))
}

/// `briefDelivery`, as the target's form.
fn brief_delivery(
    ws: &Workspace,
    brief: Option<&str>,
    target: &str,
) -> Result<Option<Json>, String> {
    let Some(brief) = brief else { return Ok(None) };
    let path = ws.dir().join("briefs").join(format!("{brief}.brief.yaml"));
    if !path.exists() {
        return Ok(None);
    }
    let data = parse_plain(&path)?;
    let mut found = None;
    for e in arr(at(&data, "delivery")) {
        if text(at(e, "target")) == target {
            found = Some(at(e, "form").cloned().unwrap_or(Json::Null));
        }
    }
    Ok(found)
}

/// `deliveryChoiceProblems`.
pub fn delivery_choice_problems(ws: &Workspace) -> Result<Vec<Diagnostic>, String> {
    let mut out = Vec::new();
    for file in ws.files.iter().filter(|f| f.kind == "composition") {
        for target in arr(get(file.get("app"), "targets")) {
            let target = text(Some(target));
            let brief_id = brief_of(ws, file)?;
            let brief = brief_delivery(ws, brief_id.as_deref(), &target)?;
            let config = get(get(ws.config.as_ref(), "delivery"), &target).cloned();
            let brief = brief.filter(|b| truthy(Some(b)));
            let config = config.filter(|c| truthy(Some(c)));
            let form = config
                .clone()
                .or(brief.clone())
                .unwrap_or(Json::String("app".into()));
            let source = if config.is_some() {
                "config"
            } else if brief.is_some() {
                "brief"
            } else {
                "default"
            };
            if let (Some(b), Some(c)) = (&brief, &config)
                && b != c
            {
                out.push(Diagnostic::at_start(
                    ".sherpa/config.yaml",
                    "delivery/mismatch",
                    format!(
                        "delivery.{target} is {}, and the brief {} approved at G1 says {}: the config cannot change what G1 approved; a new choice is a new version of the brief, through G1",
                        text(Some(c)),
                        brief_id.clone().unwrap_or_else(|| "undefined".into()),
                        text(Some(b))
                    ),
                ));
            }
            let Some(pack) = ws.pack(&target) else {
                continue;
            };
            let Some(deliver) = at(&pack.manifest, "deliver").filter(|d| truthy(Some(d))) else {
                continue;
            };
            let form_s = text(Some(&form));
            if source != "default" && !truthy(at(deliver, &form_s)) {
                out.push(Diagnostic::at_start(
                    &file.path,
                    "delivery/unsupported",
                    format!(
                        "{} is delivered on {target} as {} ({source}), and the pack {target} does not offer that form (deliver.{form_s})",
                        file.id,
                        if form_s == "app" { "an app" } else { "a library" }
                    ),
                ));
            }
        }
    }
    Ok(out)
}
