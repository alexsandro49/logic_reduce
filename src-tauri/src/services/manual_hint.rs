use crate::models::{expression::Expr, law::Law, parser::Parser, rewrite::Rewrite};
use crate::services::equivalence::{self, EquivalenceResult};
use serde::Serialize;
use std::{
    collections::{HashSet, VecDeque},
    rc::Rc,
};

const ALTERNATIVES_PER_STATE: usize = 5;
const MAX_ROUTE_STATES: usize = 4096;

#[derive(Debug, Serialize)]
pub struct ManualStepValidation {
    pub equivalence: EquivalenceResult,
    pub law_valid: bool,
    pub hint: String,
}

/// The law belongs to the source row and must explain the transition to the next row.
pub fn verify_step(
    original: &str,
    previous: &str,
    candidate: &str,
    selected_law: &str,
) -> Result<ManualStepValidation, String> {
    let equivalence = equivalence::verify(original, candidate)?;
    let before = Parser::parse(previous)
        .map_err(|error| format!("Expressão do passo anterior inválida: {error}"))?;
    let after = Parser::parse(candidate)?;
    let selected = Law::from_id(selected_law);
    let law_valid = selected.is_some_and(|law| Rewrite::explains_step(&before, &after, law));

    let hint = if !equivalence.equivalent {
        hint_for_expression(&before, selected)
    } else if law_valid {
        String::new()
    } else if let Some(correct) = Law::ALL
        .into_iter()
        .find(|law| Rewrite::explains_step(&before, &after, *law))
    {
        format!(
            "A expressão está correta, mas a lei selecionada está incorreta. Use a lei {}.",
            correct.label()
        )
    } else {
        "A expressão é equivalente, mas a lei selecionada não justifica essa transformação em um passo. Revise a lei e os passos intermediários."
            .into()
    };

    Ok(ManualStepValidation {
        equivalence,
        law_valid,
        hint,
    })
}

#[derive(Debug, Serialize)]
pub struct ManualCompletion {
    pub complete: bool,
    pub next_law: Option<&'static str>,
}

pub fn completion(source: &str) -> Result<ManualCompletion, String> {
    let expression =
        Parser::parse(source).map_err(|error| format!("Expressão final inválida: {error}"))?;
    let next_law = search_routes(&expression, MAX_ROUTE_STATES)
        .simplifying_law
        .map(Law::label);

    Ok(ManualCompletion {
        complete: next_law.is_none(),
        next_law,
    })
}

/// Suggests a law for an already identified, non-equivalent manual attempt.
pub fn for_step(previous: &str, selected_law: &str) -> Result<String, String> {
    let expression = Parser::parse(previous)
        .map_err(|error| format!("Expressão do passo anterior inválida: {error}"))?;
    Ok(hint_for_expression(&expression, Law::from_id(selected_law)))
}

fn hint_for_expression(expression: &Expr, selected: Option<Law>) -> String {
    if let Some(selected) = selected
        && Rewrite::rewrite_using(expression, selected).is_some()
    {
        return format!(
            "A lei {} está correta, mas a expressão está incorreta. Revise a aplicação da lei.",
            selected.label()
        );
    }

    let routes = search_routes(expression, MAX_ROUTE_STATES);
    match routes.simplifying_law.or(routes.first_available_law) {
        Some(law) => format!("Use a lei {}.", law.label()),
        None => "O motor não encontrou uma lei aplicável ao passo anterior. Revise a expressão informada."
            .into(),
    }
}

#[derive(Default)]
struct RouteSearch {
    first_available_law: Option<Law>,
    simplifying_law: Option<Law>,
}

struct RouteState {
    expression: Rc<Expr>,
    first_law: Option<Law>,
    used_simplifying_law: bool,
}

