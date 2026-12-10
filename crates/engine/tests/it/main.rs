//! Behaviour of the engine: the script language, linear systems and diagram simulation.

use octavecraft_engine::diagram::{self, Diagram, Kind, Port};
use octavecraft_engine::mlang::{Interp, Value};
use octavecraft_engine::sim;

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    if let Err(e) = it.run(src) {
        panic!("script failed: {e}\n{src}");
    }
    it
}

fn num(it: &Interp, name: &str) -> Vec<f64> {
    match it.vars.get(name) {
        Some(Value::Num(m)) => m.data.clone(),
        other => panic!("{name} is {other:?}"),
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * (1.0 + b.abs())
}

#[test]
fn matrix_literals_split_on_spaces_only_between_values() {
    let it = run("a = [1 -2]; b = [1 - 2]; c = [1, 2; 3 4]; d = [a' a'];");
    assert_eq!(num(&it, "a").len(), 2);
    assert_eq!(num(&it, "b").len(), 1);
    assert_eq!(num(&it, "c"), vec![1.0, 3.0, 2.0, 4.0]);
    assert_eq!(num(&it, "d").len(), 4);
}

#[test]
fn matrix_algebra_inverts_back_to_identity() {
    let it = run("A = [4 7; 2 6]; B = A * inv(A);");
    let b = num(&it, "B");
    assert!(close(b[0], 1.0) && close(b[3], 1.0) && b[1].abs() < 1e-12 && b[2].abs() < 1e-12);
}

#[test]
fn loops_indexing_and_growth() {
    let it = run("s = 0; for k = 1:10, s = s + k; end; v = []; v(3) = 5; w = 1:5; w(end) = []; i = 0; while i < 3; i = i + 1; end");
    assert_eq!(num(&it, "s"), vec![55.0]);
    assert_eq!(num(&it, "v"), vec![0.0, 0.0, 5.0]);
    assert_eq!(num(&it, "w").len(), 4);
    assert_eq!(num(&it, "i"), vec![3.0]);
}

#[test]
fn logical_masks_select_elements() {
    let it = run("x = [5 1 7 3]; y = x(x > 2); n = numel(find(x < 4));");
    assert_eq!(num(&it, "y"), vec![5.0, 7.0, 3.0]);
    assert_eq!(num(&it, "n"), vec![2.0]);
}

#[test]
fn printing_follows_semicolons() {
    let mut it = Interp::new();
    it.run("a = 3;").unwrap_or_else(|e| panic!("{e}"));
    assert!(it.take_output().is_empty());
    it.run("a = 3").unwrap_or_else(|e| panic!("{e}"));
    assert!(it.take_output().contains("a = 3"));
    it.run("fprintf('%d-%0.2f\\n', 7, 1.5)").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(it.take_output(), "7-1.50\n");
}

#[test]
fn errors_name_the_line() {
    let mut it = Interp::new();
    let e = it.run("a = 1;\nb = nope + 1;").unwrap_err();
    assert!(e.contains("line 2"), "{e}");
}

#[test]
fn endless_loops_stop() {
    let mut it = Interp::new();
    assert!(it.run("while true, end").is_err());
}

#[test]
fn plot_makes_a_figure_and_hold_adds_to_it() {
    let it = run("x = 0:0.1:1; plot(x, x.^2); hold on; plot(x, x, 'r--'); title('t')");
    assert_eq!(it.figures.len(), 1);
    assert_eq!(it.figures[0].series.len(), 2);
    let it = run("plot([1 2 3]); plot([3 2 1])");
    assert_eq!(it.figures[0].series.len(), 1);
}

#[test]
fn polynomial_roots_multiply_back() {
    let it = run("r = roots([1 -6 11 -6]); p = poly(r);");
    let p = num(&it, "p");
    for (a, b) in p.iter().zip([1.0, -6.0, 11.0, -6.0]) {
        assert!(close(*a, b), "{p:?}");
    }
}

#[test]
fn first_order_step_response_reaches_63_percent_at_tau() {
    let it = run("[y, t] = step(1, [2 1], 10);");
    let y = num(&it, "y");
    let t = num(&it, "t");
    let k = t.iter().position(|v| *v >= 2.0).unwrap_or(0);
    assert!((y[k] - (1.0 - (-1.0f64).exp())).abs() < 1e-3, "{}", y[k]);
    assert!(y[y.len() - 1] > y[k]);
}

#[test]
fn diagram_matches_the_closed_form_and_fills_the_workspace() {
    let d = diagram::examples().into_iter().find(|d| d.name == "primer_orden").unwrap_or_default();
    let mut it = Interp::new();
    let res = sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{e}"));
    let y = &res.scopes[0].signals[0];
    // 1/(2s+1) after a unit step at t = 1: y(t) = 1 - exp(-(t-1)/2).
    for (i, t) in res.t.iter().enumerate().step_by(50) {
        let exact = if *t < 1.0 { 0.0 } else { 1.0 - (-(t - 1.0) / 2.0).exp() };
        assert!((y[i] - exact).abs() < 0.02, "t={t} y={} exact={exact}", y[i]);
    }
    assert!(it.vars.contains_key("t_sim") && it.vars.contains_key("Scope1"));
}

#[test]
fn workspace_variables_drive_block_parameters() {
    let mut d = Diagram::default();
    let c = d.add(Kind::Constant, [0.0, 0.0]);
    let g = d.add(Kind::Gain, [100.0, 0.0]);
    let s = d.add(Kind::Scope, [200.0, 0.0]);
    if let Some(b) = d.block_mut(g) {
        b.params = vec!["2*K".into()];
    }
    d.connect(Port { block: c, port: 0 }, Port { block: g, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: g, port: 0 }, Port { block: s, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    let mut it = Interp::new();
    assert!(sim::simulate(&d, &mut it).is_err(), "K is not defined yet");
    it.run("K = 3;").unwrap_or_else(|e| panic!("{e}"));
    let res = sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{e}"));
    assert!(res.scopes[0].signals[0].iter().all(|v| *v == 6.0));
}

#[test]
fn feedback_loop_settles_and_algebraic_loop_is_refused() {
    let d = diagram::examples().into_iter().find(|d| d.name == "lazo_pid").unwrap_or_default();
    let mut it = Interp::new();
    let res = sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{e}"));
    let y = &res.scopes[0].signals[0];
    assert!((y[y.len() - 1] - 1.0).abs() < 0.02, "integral action removes the error: {}", y[y.len() - 1]);

    let mut d = Diagram::default();
    let sum = d.add(Kind::Sum, [0.0, 0.0]);
    let c = d.add(Kind::Constant, [0.0, 0.0]);
    let g = d.add(Kind::Gain, [0.0, 0.0]);
    let _ = d.connect(Port { block: c, port: 0 }, Port { block: sum, port: 0 });
    let _ = d.connect(Port { block: sum, port: 0 }, Port { block: g, port: 0 });
    let _ = d.connect(Port { block: g, port: 0 }, Port { block: sum, port: 1 });
    let e = sim::simulate(&d, &mut it).unwrap_err();
    assert!(e.message.contains("algebraic loop"));
}

#[test]
fn mass_spring_oscillates_toward_rest() {
    let d = diagram::examples().into_iter().find(|d| d.name == "masa_muelle").unwrap_or_default();
    let mut it = Interp::new();
    let res = sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{e}"));
    let x = &res.scopes[0].signals[0];
    let peak = x.iter().fold(0.0f64, |a, v| a.max(*v));
    assert!(peak > 0.5, "overshoots the static deflection F/k = 0.5");
    assert!((x[x.len() - 1] - 0.5).abs() < peak - 0.5);
}

#[test]
fn diagrams_round_trip_through_json() {
    for d in diagram::examples() {
        let back = Diagram::from_json(&d.to_json().unwrap_or_default()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(back, d);
    }
}

#[test]
fn unconnected_input_names_its_block() {
    let mut d = Diagram::default();
    let g = d.add(Kind::Gain, [0.0, 0.0]);
    let mut it = Interp::new();
    let e = sim::simulate(&d, &mut it).unwrap_err();
    assert_eq!(e.block, Some(g));
}

#[test]
fn hostile_scripts_fail_without_panicking() {
    for src in
        ["[", "]", "a(", "1 +", "x = [1 2; 3]", "a(0)", "end", "'abc", "for", "if 1", "[1 2](1)", "zeros(-1)", "1:1e12", "a = 1; a(2,2,2)", "..."]
    {
        let mut it = Interp::new();
        let _ = it.run(src);
    }
}
