use crate::models::notation;
use crate::models::parser;
use crate::services::boolean_algebra;
use crate::services::manual_hint;

use serde::Serialize;

#[derive(Serialize, Debug)]
pub struct Step {
    law_name: String,
    after_law: String,
}

#[tauri::command]
pub async fn manual_completion(source: String) -> Result<manual_hint::ManualCompletion, String> {
    tauri::async_runtime::spawn_blocking(move || manual_hint::completion(&source))
        .await
        .map_err(|error| format!("Não foi possível verificar a conclusão: {error}"))?
}

#[tauri::command]
pub async fn manual_step_hint(previous: String, selected_law: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || manual_hint::for_step(&previous, &selected_law))
        .await
        .map_err(|error| format!("Não foi possível sugerir o próximo passo: {error}"))?
}

#[tauri::command]
pub fn simplify_helper(
    source: &str,
    notation: Option<String>,
) -> Result<(String, Vec<Step>), String> {
    let n = notation
        .as_deref()
        .map(notation::parse_notation)
        .transpose()?
        .unwrap_or(notation::Notation::Default);
    let mut steps_result: Vec<Step> = Vec::new();

    match parser::Parser::parse(&source) {
        Ok(parsed) => {
            let (result, steps) = boolean_algebra::simplify(parsed);

            for (_, after, _, desc) in steps {
                steps_result.push(Step {
                    law_name: String::from(desc),
                    after_law: boolean_algebra::format(&after, None, false, n),
                });
            }
            Ok((
                boolean_algebra::format(&result, None, false, n),
                steps_result,
            ))
        }
        Err(error) => Err(format!("Expressão inválida: {error}")),
    }
}