fn search_routes(expression: &Expr, max_states: usize) -> RouteSearch {
    let initial = Rc::new(expression.clone());
    let mut visited = HashSet::from([Rc::clone(&initial)]);
    let mut pending = VecDeque::from([RouteState {
        expression: initial,
        first_law: None,
        used_simplifying_law: false,
    }]);
    let mut routes = RouteSearch::default();
    let mut best_terminal_size = usize::MAX;
    let mut best_terminal_law = None;
    let mut truncated = false;

    while let Some(state) = pending.pop_front() {
        let alternatives = Rewrite::alternatives(&state.expression, ALTERNATIVES_PER_STATE);
        if alternatives.is_empty() && state.used_simplifying_law {
            let size = expression_size(&state.expression);
            // In breadth-first order the first terminal of this size takes the fewest steps.
            if size < best_terminal_size {
                best_terminal_size = size;
                best_terminal_law = state.first_law;
            }
            if size == 1 {
                break;
            }
        }

        for rewrite in alternatives {
            let first_law = state.first_law.unwrap_or(rewrite.law);
            routes.first_available_law.get_or_insert(first_law);
            let simplifies = !is_reordering(rewrite.law);
            if simplifies {
                routes.simplifying_law.get_or_insert(first_law);
            }

            if visited.len() >= max_states {
                truncated |= !visited.contains(&rewrite.e);
                continue;
            }
            let next = Rc::new(rewrite.e);
            if visited.insert(Rc::clone(&next)) {
                pending.push_back(RouteState {
                    expression: next,
                    first_law: Some(first_law),
                    used_simplifying_law: state.used_simplifying_law || simplifies,
                });
            }
        }
    }

    routes.simplifying_law = best_terminal_law.or(routes.simplifying_law);
    if truncated && routes.simplifying_law.is_none() {
        routes.simplifying_law = simplifying_route_after_reordering(expression);
    }
    routes
}

fn is_reordering(law: Law) -> bool {
    matches!(law, Law::Commutativity | Law::Associativity)
}

// Preserve the original completion check if the search budget stopped a route early.
fn simplifying_route_after_reordering(expression: &Expr) -> Option<Law> {
    let mut rewrite = Rewrite::rewrite_once(expression)?;
    let first_law = rewrite.law;
    while is_reordering(rewrite.law) {
        rewrite = Rewrite::rewrite_once(&rewrite.e)?;
    }
    Some(first_law)
}

fn expression_size(expression: &Expr) -> usize {
    match expression {
        Expr::Var(_) | Expr::Const(_) => 1,
        Expr::Not(inner) => 1 + expression_size(inner),
        Expr::Bin(left, _, right) => 1 + expression_size(left) + expression_size(right),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_hint_prefers_a_shorter_route_while_the_automatic_route_stays_the_same() {
        let source = "~((~A + B) & (~B + C))";
        let original = Parser::parse(source).unwrap();
        let (_, steps) = crate::services::boolean_algebra::simplify(original);
        assert_eq!(steps.len(), 9);
        assert_eq!(steps[0].2, Law::Commutativity);

        let attempt = verify_step(source, source, "0", "identity").unwrap();
        assert!(!attempt.equivalence.equivalent);
        assert_eq!(attempt.hint, "Use a lei De Morgan.");
        let status = completion(source).unwrap();
        assert!(!status.complete);
        assert_eq!(status.next_law, Some("De Morgan"));
    }

    #[test]
    fn validates_correct_steps_outside_the_five_suggested_alternatives() {
        let source = "(A + A) ^ (B + B) ^ (C + C) ^ (D + D) ^ (E + E) ^ (F + F)";
        let next = "(A + A) ^ (B + B) ^ (C + C) ^ (D + D) ^ (E + E) ^ F";
        let parsed = Parser::parse(next).unwrap();
        let alternatives = Rewrite::alternatives(&Parser::parse(source).unwrap(), 5);
        assert!(!alternatives.iter().any(|r| r.e == parsed));
        let result = verify_step(source, source, next, "idempotent").unwrap();
        assert!(result.equivalence.equivalent);
        assert!(result.law_valid);
    }

    #[test]
    fn keeps_checking_the_first_route_when_the_state_budget_is_exhausted() {
        let expression =
            Parser::parse("((B + A) ^ (D + C) ^ (F + E) ^ (H + G) ^ (J + I)) & 0").unwrap();
        let routes = search_routes(&expression, 1);
        assert_eq!(routes.simplifying_law, Some(Law::Commutativity));
    }

    #[test]
    fn detects_the_wrong_law_on_row_five_of_the_screenshot() {
        let rows = [
            ("~((~A + B) & (~B + C))", "commutative"),
            ("~((B + ~A) & (~B + C))", "commutative"),
            ("~((B + ~A) & (C + ~B))", "de_morgan"),
            ("~(B + ~A) + ~(C + ~B)", "de_morgan"),
            ("(~B & ~~A) + ~(C + ~B)", "identity"),
            ("(~B & A) + ~(C + ~B)", "commutative"),
            ("(A & ~B) + ~(C + ~B)", "de_morgan"),
            ("(A & ~B) + (~C & ~~B)", "double_negative"),
            ("(A & ~B) + (~C & B)", "commutative"),
            ("(A & ~B) + (B & ~C)", "final"),
        ];
        for (index, pair) in rows.windows(2).enumerate() {
            let result = verify_step(rows[0].0, pair[0].0, pair[1].0, pair[0].1).unwrap();
            assert!(result.equivalence.equivalent, "row {}", index + 1);
            assert_eq!(result.law_valid, index != 4, "row {}", index + 1);
            if index == 4 {
                assert!(result.hint.contains("lei selecionada está incorreta"));
                assert!(result.hint.contains("Use a lei D. Negação"));
                let corrected =
                    verify_step(rows[0].0, pair[0].0, pair[1].0, "double_negative").unwrap();
                assert!(corrected.law_valid);
                assert!(corrected.hint.is_empty());
            }
        }
        assert!(completion(rows.last().unwrap().0).unwrap().complete);
    }

    #[test]
    fn an_applicable_law_must_explain_the_actual_change() {
        let before = "(A & 1) + ~~B";
        let after = "(A & 1) + B";
        let result = verify_step(before, before, after, "identity").unwrap();
        assert!(result.equivalence.equivalent);
        assert!(!result.law_valid);
        assert!(result.hint.contains("Use a lei D. Negação"));

        let result = verify_step("A + (A & B)", "A + (A & B)", "A & B", "absorption").unwrap();
        assert!(!result.equivalence.equivalent);
        assert!(!result.law_valid);
        assert!(result.hint.contains("lei Absorção está correta"));
        assert!(result.hint.contains("expressão está incorreta"));
    }

    #[test]
    fn rejects_skipping_intermediate_laws_and_premature_final_labels() {
        let before = "A & (B + ~B)";
        let result = verify_step(before, before, "A", "complement").unwrap();
        assert!(result.equivalence.equivalent);
        assert!(!result.law_valid);
        assert!(result.hint.contains("passos intermediários"));

        let result = verify_step("~~A", "~~A", "A", "final").unwrap();
        assert!(result.equivalence.equivalent);
        assert!(!result.law_valid);
        assert!(result.hint.contains("Use a lei D. Negação"));
    }

    #[test]
    fn equivalent_partial_results_still_require_simplification() {
        for (source, next_law) in [
            ("A & (B + ~B)", "Complemento"),
            ("A & 1", "Identidade"),
            ("(A & B) + (A & ~B)", "Distributiva"),
            ("~((B + ~A) & (C + ~B))", "De Morgan"),
        ] {
            let status = completion(source).unwrap();
            assert!(!status.complete, "{source}");
            assert_eq!(status.next_law, Some(next_law));
        }
    }

    #[test]
    fn accepts_finished_results_without_requiring_the_automatic_order() {
        for source in ["A", "0", "1", "B + A", "A + (B + C)", "(A & ~B) + (B & ~C)"] {
            let status = completion(source).unwrap();
            assert!(status.complete, "{source}");
            assert!(status.next_law.is_none());
        }
        assert!(
            completion("A &")
                .unwrap_err()
                .contains("Expressão final inválida")
        );
    }

    #[test]
    fn suggests_a_law_from_the_previous_expression() {
        assert_eq!(
            for_step("A + (A & B)", "identity").unwrap(),
            "Use a lei Absorção."
        );
        assert_eq!(for_step("A + 0", "").unwrap(), "Use a lei Identidade.");
        assert_eq!(
            for_step("A & 0", "identity").unwrap(),
            "Use a lei Dominação."
        );
    }

    #[test]
    fn distinguishes_a_correct_law_from_an_incorrect_expression() {
        let message = for_step("A + (A & B)", "absorption").unwrap();
        assert!(message.contains("lei Absorção está correta"));
        assert!(message.contains("expressão está incorreta"));
        assert!(
            for_step("A & 0", "null")
                .unwrap()
                .contains("lei Dominação está correta")
        );
    }

    #[test]
    fn recognizes_valid_laws_beyond_the_automatic_first_choice() {
        // The automatic engine would reorder B + ~A before applying De Morgan.
        for (previous, selected_law) in [
            ("~(B + ~A)", "de_morgan"),
            ("(B + A) & 1", "identity"),
            ("A + B", "commutative"),
            ("(A + B) + C", "associative"),
            ("A & (B + C)", "distributive"),
        ] {
            assert!(
                for_step(previous, selected_law)
                    .unwrap()
                    .contains("está correta"),
                "{previous}"
            );
        }
    }

    #[test]
    fn does_not_invent_a_law_for_an_irreducible_expression() {
        assert!(
            for_step("A", "absorption")
                .unwrap()
                .contains("não encontrou uma lei")
        );
        assert!(
            for_step("A ^ A", "complement")
                .unwrap()
                .contains("não encontrou uma lei")
        );
        assert!(
            for_step("A &", "identity")
                .unwrap_err()
                .contains("passo anterior inválida")
        );
    }
}
