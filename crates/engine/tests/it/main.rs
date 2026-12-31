//! Behaviour of the engine: the script language, linear systems and diagram simulation.

use jeralab_engine::diagram::{self, Diagram, Kind, Port};
use jeralab_engine::mlang::{Interp, Value};
use jeralab_engine::sim;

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
    assert_eq!(it.figures[0].axes[0].1.series.len(), 2);
    let it = run("plot([1 2 3]); plot([3 2 1])");
    assert_eq!(it.figures[0].axes[0].1.series.len(), 1);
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

// ----- the control toolbox, complex numbers and the rest of the language -----

fn text(src: &str) -> String {
    let mut it = Interp::new();
    if let Err(e) = it.run(src) {
        panic!("script failed: {e}\n{src}");
    }
    it.take_output()
}

fn val(it: &Interp, name: &str) -> f64 {
    num(it, name)[0]
}

#[test]
fn complex_numbers_round_trip_and_leave_the_reals_only_when_needed() {
    let it = run("z = (3 + 4i) * (1 - 2j); a = abs(3+4i); r = sqrt(-4); back = real(r)^2 + imag(r)^2; p = (1i)^2;");
    assert!(close(val(&it, "a"), 5.0));
    assert!(close(val(&it, "back"), 4.0));
    assert!(matches!(it.vars.get("p"), Some(Value::Num(_))), "i² is real again");
    assert!(matches!(it.vars.get("z"), Some(Value::Cplx(_))));
}

#[test]
fn transfer_functions_combine_and_close_the_loop() {
    let it = run("s = tf('s'); G = 1/(s+1); T = feedback(G*10, 1); k = dcgain(T); p = pole(T); [n, d] = tfdata(T, 'v');");
    assert!(close(val(&it, "k"), 10.0 / 11.0));
    assert!(close(val(&it, "p"), -11.0));
    assert_eq!(num(&it, "d"), vec![1.0, 11.0]);
}

#[test]
fn zero_order_hold_matches_the_textbook_formula() {
    // 1/(s+a) with ZOH at T: (1 - e^{-aT})/a / (z - e^{-aT})
    let it = run("Gd = c2d(tf(1, [1 2]), 0.1); [n, d] = tfdata(Gd, 'v');");
    let e = (-0.2f64).exp();
    let n = num(&it, "n");
    let d = num(&it, "d");
    assert!(close(n[n.len() - 1] / d[0], (1.0 - e) / 2.0), "{n:?} {d:?}");
    assert!(close(d[1] / d[0], -e));
}

#[test]
fn tustin_and_back_is_the_identity() {
    let it = run("G = tf([1 3], [1 4 8]); Gd = c2d(G, 0.05, 'tustin'); Gc = d2c(Gd, 'tustin'); [n, d] = tfdata(Gc, 'v');");
    let d = num(&it, "d");
    assert!(close(d[1] / d[0], 4.0) && close(d[2] / d[0], 8.0), "{d:?}");
}

#[test]
fn zoh_and_back_is_the_identity() {
    let it = run("G = ss([0 1; -2 -3], [0; 1], [1 0], 0); Gd = c2d(G, 0.1); Gc = d2c(Gd); p = sort(real(pole(Gc)));");
    let p = num(&it, "p");
    assert!(close(p[0], -2.0) && close(p[1], -1.0), "{p:?}");
}

#[test]
fn a_whole_sample_delay_becomes_z_to_the_minus_d() {
    let it = run("G = tf(1, [1 1], 'InputDelay', 0.3); Gd = c2d(G, 0.1); n = order(Gd);");
    assert!(close(val(&it, "n"), 4.0), "one pole plus three samples of delay");
}

#[test]
fn step_response_overshoot_follows_the_damping() {
    // ζ = 0.5: overshoot e^{-πζ/√(1-ζ²)} ≈ 16.3 %
    let it = run("G = tf(4, [1 2 4]); S = stepinfo(G); o = S.Overshoot; ts = S.SettlingTime;");
    assert!((val(&it, "o") - 16.3).abs() < 0.3, "{}", val(&it, "o"));
    assert!(val(&it, "ts") > 3.0 && val(&it, "ts") < 4.5);
}

#[test]
fn margins_of_a_third_order_loop() {
    let it = run("[gm, pm, wg, wp] = margin(tf(10, [1 6 11 6]));");
    assert!(close(val(&it, "gm"), 6.0));
    assert!((val(&it, "wg") - 11f64.sqrt()).abs() < 1e-3);
    assert!((val(&it, "pm") - 90.0).abs() < 0.5);
}

#[test]
fn pole_placement_and_lqr_stabilise() {
    let it = run(
        "A = [0 1; 2 -1]; B = [0; 1]; K = place(A, B, [-3 -4]); e = sort(real(eig(A - B*K))); [K2, S, e2] = lqr(A, B, eye(2), 1); m = max(real(e2));",
    );
    let e = num(&it, "e");
    assert!(close(e[0], -4.0) && close(e[1], -3.0), "{e:?}");
    assert!(val(&it, "m") < 0.0);
}

#[test]
fn state_space_and_transfer_function_agree() {
    let it = run("[A, B, C, D] = tf2ss([1 2], [1 5 6]); [n, d] = ss2tf(A, B, C, D);");
    assert_eq!(num(&it, "d"), vec![1.0, 5.0, 6.0]);
    let n = num(&it, "n");
    assert!(close(n[1], 1.0) && close(n[2], 2.0), "{n:?}");
}

#[test]
fn plots_go_where_subplot_puts_them() {
    let it = run("subplot(2,1,1); plot(1:3); subplot(2,1,2); semilogx([1 10 100], [1 2 3]); bode(tf(1,[1 1])); rlocus(tf(1,[1 2 0]));");
    let f = &it.figures[0];
    assert_eq!((f.rows, f.cols), (1, 1), "rlocus replaces the figure");
    assert!(f.axes[0].1.equal && f.axes[0].1.series.len() >= 3);
    let it = run("bode(tf(1,[1 1]))");
    assert_eq!(it.figures[0].axes.len(), 2);
    assert!(it.figures[0].axes.iter().all(|(_, a)| a.xlog));
}

#[test]
fn functions_handles_structs_cells_and_control_flow() {
    let src = "function y = sq(x)\n  y = x.^2;\nend\nf = @(t) 2*t + 1;\na = sq(3) + f(1);\ns.k = 5; s.name = 'x'; b = s.k;\nc = {1, 'dos', [3 4]}; d = c{3}(2);\nswitch 'b'\n  case {'a','b'}\n    e = 1;\n  otherwise\n    e = 2;\nend\ntry\n  error('boom');\ncatch err\n  m = err.message;\nend\n[t, y] = ode45(@(t, y) -y, [0 1], 1); yend = y(end);\nr = fzero(@(x) x^2 - 2, [0 2]);\nq = integral(@(x) x.^2, 0, 3);";
    let it = run(src);
    assert!(close(val(&it, "a"), 12.0));
    assert!(close(val(&it, "b"), 5.0));
    assert!(close(val(&it, "d"), 4.0));
    assert!(close(val(&it, "e"), 1.0));
    assert!(matches!(it.vars.get("m"), Some(Value::Str(s)) if s == "boom"));
    assert!((val(&it, "yend") - (-1f64).exp()).abs() < 1e-3);
    assert!((val(&it, "r") - 2f64.sqrt()).abs() < 1e-9);
    assert!((val(&it, "q") - 9.0).abs() < 1e-6);
}

#[test]
fn laplace_pairs_and_their_inverses() {
    let out = text("syms t s\nF = laplace(exp(-2*t)*sin(3*t))\nf = ilaplace(1/(s^2 + 3*s + 2))\ng = ilaplace(1/(s*(s+1)^2))");
    assert!(out.contains("3/(s^2 + 4*s + 13)"), "{out}");
    assert!(out.contains("exp(-t) - exp(-2*t)"), "{out}");
    assert!(out.contains("-t*exp(-t) - exp(-t) + 1"), "{out}");
}

#[test]
fn z_transform_pairs_and_their_inverses() {
    let out = text("syms k z\nX = ztrans(0.5^k, k, z)\nx = iztrans(z/((z-1)*(z-0.5)), z, k)");
    assert!(out.contains("z/(z - 1/2)"), "{out}");
    assert!(out.contains("-2*(1/2)^k + 2"), "{out}");
}

#[test]
fn symbolic_calculus_and_algebra() {
    let out = text(
        "syms x s\nd = diff(x^3 + sin(x), x)\nI = int(x*exp(-x), x, 0, inf)\nP = partfrac((s+3)/((s+1)*(s+2)))\nF = factor(s^3 + 6*s^2 + 11*s + 6)\nc = sym2poly(expand((s+1)^2))",
    );
    assert!(out.contains("3*x^2 + cos(x)") || out.contains("cos(x) + 3*x^2"), "{out}");
    assert!(out.contains("I =\n\n  1\n"), "{out}");
    assert!(out.contains("2/(s + 1) - 1/(s + 2)"), "{out}");
    assert!(out.contains("(s + 1)") && out.contains("(s + 2)") && out.contains("(s + 3)"), "{out}");
    assert!(out.contains("1   2   1"), "{out}");
}

#[test]
fn a_discrete_controller_holds_its_output_between_samples() {
    let d = diagram::examples().into_iter().find(|d| d.name == "control_digital").unwrap_or_default();
    let mut it = Interp::new();
    let res = sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{e}"));
    let u = &res.scopes[0].signals[1];
    let y = &res.scopes[0].signals[0];
    // Between samples (every 0.1 s = 20 steps) the controller output doesn't move.
    assert!((u[21] - u[39]).abs() < 1e-12 && (u[39] - u[40]).abs() > 1e-6, "{} {} {}", u[21], u[39], u[40]);
    assert!((y[y.len() - 1] - 1.0).abs() < 0.02, "the integral action removes the error");
}

#[test]
fn lti_block_takes_a_system_from_the_workspace() {
    let mut d = Diagram::default();
    let s = d.add(Kind::Step, [0.0, 0.0]);
    let g = d.add(Kind::LtiSystem, [100.0, 0.0]);
    let sc = d.add(Kind::Scope, [200.0, 0.0]);
    if let Some(b) = d.block_mut(s) {
        b.params = vec!["0".into(), "0".into(), "1".into()];
    }
    if let Some(b) = d.block_mut(g) {
        b.params = vec!["G".into()];
    }
    let _ = d.connect(Port { block: s, port: 0 }, Port { block: g, port: 0 });
    let _ = d.connect(Port { block: g, port: 0 }, Port { block: sc, port: 0 });
    let mut it = Interp::new();
    it.run("G = tf(2, [1 1]);").unwrap_or_else(|e| panic!("{e}"));
    let res = sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{e}"));
    let y = &res.scopes[0].signals[0];
    assert!((y[y.len() - 1] - 2.0).abs() < 0.01);
}

#[test]
fn compound_assignment_and_end_inside_brackets() {
    let mut it = Interp::new();
    it.run("k = 1; k += 4; k *= 2; k++; A = [1 2 3; 4 5 6]; b = A(2, [1 end]);").unwrap();
    assert_eq!(num(&it, "k"), [11.0]);
    let Value::Num(b) = &it.vars["b"] else { panic!("b is not numeric") };
    assert_eq!(b.data, [4.0, 6.0]);
}

#[test]
fn a_delay_inside_a_loop_is_approximated_and_said() {
    let mut it = Interp::new();
    it.run("s = tf('s'); T = feedback(exp(-0.5*s)/(s+1), 1); k = dcgain(T);").unwrap();
    assert!((num(&it, "k")[0] - 0.5).abs() < 1e-6);
    assert!(it.take_output().contains("warning"));
}

#[test]
fn pid_builds_the_parallel_form() {
    let mut it = Interp::new();
    it.run("C = pid(2, 1, 0.5); [n, d] = tfdata(C, 'v'); r = routh([1 2 3 4 5]); [X, L] = care([0 1; -1 -2], [0; 1], eye(2), 1); h = norm(tf(1, [1 2 1]), inf);").unwrap();
    let Value::Num(n) = &it.vars["n"] else { panic!("n is not numeric") };
    assert_eq!(n.data, [0.5, 2.0, 1.0]);
    let Value::Num(r) = &it.vars["r"] else { panic!("r is not numeric") };
    assert!(r.get(3, 0) < 0.0, "the Routh table of an unstable polynomial changes sign");
    assert!((num(&it, "h")[0] - 1.0).abs() < 1e-4);
}

#[test]
fn saved_variables_come_back() {
    let dir = std::env::temp_dir().join(format!("jeralab-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut it = Interp::new();
    it.data_dir = Some(dir.clone());
    it.run("x = [1 2; 3 4.5]; name = 'hola'; save prueba; clear x name; load prueba").unwrap();
    let Value::Num(x) = &it.vars["x"] else { panic!("x is not numeric") };
    assert_eq!(x.data, [1.0, 3.0, 2.0, 4.5]);
    assert!(matches!(&it.vars["name"], Value::Str(s) if s == "hola"));
    // A file never leaves the folder, whatever its name says.
    it.run("save ../fuera x").unwrap();
    assert!(dir.join("fuera.mat").exists());
    std::fs::remove_dir_all(&dir).ok();
}

fn shown(it: &Interp, name: &str) -> String {
    it.vars.get(name).map(ToString::to_string).unwrap_or_default()
}

#[test]
fn distributions_and_tests_match_the_tables() {
    let it = run(
        "a = normcdf(1.96); b = norminv(0.975); c = tinv(0.975, 9); d = chi2inv(0.95, 3); e = finv(0.95, 3, 10); f = binopdf(3, 10, 0.2); g = poisscdf(2, 4); x = [2 4 4 5 7 8]; [h, p] = ttest(x, 4); q = prctile(x, 50); r = corrcoef(1:5, [2.1 3.9 6.2 7.8 10.1]);",
    );
    for (name, want) in
        [("a", 0.975), ("b", 1.96), ("c", 2.2622), ("d", 7.8147), ("e", 3.7083), ("f", 0.2013), ("g", 0.2381), ("p", 0.3144), ("q", 4.5)]
    {
        assert!((num(&it, name)[0] - want).abs() < 2e-4, "{name} = {} and not {want}", num(&it, name)[0]);
    }
    assert!((num(&it, "r")[1] - 0.9987).abs() < 1e-4);
}

#[test]
fn linear_programs_reach_the_best_corner() {
    let it = run("x = linprog([-1 -1], [1 2; 3 1], [4; 6]); y = linprog([-1; -2], [1 1; 1 -1], [4; 2], [], [], [0; 0]);");
    assert!(close(num(&it, "x")[0], 1.6) && close(num(&it, "x")[1], 1.2));
    assert!(close(num(&it, "y")[0], 0.0) && close(num(&it, "y")[1], 4.0));
}

#[test]
fn a_two_link_arm_goes_there_and_back() {
    let it = run(
        "L(1) = Link([0 0 1 0]); L(2) = Link([0 0 1 0]); r = SerialLink(L, 'name', '2R'); T = r.fkine([0 pi/2]); q = r.ikine(T, 'q0', [0 1], 'mask', [1 1 0 0 0 0]); J = r.jacob0([0 pi/2]); R = rotz(90, 'deg'); a = tr2rpy(rpy2tr(0.1, 0.2, 0.3)); [s, sd] = jtraj([0 0], [1 2], 11);",
    );
    let t = num(&it, "T");
    // Column-major: the tool is at (1, 1, 0), turned a quarter about z.
    assert!(close(t[12], 1.0) && close(t[13], 1.0) && close(t[0], 0.0) && close(t[1], 1.0));
    let q = num(&it, "q");
    assert!(q[0].abs() < 1e-6 && (q[1] - std::f64::consts::FRAC_PI_2).abs() < 1e-6);
    assert_eq!(num(&it, "J")[..2], [-1.0, 1.0]);
    assert!(close(num(&it, "R")[1], 1.0));
    assert!(close(num(&it, "a")[0], 0.1) && close(num(&it, "a")[2], 0.3));
    let s = num(&it, "s");
    assert!(close(s[10], 1.0) && close(s[21], 2.0) && close(s[5], 0.5));
}

#[test]
fn the_puma_reaches_the_pose_its_inverse_is_asked_for() {
    let it = run("mdl_puma560; T = p560.fkine(qn); q = p560.ikine(T); e = norm(p560.fkine(q) - T); z = p560.fkine(qz);");
    assert!(num(&it, "e")[0] < 1e-6);
    assert!((num(&it, "z")[12] - 0.4521).abs() < 1e-4);
}

#[test]
fn differential_equations_and_symbolic_matrices() {
    let it = run(
        "syms t y(t) x s; a = dsolve(diff(y,t) == -2*y, y(0) == 1); b = dsolve(diff(y,t) == -2*y); Dy = diff(y,t); c = dsolve(diff(y,t,2) + 3*diff(y,t) + 2*y == 1, y(0) == 0, Dy(0) == 0); c1 = double(subs(c, t, 50)); syms u v; H = hessian(u^2*v + v^3, [u v]); h = H(2,2); A = [0 1; -2 -3]; P = inv(s*eye(2) - A); p = P(1,2); F = fourier(exp(-t^2));",
    );
    assert_eq!(shown(&it, "a"), "exp(-2*t)");
    assert_eq!(shown(&it, "b"), "C1*exp(-2*t)");
    assert!(close(num(&it, "c1")[0], 0.5));
    assert_eq!(shown(&it, "h"), "6*v");
    assert_eq!(shown(&it, "p"), "1/(s^2 + 3*s + 2)");
    assert!(shown(&it, "F").contains("sqrt(pi)"));
}

#[test]
fn an_automatic_pi_removes_the_steady_error() {
    let it = run("G = tf(10, [1 3 2]); C = pidtune(G, 'PI'); T = feedback(C*G, 1); k = dcgain(T); ok = isstable(T); [Gm, Pm] = margin(C*G);");
    assert!(close(num(&it, "k")[0], 1.0) && num(&it, "ok")[0] == 1.0);
    assert!((num(&it, "Pm")[0] - 60.0).abs() < 8.0, "phase margin {}", num(&it, "Pm")[0]);
}

#[test]
fn input_takes_its_answers_in_order_and_asks_when_there_are_none() {
    let mut it = Interp::new();
    it.input_answers = ["3".to_string(), "[1 2]".to_string()].into_iter().collect();
    it.run("a = input('a: '); b = input('b: ');").unwrap();
    assert_eq!(num(&it, "a"), [3.0]);
    assert_eq!(num(&it, "b"), [1.0, 2.0]);
    let err = it.run("c = input('c: ');").unwrap_err();
    assert!(err.contains(jeralab_engine::mlang::interp::INPUT_MARK) && err.ends_with("c: "));
}

#[test]
fn a_model_runs_from_a_script() {
    let it = run("out = sim('lazo_pid', 'StopTime', '5'); t = out.tout; y = out.simout; n = numel(t);");
    assert!(num(&it, "n")[0] > 10.0 && close(*num(&it, "t").last().unwrap(), 5.0));
    assert_eq!(num(&it, "y").len() % num(&it, "t").len(), 0);
}

#[test]
fn transposed_direct_form_ii_model_matches_its_transfer_function() {
    // H(z) = 0.5/(z² − z + 0.5) built from delays, gains and sums, next to the same H(z) as one
    // block: at every sample both give the step response 0, 0, 0.5, 1, 1.25, 1.25, 1.125…
    let it = run("out = sim('ep2_directa_ii_t'); t = out.tout; Y = out.simout; \
                  k = zeros(1, 9); for n = 0:8, k(n+1) = find(t >= n + 0.05, 1); end; \
                  a = Y(k, 1)'; b = Y(k, 2)';");
    let want = [0.0, 0.0, 0.5, 1.0, 1.25, 1.25, 1.125, 1.0, 0.9375];
    for (i, w) in want.iter().enumerate() {
        assert!(close(num(&it, "a")[i], *w) && close(num(&it, "b")[i], *w), "sample {i}");
    }
}

#[test]
fn transforms_and_equations_take_letters_as_coefficients() {
    let it = run(
        "syms a b c w t s x n z wn zeta K; f1 = laplace(exp(-a*t)); f2 = laplace(sin(w*t)); g1 = ilaplace(1/(s+a)); g2 = ilaplace(w/(s^2+w^2)); z1 = ztrans(a^n); r = solve(a*x + b == 0, x); q = int(a*x^2 + b, x); e = int(exp(-a*t), t); y = ilaplace(wn^2/(s*(s^2 + 2*zeta*wn*s + wn^2))); yv = double(subs(subs(subs(y, wn, 2), zeta, 0.5), t, 1)); [ys, ts] = step(tf(4, [1 2 4]), 0:0.5:1); h = ilaplace(1/((s+a)*(s+b))); hv = double(subs(subs(subs(h, a, 1), b, 3), t, 0.7)); rr = solve(a*x^2 + b*x + c, x); r1 = double(subs(subs(subs(rr(1), a, 1), b, -3), c, 2));",
    );
    assert_eq!(shown(&it, "f1"), "1/(s + a)");
    assert_eq!(shown(&it, "f2"), "w/(s^2 + w^2)");
    assert_eq!(shown(&it, "g1"), "exp(-a*t)");
    assert_eq!(shown(&it, "g2"), "sin(w*t)");
    assert_eq!(shown(&it, "z1"), "z/(z - a)");
    assert_eq!(shown(&it, "r"), "-b/a");
    assert_eq!(shown(&it, "q"), "1/3*a*x^3 + b*x");
    assert!(shown(&it, "e").contains("exp(-a*t)") && !shown(&it, "e").contains("t^"));
    // The step response of a second-order system, against the numeric one at t = 1.
    assert!((num(&it, "yv")[0] - num(&it, "ys")[2]).abs() < 1e-4, "{} vs {}", num(&it, "yv")[0], num(&it, "ys")[2]);
    let want = ((-0.7f64).exp() - (-2.1f64).exp()) / 2.0;
    assert!((num(&it, "hv")[0] - want).abs() < 1e-9);
    assert!(close(num(&it, "r1")[0], 1.0));
}

#[test]
fn lead_and_lag_networks_meet_what_was_asked() {
    let it = run(
        "s = tf('s'); G = 4/(s*(s+2)); [C1, i1] = adelanto(G, 50, 10); [g, p1] = margin(C1*G); [g, p0] = margin(10*G); [C2, i2] = atraso(G, 50, 10); [g, p2] = margin(C2*G); k1 = dcgain(C1); k2 = dcgain(C2); sd = -2 + 2*sqrt(3)*1i; C3 = adelanto_ldr(G, sd); d3 = min(abs(pole(feedback(C3*G, 1)) - sd)); C4 = adelanto_ldr(G, 0.5, 4); d4 = min(abs(pole(feedback(C4*G, 1)) - sd)); P = tf(1.06, [1 3 2 0]); sp = -0.33 + 0.59i; [C5, i5] = atraso_ldr(P, sp, 10); d5 = min(abs(pole(feedback(C5*P, 1)) - sp)); r5 = dcgain(C5); a = i1.alfa; b = i2.beta;",
    );
    let v = |n: &str| num(&it, n)[0];
    // Both networks raise the margin to about the 50° asked for, and keep the gain given.
    assert!(v("p0") < 25.0 && (v("p1") - 50.0).abs() < 3.0 && (v("p2") - 50.0).abs() < 3.0, "{} {} {}", v("p0"), v("p1"), v("p2"));
    assert!(close(v("k1"), 10.0) && close(v("k2"), 10.0));
    assert!(v("a") > 0.0 && v("a") < 1.0 && v("b") > 1.0);
    // By the root locus the closed loop has the pole asked for (exactly for the lead; nearly
    // for the lag, which moves it a little and multiplies the low-frequency gain).
    assert!(v("d3") < 1e-6 && v("d4") < 1e-6, "{} {}", v("d3"), v("d4"));
    assert!(v("d5") < 0.1 && v("r5") > 5.0, "{} {}", v("d5"), v("r5"));
}

#[test]
fn systems_join_by_the_names_of_their_signals() {
    let mut it = run(
        "s = tf('s'); G = 4/(s*(s+2)); G.InputName = 'u'; G.OutputName = 'y'; C = pid(2, 1); C.InputName = 'e'; C.OutputName = 'u'; S = sumblk('e = r - y'); T = connect(G, C, S, 'r', {'y', 'u'}); R = feedback(C*G, 1); y1 = step(T, 0:0.5:3); y2 = step(R, 0:0.5:3); U = feedback(C, G); u2 = step(U, 0:0.5:3); n = T.InputName;",
    );
    let (y1, y2, u2) = (num(&it, "y1"), num(&it, "y2"), num(&it, "u2"));
    assert_eq!(y1.len(), 14);
    // The outputs come column by column: first y, then u.
    for k in 0..7 {
        assert!((y1[k] - y2[k]).abs() < 1e-6 && (y1[7 + k] - u2[k]).abs() < 1e-6, "{k}: {y1:?} {y2:?} {u2:?}");
    }
    assert!(it.run("connect(G, C, S, 'r', 'z')").unwrap_err().contains("'z'"));
    assert!(it.run("H = tf(1, [1 1]); connect(H, 'r', 'y')").unwrap_err().contains("InputName"));
    assert!(
        it.run("K = tf(2, 1); K.u = 'e'; K.y = 'u'; D = tf(3, 1); D.u = 'u'; D.y = 'y'; S2 = sumblk('e = r + y'); connect(K, D, S2, 'r', 'y')")
            .is_ok()
    );
    assert!(it.run("K = tf(1, 1); K.u = 'e'; K.y = 'y'; S3 = sumblk('e = r + y'); connect(K, S3, 'r', 'y')").unwrap_err().contains("algebraic loop"));
}

#[test]
fn every_example_model_simulates_and_behaves() {
    let mut last = std::collections::HashMap::new();
    for d in diagram::examples() {
        let mut it = Interp::new();
        let res = sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{}: {e}", d.name));
        assert!(!res.scopes.is_empty(), "{}: nothing to see", d.name);
        for sc in &res.scopes {
            for sig in &sc.signals {
                assert!(sig.iter().all(|v| v.is_finite()), "{}: a signal is not finite", d.name);
                assert!(sig.iter().any(|v| *v != 0.0), "{}: a signal stays at zero", d.name);
            }
        }
        let first = &res.scopes[0].signals;
        last.insert(d.name.clone(), (first[0][first[0].len() - 1], first[0].iter().cloned().fold(f64::MIN, f64::max)));
    }
    let end = |n: &str| last[n].0;
    let peak = |n: &str| last[n].1;
    // What each one is there to show.
    assert!((end("segundo_orden") - 1.0).abs() < 0.05 && peak("segundo_orden") > 1.2);
    assert!((end("lazo_proporcional") - 4.0 / 6.0).abs() < 0.02, "{}", end("lazo_proporcional"));
    assert!((end("rechazo_perturbacion") - 1.0).abs() < 0.05, "{}", end("rechazo_perturbacion"));
    assert!((end("saturacion_actuador") - 1.5).abs() < 0.2, "{}", end("saturacion_actuador"));
    assert!((end("planta_con_retardo") - 1.0).abs() < 0.1, "{}", end("planta_con_retardo"));
    assert!((end("circuito_rlc") - 1.0).abs() < 0.05 && peak("circuito_rlc") > 1.3);
    // 12 V on a motor with R = 1, K = 0.05, b = 0.0005: w = K·V/(R·b + K²) = 200 rad/s.
    assert!((end("motor_cc") - 200.0).abs() < 4.0, "{}", end("motor_cc"));
    assert!(end("pendulo").abs() < 0.2 && peak("pendulo") <= 2.0 + 1e-9);
    assert!(peak("van_der_pol") > 1.8 && peak("van_der_pol") < 2.3, "{}", peak("van_der_pol"));
    assert!((end("retardo_unitario") - 11.0).abs() < 1.01, "{}", end("retardo_unitario"));
    assert!((end("control_en_cascada") - 1.0).abs() < 0.05, "{}", end("control_en_cascada"));
    // Kff = −1 cancels the disturbance at t = 5 s: y stays on the reference.
    assert!((end("feedforward") - 1.0).abs() < 0.01, "{}", end("feedforward"));
    assert!((end("cascada_frente_a_un_lazo") - 1.0).abs() < 0.02, "{}", end("cascada_frente_a_un_lazo"));
    assert!((end("sistema_de_una_variable") - 2.0).abs() < 0.05);
}

#[test]
fn files_of_the_folder_are_functions_and_scripts() {
    let dir = std::env::temp_dir().join(format!("jeralab-engine-files-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(
        dir.join("scripts/doble.m"),
        "function y = doble(x)\r\n  y = auxiliar(x) * 2;\r\nend\r\nfunction y = auxiliar(x)\r\n  y = x;\r\nend\r\n",
    )
    .unwrap();
    std::fs::write(dir.join("datos.m"), "a = 5;\nb = doble(a);\n").unwrap();
    let mut it = Interp::new();
    it.data_dir = Some(dir.clone());
    // A script by its name, which calls a function kept in another file.
    it.run("datos; c = doble(b) + 1;").unwrap();
    assert!(close(num(&it, "c")[0], 21.0));
    assert!(it.run("datos(1)").unwrap_err().contains("script"));
    assert!(it.run("no_such_file_or_function(1)").is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn text_saved_by_other_programs_reads_the_same() {
    use jeralab_engine::mlang::interp::decode_text;
    assert_eq!(decode_text(b"\xEF\xBB\xBFx = 1;\r\ny = 2;"), "x = 1;\ny = 2;");
    assert_eq!(decode_text(b"% \xE1ngulo en \xBA"), "% ángulo en º");
    assert_eq!(decode_text("% θ1 ya en UTF-8".as_bytes()), "% θ1 ya en UTF-8");
}

#[test]
fn what_course_scripts_lean_on() {
    let mut it = run(
        "a = acosd(0.5); b = atan2d(1, 1); c = sind(180); d = cosd(90); e1 = strcmpi('FIN', 'fin'); p = split('R(z,t1)*T(x,l1)', '*'); n = numel(p); tk = regexp(p{1}, 'R\\((\\w),([^)]+)\\)', 'tokens'); eje = tk{1}{1}; ang = str2sym(tk{1}{2}); x = 7; s = str2sym('x^2 + l1'); v = double(subs(subs(s, 'x', 2), 'l1', 1)); C = {}; C(end+1, :) = {'s1', 'sin(t1)'}; C(end+1, :) = {'c12', 'cos(t1+t2)'}; [~, o] = sort(cellfun(@length, C(:, 2)), 'descend'); C = C(o, :); first = C{1, 1}; sz = size(C); K = nchoosek(1:4, 2); nk = size(K, 1); syms t1 t2 l1 l2; M = simplify([cos(t1) -sin(t1); sin(t1) cos(t1)] * [cos(t2) -sin(t2); sin(t2) cos(t2)]); A = subs(M, {cos(t1 + t2), sin(t1 + t2)}, {sym('c12'), sym('s12')}); F = sym([]); F(1, 1) = l1*cos(t1); F(2, 1) = l1*sin(t1); J = jacobian(F, [t1]); Jv = double(subs(J, {t1, l1}, {0, 2}));",
    );
    let v = |n: &str| num(&it, n)[0];
    assert!(close(v("a"), 60.0) && close(v("b"), 45.0) && v("c") == 0.0 && v("d") == 0.0 && v("e1") == 1.0);
    assert!(v("n") == 2.0 && shown(&it, "eje") == "z" && shown(&it, "ang") == "t1");
    // str2sym takes x as a symbol although the workspace has a number called x.
    assert!(close(v("v"), 5.0) && close(v("x"), 7.0));
    assert_eq!(shown(&it, "first"), "c12");
    assert_eq!(num(&it, "sz"), vec![2.0, 2.0]);
    assert!(v("nk") == 6.0 && num(&it, "K")[..6] == [1.0, 1.0, 1.0, 2.0, 2.0, 3.0]);
    // The product of two rotations comes out as the rotation of the sum, and takes short names.
    assert_eq!(shown(&it, "A").split_whitespace().collect::<Vec<_>>().join(" "), "[c12, -s12] [s12, c12]");
    assert_eq!(num(&it, "Jv"), vec![0.0, 2.0]);
    // A file of functions alone runs its first one; handles of figures and axes are accepted.
    it.run("function principal()\n  fig = figure('Name', 'x'); ax = axes('Parent', fig); plot(ax, [0 1], [0 1]); hold(ax, 'on'); cla(ax); plot(ax, [0 1], [1 0], 'r--'); grid(ax, 'on');\n  disp(ayuda(2));\nend\nfunction y = ayuda(x)\n  y = 3*x;\nend").unwrap();
    assert!(it.take_output().contains('6'));
    assert_eq!(it.figures.last().map(|f| f.axes[0].1.series.len()), Some(1));
}

#[test]
fn nested_functions_share_the_outer_variables() {
    // The nested function shares `total` (it changes the outer one), but its parameter `v` is
    // its own: the outer `v` is left at 7.
    let it = run(
        "function r = contar()\n  total = 0;\n  v = 7;\n  for k = 1:3\n    acum(k);\n  end\n  r = total + v;\n  function acum(v)\n    total = total + v;\n  end\nend\n s = contar();",
    );
    assert!(close(num(&it, "s")[0], 6.0 + 7.0), "{}", num(&it, "s")[0]);
}

#[test]
fn a_command_with_a_trailing_comment_ignores_it() {
    let dir = std::env::temp_dir().join(format!("jeralab-cmd-comment-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut it = Interp::new();
    it.data_dir = Some(dir.clone());
    it.run("a = 7; M = magic(3);\nsave datos a M            % guarda las dos variables\nclear;\nload datos;              % las recupera\nb = a + M(1, 1);").unwrap();
    assert!(close(num(&it, "b")[0], 7.0 + 8.0));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_slider_redraws_through_its_callback() {
    let mut it = run(
        "function mini()\n  k = 2;\n  s = uicontrol('Style', 'slider', 'Min', 0, 'Max', 10, 'Value', 3, 'Callback', @redibuja);\n  lbl = uicontrol('Style', 'edit', 'String', '3');\n  redibuja();\n  function redibuja(~, ~)\n    v = get(s, 'Value');\n    set(lbl, 'String', sprintf('%.0f', v));\n    cla;\n    plot([0 v], [0 k*v]);\n  end\nend\nmini();",
    );
    // Two controls were made; the slider carries the callback, the edit box does not.
    assert_eq!(it.controls.len(), 2);
    assert_eq!(it.controls[0].style, "slider");
    assert!(it.controls[0].callback.is_some() && it.controls[1].callback.is_none());
    // The first draw: a line to (3, 6).
    let end = |it: &Interp| {
        let s = &it.figures[0].axes[0].1.series[0];
        (*s.x.last().unwrap(), *s.y.last().unwrap())
    };
    assert_eq!(end(&it), (3.0, 6.0));
    // Move the slider to 8 and fire it: the line and the edit box follow.
    it.controls[0].value = 8.0;
    it.fire_control(0).unwrap();
    assert_eq!(end(&it), (8.0, 16.0));
    assert_eq!(it.controls[1].strings, vec!["8".to_string()]);
}

#[test]
fn mstraj_goes_through_the_way_points() {
    let it = run(
        "A = mstraj([1 0; 1 1], [], [2; 2], [0 0], 0.1); szA = size(A); ini = A(1, :); mid = A(21, :); fin = A(end, :); B = mstraj([2 0], [1 1], [], [0 0], 0.25); endB = B(end, :); C = mstraj([1 1; 0 2], [], [1; 1], [0 0], 0.05, 0.3); iniC = C(1, :); finC = C(end, :); okC = all(isfinite(C(:)));",
    );
    assert_eq!(num(&it, "szA"), vec![41.0, 2.0]);
    assert_eq!(num(&it, "ini"), vec![0.0, 0.0]);
    // The path reaches the first way point halfway and the last at the end.
    assert_eq!(num(&it, "mid"), vec![1.0, 0.0]);
    assert_eq!(num(&it, "fin"), vec![1.0, 1.0]);
    // From a speed limit, a 2-unit move at speed 1 takes 2 s and ends on target.
    assert_eq!(num(&it, "endB"), vec![2.0, 0.0]);
    // With a blend it still starts at Q0, ends at the last point, and stays finite.
    assert_eq!(num(&it, "iniC"), vec![0.0, 0.0]);
    assert!(close(num(&it, "finC")[0], 0.0) && close(num(&it, "finC")[1], 2.0));
    assert_eq!(num(&it, "okC")[0], 1.0);
}

#[test]
fn an_animation_loop_keeps_its_frames() {
    let it = run("figure;\nfor k = 1:10\n  t = k/10;\n  cla;\n  plot([0 cos(t)], [0 sin(t)], 'o-');\n  axis([-1 1 -1 1]);\n  pause(0.05);\nend");
    let fig = &it.figures[0];
    // One frame per turn of the loop, each a different drawing.
    assert_eq!(fig.frames.len(), 10, "{}", fig.frames.len());
    let tip = |f: &Vec<(usize, jeralab_engine::mlang::interp::Axes)>| {
        let s = &f[0].1.series[0];
        (*s.x.last().unwrap(), *s.y.last().unwrap())
    };
    assert!(close(tip(&fig.frames[0]).0, 0.1f64.cos()));
    assert!(close(tip(&fig.frames[9]).0, 1.0f64.cos()));
    // A plot with no loop keeps no frames.
    let it2 = run("figure; plot([0 1], [0 1]);");
    assert!(it2.figures[0].frames.is_empty());
}

#[test]
fn help_text_gives_a_commands_usage_and_suggestions() {
    let it = Interp::new();
    // A command in the hint table shows its name and usage.
    let step = jeralab_engine::mlang::builtins_x::help_text(&it, "step");
    assert!(step.contains("step"), "help for step: {step}");
    assert!(step.len() > "step".len(), "help for step has no usage: {step}");
    // An unknown name near real ones suggests them rather than claiming nothing.
    let near = jeralab_engine::mlang::builtins_x::help_text(&it, "bod");
    assert!(near.contains("bode"), "near match for bod: {near}");
    // A pure nonsense name is reported as missing.
    let miss = jeralab_engine::mlang::builtins_x::help_text(&it, "zzqqxx");
    assert!(miss.contains("zzqqxx"), "miss: {miss}");
}

/// The time vector and the first signal of the first scope of a simulated diagram.
fn first_scope(d: &Diagram) -> (Vec<f64>, Vec<f64>) {
    let mut it = Interp::new();
    let res = sim::simulate(d, &mut it).unwrap_or_else(|e| panic!("{e}"));
    let sc = res.scopes.first().unwrap_or_else(|| panic!("no scope"));
    (res.t.clone(), sc.signals.first().cloned().unwrap_or_else(|| panic!("no signal")))
}

/// Wires `source → block → scope` and returns the recorded signal.
fn through(kind: Kind, set: &[&str], source: Kind, source_set: &[&str]) -> (Vec<f64>, Vec<f64>) {
    let mut d = Diagram::default();
    let s = d.add(source, [0.0, 0.0]);
    let blk = d.add(kind, [120.0, 0.0]);
    let sc = d.add(Kind::Scope, [240.0, 0.0]);
    if !source_set.is_empty()
        && let Some(b) = d.block_mut(s)
    {
        b.params = source_set.iter().map(|p| (*p).into()).collect();
    }
    if !set.is_empty()
        && let Some(b) = d.block_mut(blk)
    {
        b.params = set.iter().map(|p| (*p).into()).collect();
    }
    d.connect(Port { block: s, port: 0 }, Port { block: blk, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: blk, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    first_scope(&d)
}

#[test]
fn absolute_value_rectifies_a_sine() {
    // A sine of amplitude 2 comes out non-negative and still reaching near 2.
    let (_t, y) = through(Kind::Abs, &[], Kind::Sine, &["2", "1", "0", "0"]);
    assert!(y.iter().all(|v| *v >= 0.0), "|u| is never negative");
    assert!(y.iter().cloned().fold(0.0f64, f64::max) > 1.5, "the rectified sine reaches near its amplitude");
}

#[test]
fn sign_block_reports_only_the_signal_sign() {
    let (_t, y) = through(Kind::Sign, &[], Kind::Sine, &[]);
    assert!(y.iter().all(|v| *v == -1.0 || *v == 0.0 || *v == 1.0), "the sign is -1, 0 or 1");
    assert!(y.contains(&1.0) && y.contains(&-1.0), "a full sine visits both signs");
}

#[test]
fn dead_zone_ignores_a_central_band() {
    // Default band [-0.5, 0.5]; a unit-slope ramp feeds input = t.
    let (t, y) = through(Kind::DeadZone, &[], Kind::Ramp, &[]);
    for (ti, yi) in t.iter().zip(&y) {
        if *ti < 0.4 {
            assert!(*yi == 0.0, "no output inside the band at t = {ti}");
        }
    }
    let last_t = *t.last().unwrap_or_else(|| panic!("empty"));
    let last_y = *y.last().unwrap_or_else(|| panic!("empty"));
    assert!((last_y - (last_t - 0.5)).abs() < 1e-6, "above the band the output trails the input by the edge");
}

#[test]
fn quantizer_snaps_to_multiples_of_its_step() {
    let (t, y) = through(Kind::Quantizer, &["0.25"], Kind::Ramp, &[]);
    for (ti, yi) in t.iter().zip(&y) {
        let nearest = (yi / 0.25).round() * 0.25;
        assert!((yi - nearest).abs() < 1e-9, "the output is a multiple of the step");
        assert!((yi - ti).abs() <= 0.25 + 1e-9, "it stays within one step of the input (in = {ti}, out = {yi})");
    }
}

#[test]
fn bias_adds_a_constant() {
    let (_t, y) = through(Kind::Bias, &["2"], Kind::Constant, &["5"]);
    assert!(y.iter().all(|v| (*v - 7.0).abs() < 1e-9), "5 + 2 = 7 throughout");
}

#[test]
fn min_max_selects_across_inputs() {
    let build = |op: &str| -> Vec<f64> {
        let mut d = Diagram::default();
        let lo = d.add(Kind::Constant, [0.0, 0.0]);
        let hi = d.add(Kind::Constant, [0.0, 100.0]);
        let m = d.add(Kind::MinMax, [160.0, 0.0]);
        let sc = d.add(Kind::Scope, [280.0, 0.0]);
        if let Some(b) = d.block_mut(lo) {
            b.params = vec!["3".into()];
        }
        if let Some(b) = d.block_mut(hi) {
            b.params = vec!["7".into()];
        }
        if let Some(b) = d.block_mut(m) {
            b.params = vec![op.into(), "2".into()];
        }
        d.connect(Port { block: lo, port: 0 }, Port { block: m, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
        d.connect(Port { block: hi, port: 0 }, Port { block: m, port: 1 }).unwrap_or_else(|e| panic!("{e}"));
        d.connect(Port { block: m, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
        first_scope(&d).1
    };
    assert!(build("max").iter().all(|v| (*v - 7.0).abs() < 1e-9), "max keeps the larger input");
    assert!(build("min").iter().all(|v| (*v - 3.0).abs() < 1e-9), "min keeps the smaller input");
}

#[test]
fn relay_switches_with_hysteresis() {
    // A sine of amplitude 1 drives the relay (on 0.5, off -0.5, levels 1 and 0 by default).
    let mut d = Diagram::default();
    let s = d.add(Kind::Sine, [0.0, 0.0]);
    let r = d.add(Kind::Relay, [120.0, 0.0]);
    let sc = d.add(Kind::Scope, [240.0, 0.0]);
    if let Some(b) = d.block_mut(sc) {
        b.params = vec!["2".into()];
    }
    d.connect(Port { block: s, port: 0 }, Port { block: r, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: r, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: s, port: 0 }, Port { block: sc, port: 1 }).unwrap_or_else(|e| panic!("{e}"));
    let mut it = Interp::new();
    let res = sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{e}"));
    let out = &res.scopes[0].signals[0];
    let inp = &res.scopes[0].signals[1];
    assert!(out.iter().all(|v| *v == 0.0 || *v == 1.0), "the output is only its two levels");
    assert!(out.contains(&0.0) && out.contains(&1.0), "the output visits both levels");
    // Inside the band the output is sometimes high and sometimes low — it depends on history.
    let (mut high_in_band, mut low_in_band) = (false, false);
    for (u, y) in inp.iter().zip(out) {
        if u.abs() < 0.4 {
            high_in_band |= *y == 1.0;
            low_in_band |= *y == 0.0;
        }
    }
    assert!(high_in_band && low_in_band, "inside the hysteresis band the output depends on the past");
}

#[test]
fn rate_limiter_caps_the_slope() {
    // A step to 10 through a limiter of unit rising/falling slope.
    let (t, y) = through(Kind::RateLimiter, &["1", "-1", "0"], Kind::Step, &["0", "0", "10"]);
    let h = t[1] - t[0];
    for w in y.windows(2) {
        assert!((w[1] - w[0]).abs() <= 1.0 * h + 1e-9, "no jump is faster than the slope limit");
    }
    let last = *y.last().unwrap_or_else(|| panic!("empty"));
    assert!((last - 10.0).abs() < 0.05, "it reaches the input level after ramping: {last}");
    let mid = y[y.len() / 2];
    let mid_t = t[t.len() / 2];
    assert!((mid - mid_t).abs() < 0.1, "mid-ramp the output follows a unit slope");
}

#[test]
fn discrete_integrator_accumulates_in_steps() {
    // A constant 2 integrated with T = 0.5 s: each sample adds T·u = 1, held in between.
    let (t, y) = through(Kind::DiscreteIntegrator, &["0.5", "0"], Kind::Constant, &["2"]);
    assert!(y.windows(2).all(|w| w[1] >= w[0] - 1e-9), "the accumulator never falls for a positive input");
    for v in &y {
        assert!((v - v.round()).abs() < 1e-6, "between samples the output holds a whole multiple of T·u");
    }
    let last = *y.last().unwrap_or_else(|| panic!("empty"));
    assert!((last - 20.0).abs() < 1e-6, "the rectangular sum matches the integral of 2 over 10 s: {last}");
    assert!(t.len() > 50, "enough points to see the staircase");
}

fn at<'a>(t: &[f64], y: &'a [f64], when: f64) -> &'a f64 {
    let i = t.iter().position(|ti| (ti - when).abs() < 0.006).unwrap_or_else(|| panic!("no sample near {when}"));
    &y[i]
}

#[test]
fn lookup_table_interpolates_between_points() {
    // Curve (0,0)-(1,10)-(2,30); a unit-slope ramp feeds input = t.
    let (t, y) = through(Kind::Lookup, &["[0 1 2]", "[0 10 30]"], Kind::Ramp, &[]);
    assert!((at(&t, &y, 0.0) - 0.0).abs() < 1e-9, "at the first breakpoint the output is its value");
    assert!((at(&t, &y, 0.5) - 5.0).abs() < 0.2, "halfway up the first segment it is 5");
    assert!((at(&t, &y, 1.5) - 20.0).abs() < 0.3, "halfway up the second segment it is 20");
    let last = *y.last().unwrap_or_else(|| panic!("empty"));
    assert!((last - 30.0).abs() < 1e-9, "beyond the last point the output is clamped to 30");
}

#[test]
fn switch_selects_by_control() {
    // Control steps from 0 to 10 at t = 3; threshold 5. Output is B (0) before, A (1) after.
    let mut d = Diagram::default();
    let a = d.add(Kind::Constant, [0.0, 0.0]);
    let ctrl = d.add(Kind::Step, [0.0, 80.0]);
    let b = d.add(Kind::Constant, [0.0, 160.0]);
    let sw = d.add(Kind::Switch, [150.0, 80.0]);
    let sc = d.add(Kind::Scope, [280.0, 80.0]);
    if let Some(x) = d.block_mut(a) {
        x.params = vec!["1".into()];
    }
    if let Some(x) = d.block_mut(ctrl) {
        x.params = vec!["3".into(), "0".into(), "10".into()];
    }
    if let Some(x) = d.block_mut(b) {
        x.params = vec!["0".into()];
    }
    if let Some(x) = d.block_mut(sw) {
        x.params = vec!["5".into()];
    }
    d.connect(Port { block: a, port: 0 }, Port { block: sw, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: ctrl, port: 0 }, Port { block: sw, port: 1 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: b, port: 0 }, Port { block: sw, port: 2 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: sw, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = first_scope(&d);
    assert!(y.iter().all(|v| *v == 0.0 || *v == 1.0), "the output is one input or the other");
    for (ti, yi) in t.iter().zip(&y) {
        if *ti < 2.5 {
            assert!(*yi == 0.0, "before the control rises it passes input B");
        }
        if *ti > 3.5 {
            assert!(*yi == 1.0, "after the control crosses it passes input A");
        }
    }
}

fn noise_run(seed: &str) -> Vec<f64> {
    let mut d = Diagram::default();
    let ng = d.add(Kind::Noise, [0.0, 0.0]);
    let sc = d.add(Kind::Scope, [150.0, 0.0]);
    if let Some(x) = d.block_mut(ng) {
        x.params = vec!["0".into(), "1".into(), "0.1".into(), seed.into()];
    }
    d.connect(Port { block: ng, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    first_scope(&d).1
}

#[test]
fn noise_is_bounded_reproducible_and_sampled() {
    let a = noise_run("42");
    let b = noise_run("42");
    assert_eq!(a, b, "the same seed gives the same sequence");
    assert!(noise_run("7") != a, "a different seed gives a different sequence");
    assert!(a.iter().all(|v| (-1.0..1.0).contains(v)), "stays inside mean ± amplitude");
    let min = a.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = a.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    assert!(min < -0.2 && max > 0.2, "it actually varies");
    let mean = a.iter().sum::<f64>() / a.len() as f64;
    assert!(mean.abs() < 0.3, "roughly zero mean over the run: {mean}");
    // Sampled at 0.1 s over a 0.01 s grid: adjacent points are usually equal (held).
    let equal = a.windows(2).filter(|w| w[0] == w[1]).count();
    assert!(equal > a.len() / 2, "the output holds between samples");
}

#[test]
fn weighted_sum_combines_inputs() {
    // 2·5 + (-3)·1 = 7.
    let mut d = Diagram::default();
    let a = d.add(Kind::Constant, [0.0, 0.0]);
    let b = d.add(Kind::Constant, [0.0, 100.0]);
    let w = d.add(Kind::WeightedSum, [150.0, 0.0]);
    let sc = d.add(Kind::Scope, [280.0, 0.0]);
    if let Some(x) = d.block_mut(a) {
        x.params = vec!["5".into()];
    }
    if let Some(x) = d.block_mut(b) {
        x.params = vec!["1".into()];
    }
    if let Some(x) = d.block_mut(w) {
        x.params = vec!["[2 -3]".into()];
    }
    d.connect(Port { block: a, port: 0 }, Port { block: w, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: b, port: 0 }, Port { block: w, port: 1 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: w, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    let (_t, y) = first_scope(&d);
    assert!(y.iter().all(|v| (*v - 7.0).abs() < 1e-9), "2·5 - 3·1 = 7 throughout");
}

#[test]
fn backlash_holds_within_the_play() {
    // A sine of amplitude 2 through a play of width 1 (half 0.5).
    let mut d = Diagram::default();
    let s = d.add(Kind::Sine, [0.0, 0.0]);
    let bl = d.add(Kind::Backlash, [120.0, 0.0]);
    let sc = d.add(Kind::Scope, [240.0, 0.0]);
    if let Some(x) = d.block_mut(s) {
        x.params = vec!["2".into(), "1".into(), "0".into(), "0".into()];
    }
    if let Some(x) = d.block_mut(bl) {
        x.params = vec!["1".into(), "0".into()];
    }
    if let Some(x) = d.block_mut(sc) {
        x.params = vec!["2".into()];
    }
    d.connect(Port { block: s, port: 0 }, Port { block: bl, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: bl, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: s, port: 0 }, Port { block: sc, port: 1 }).unwrap_or_else(|e| panic!("{e}"));
    let res = {
        let mut it = Interp::new();
        sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{e}"))
    };
    let out = &res.scopes[0].signals[0];
    let inp = &res.scopes[0].signals[1];
    // The output never strays more than the half-width from the input.
    for (u, y) in inp.iter().zip(out) {
        assert!((u - y).abs() <= 0.5 + 1e-6, "the output stays within the play of the input");
    }
    // And it genuinely holds: somewhere the output is flat while the input moves.
    let held = inp.windows(2).zip(out.windows(2)).any(|(ui, yi)| yi[0] == yi[1] && ui[0] != ui[1]);
    assert!(held, "inside the play the output does not move with the input");
}

#[test]
fn discrete_derivative_measures_the_slope() {
    // A ramp of slope 2 differentiated with T = 0.5 s settles at 2.
    let (t, y) = through(Kind::DiscreteDerivative, &["0.5"], Kind::Ramp, &["2", "0"]);
    for (ti, yi) in t.iter().zip(&y) {
        if *ti >= 1.0 {
            assert!((yi - 2.0).abs() < 1e-9, "the slope of the ramp is 2 (at t = {ti}, got {yi})");
        }
    }
}

#[test]
fn lookup_2d_interpolates_a_surface() {
    // With x,y in [0,1] and z = [0 1; 1 2], the surface is z = x + y.
    let mut d = Diagram::default();
    let cx = d.add(Kind::Constant, [0.0, 0.0]);
    let cy = d.add(Kind::Constant, [0.0, 100.0]);
    let lut = d.add(Kind::Lookup2D, [150.0, 0.0]);
    let sc = d.add(Kind::Scope, [280.0, 0.0]);
    if let Some(b) = d.block_mut(cx) {
        b.params = vec!["0.2".into()];
    }
    if let Some(b) = d.block_mut(cy) {
        b.params = vec!["0.5".into()];
    }
    if let Some(b) = d.block_mut(lut) {
        b.params = vec!["[0 1]".into(), "[0 1]".into(), "[0 1; 1 2]".into()];
    }
    d.connect(Port { block: cx, port: 0 }, Port { block: lut, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: cy, port: 0 }, Port { block: lut, port: 1 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: lut, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    let (_t, y) = first_scope(&d);
    assert!(y.iter().all(|v| (*v - 0.7).abs() < 1e-9), "bilinear: 0.2 + 0.5 = 0.7");
}

fn pulses_run(seed: &str) -> Vec<f64> {
    let mut d = Diagram::default();
    let p = d.add(Kind::RandomPulses, [0.0, 0.0]);
    let sc = d.add(Kind::Scope, [150.0, 0.0]);
    if let Some(b) = d.block_mut(p) {
        b.params = vec!["-1".into(), "1".into(), "0.5".into(), seed.into()];
    }
    d.connect(Port { block: p, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    first_scope(&d).1
}

#[test]
fn random_pulses_are_binary_reproducible_and_sampled() {
    let a = pulses_run("5");
    assert_eq!(a, pulses_run("5"), "the same seed gives the same sequence");
    assert!(a.iter().all(|v| *v == -1.0 || *v == 1.0), "only the two levels appear");
    assert!(a.contains(&-1.0) && a.contains(&1.0), "both levels are used");
    let equal = a.windows(2).filter(|w| w[0] == w[1]).count();
    assert!(equal > a.len() / 2, "the level holds between samples");
}

#[test]
fn variable_delay_shifts_by_the_control() {
    // A unit-slope ramp delayed by a constant 1 s: the output trails the input by 1.
    let mut d = Diagram::default();
    let r = d.add(Kind::Ramp, [0.0, 0.0]);
    let ctrl = d.add(Kind::Constant, [0.0, 100.0]);
    let vd = d.add(Kind::VarDelay, [150.0, 0.0]);
    let sc = d.add(Kind::Scope, [280.0, 0.0]);
    if let Some(b) = d.block_mut(ctrl) {
        b.params = vec!["1".into()];
    }
    if let Some(b) = d.block_mut(vd) {
        b.params = vec!["2".into(), "0".into()];
    }
    d.connect(Port { block: r, port: 0 }, Port { block: vd, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: ctrl, port: 0 }, Port { block: vd, port: 1 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: vd, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = first_scope(&d);
    for (ti, yi) in t.iter().zip(&y) {
        if *ti >= 2.0 {
            assert!((yi - (ti - 1.0)).abs() < 0.02, "delayed ramp trails by 1 s (at t = {ti}, got {yi})");
        } else if *ti < 0.5 {
            assert!(yi.abs() < 1e-9, "before the delay fills, it holds the initial value");
        }
    }
}

#[test]
fn limited_integrator_stops_at_the_limit() {
    // Integrating a constant 1 with upper limit 2: it ramps to 2 and holds (anti-windup).
    let (t, y) = through(Kind::LimitedIntegrator, &["0", "-1", "2"], Kind::Constant, &["1"]);
    assert!(y.iter().all(|v| *v <= 2.0 + 1e-6), "never past the upper limit");
    assert!(y.windows(2).all(|w| w[1] >= w[0] - 1e-9), "rises monotonically for a positive input");
    assert!((at(&t, &y, 1.0) - 1.0).abs() < 0.02, "at t = 1 the integral of 1 is about 1");
    assert!((y.last().unwrap_or_else(|| panic!("empty")) - 2.0).abs() < 1e-6, "it settles exactly at the limit");
}

#[test]
fn comparator_outputs_one_or_zero() {
    // A unit-slope ramp (input = t) on port 0 compared with a constant 5 on port 1 using '>'.
    let mut d = Diagram::default();
    let r = d.add(Kind::Ramp, [0.0, 0.0]);
    let thr = d.add(Kind::Constant, [0.0, 100.0]);
    let cmp = d.add(Kind::Comparator, [150.0, 0.0]);
    let sc = d.add(Kind::Scope, [280.0, 0.0]);
    if let Some(b) = d.block_mut(thr) {
        b.params = vec!["5".into()];
    }
    if let Some(b) = d.block_mut(cmp) {
        b.params = vec![">".into()];
    }
    d.connect(Port { block: r, port: 0 }, Port { block: cmp, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: thr, port: 0 }, Port { block: cmp, port: 1 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: cmp, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = first_scope(&d);
    assert!(y.iter().all(|v| *v == 0.0 || *v == 1.0), "the output is 1 or 0");
    for (ti, yi) in t.iter().zip(&y) {
        if *ti < 4.5 {
            assert!(*yi == 0.0, "below the threshold the comparator is 0");
        } else if *ti > 5.5 {
            assert!(*yi == 1.0, "above the threshold it is 1");
        }
    }
}

fn logic_out(op: &str, inputs: &[&str]) -> f64 {
    let mut d = Diagram::default();
    let g = d.add(Kind::LogicOp, [150.0, 0.0]);
    let sc = d.add(Kind::Scope, [280.0, 0.0]);
    if let Some(b) = d.block_mut(g) {
        b.params = vec![op.into(), inputs.len().to_string()];
    }
    for (i, v) in inputs.iter().enumerate() {
        let c = d.add(Kind::Constant, [0.0, i as f32 * 60.0]);
        if let Some(b) = d.block_mut(c) {
            b.params = vec![(*v).into()];
        }
        d.connect(Port { block: c, port: 0 }, Port { block: g, port: i }).unwrap_or_else(|e| panic!("{e}"));
    }
    d.connect(Port { block: g, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    first_scope(&d).1[0]
}

#[test]
fn logic_gate_computes_booleans() {
    assert_eq!(logic_out("and", &["1", "0"]), 0.0);
    assert_eq!(logic_out("and", &["1", "1"]), 1.0);
    assert_eq!(logic_out("or", &["1", "0"]), 1.0);
    assert_eq!(logic_out("nor", &["0", "0"]), 1.0);
    assert_eq!(logic_out("not", &["1"]), 0.0);
    assert_eq!(logic_out("xor", &["1", "1"]), 0.0);
}

#[test]
fn chirp_raises_its_frequency() {
    // A sweep from 1 to 10 rad/s over 10 s: more oscillations late than early.
    let mut d = Diagram::default();
    let ch = d.add(Kind::Chirp, [0.0, 0.0]);
    let sc = d.add(Kind::Scope, [150.0, 0.0]);
    if let Some(b) = d.block_mut(ch) {
        b.params = vec!["1".into(), "1".into(), "10".into(), "10".into()];
    }
    d.connect(Port { block: ch, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = first_scope(&d);
    assert!(y.iter().all(|v| v.abs() <= 1.0 + 1e-9), "stays within the amplitude");
    let crossings = |lo: usize, hi: usize| (lo + 1..hi).filter(|&i| y[i - 1].signum() != y[i].signum()).count();
    let mid = t.len() / 2;
    assert!(crossings(mid, t.len()) > crossings(0, mid), "the second half oscillates faster than the first");
}

#[test]
fn ema_smooths_toward_a_constant() {
    // Low-pass of a step: rises smoothly to 1 without overshoot.
    let (_t, y) = through(Kind::Ema, &["0.2", "0.1"], Kind::Constant, &["1"]);
    assert!(y.iter().all(|v| (0.0..=1.0 + 1e-9).contains(v)), "stays between 0 and the input");
    assert!(y.windows(2).all(|w| w[1] >= w[0] - 1e-9), "approaches the input monotonically");
    assert!(*y.last().unwrap_or_else(|| panic!("empty")) > 0.99, "settles close to the input");
}

#[test]
fn moving_average_fills_to_the_mean() {
    // Average of a constant 1 over a 5-sample window rises to 1 and holds.
    let (_t, y) = through(Kind::MovingAverage, &["5", "0.1"], Kind::Constant, &["1"]);
    assert!(y.iter().all(|v| (0.0..=1.0 + 1e-9).contains(v)), "stays between 0 and the input");
    assert!(y.windows(2).all(|w| w[1] >= w[0] - 1e-9), "fills up monotonically");
    assert!((y.last().unwrap_or_else(|| panic!("empty")) - 1.0).abs() < 1e-9, "settles at the mean of the window");
}

fn round_out(mode: &str, v: &str) -> f64 {
    through(Kind::Rounding, &[mode], Kind::Constant, &[v]).1[0]
}

#[test]
fn every_block_is_traced_for_the_inspector() {
    let mut d = Diagram::default();
    let c = d.add(Kind::Constant, [0.0, 0.0]);
    let g = d.add(Kind::Gain, [100.0, 0.0]);
    let sc = d.add(Kind::Scope, [200.0, 0.0]);
    if let Some(b) = d.block_mut(c) {
        b.params = vec!["3".into()];
    }
    if let Some(b) = d.block_mut(g) {
        b.params = vec!["2".into()];
    }
    d.connect(Port { block: c, port: 0 }, Port { block: g, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: g, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    let mut it = Interp::new();
    let res = sim::simulate(&d, &mut it).unwrap_or_else(|e| panic!("{e}"));
    // Scopes are not traced; the constant and the gain are.
    assert_eq!(res.traces.len(), 2, "the two non-scope blocks are traced");
    let gain = res.traces.iter().find(|tr| tr.block == g).unwrap_or_else(|| panic!("gain trace"));
    assert!(gain.values.iter().all(|v| (*v - 6.0).abs() < 1e-9), "the gain outputs 2·3 = 6");
    let konst = res.traces.iter().find(|tr| tr.block == c).unwrap_or_else(|| panic!("constant trace"));
    assert!(konst.values.iter().all(|v| (*v - 3.0).abs() < 1e-9), "the constant outputs 3");
    assert_eq!(gain.values.len(), res.t.len(), "one value per recorded step");
}

#[test]
fn rounding_modes_map_to_integers() {
    assert_eq!(round_out("piso", "2.7"), 2.0);
    assert_eq!(round_out("techo", "2.3"), 3.0);
    assert_eq!(round_out("redondeo", "2.4"), 2.0);
    assert_eq!(round_out("redondeo", "2.6"), 3.0);
    assert_eq!(round_out("truncado", "-2.7"), -2.0);
}

#[test]
fn zero_crossing_pulses_on_sign_change() {
    // A sine over 10 s crosses zero a few times; each crossing is a brief 1.
    let (_t, y) = through(Kind::ZeroCross, &[], Kind::Sine, &[]);
    assert!(y.iter().all(|v| *v == 0.0 || *v == 1.0), "the output is a pulse train of 1s and 0s");
    let pulses = y.iter().filter(|v| **v == 1.0).count();
    assert!(pulses >= 2, "a full sine crosses zero at least twice");
    assert!(pulses < y.len() / 4, "the output is mostly zero (brief pulses)");
}

#[test]
fn triggered_hold_captures_on_rising_edge() {
    // A ramp sampled whenever a pulse (period 2 s) rises: a staircase of the ramp at 0, 2, 4…
    let mut d = Diagram::default();
    let r = d.add(Kind::Ramp, [0.0, 0.0]);
    let trig = d.add(Kind::Pulse, [0.0, 100.0]);
    let sh = d.add(Kind::TrigHold, [150.0, 0.0]);
    let sc = d.add(Kind::Scope, [280.0, 0.0]);
    if let Some(b) = d.block_mut(trig) {
        b.params = vec!["1".into(), "2".into(), "50".into()];
    }
    d.connect(Port { block: r, port: 0 }, Port { block: sh, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: trig, port: 0 }, Port { block: sh, port: 1 }).unwrap_or_else(|e| panic!("{e}"));
    d.connect(Port { block: sh, port: 0 }, Port { block: sc, port: 0 }).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = first_scope(&d);
    assert!(y.windows(2).all(|w| w[1] >= w[0] - 1e-9), "captures of a rising ramp never decrease");
    assert!((at(&t, &y, 1.0) - 0.0).abs() < 0.02, "at t=1 it still holds the capture from t=0");
    assert!((at(&t, &y, 3.0) - 2.0).abs() < 0.02, "at t=3 it holds the value captured at t=2");
    assert!((at(&t, &y, 5.0) - 4.0).abs() < 0.02, "at t=5 it holds the value captured at t=4");
}

#[test]
fn reciprocal_trig_and_nthroot() {
    let it = run("a = sec(0); b = csc(pi/2); c = cot(pi/4); r = nthroot(-8, 3);");
    assert!(close(num(&it, "a")[0], 1.0));
    assert!(close(num(&it, "b")[0], 1.0));
    assert!(close(num(&it, "c")[0], 1.0));
    assert!(close(num(&it, "r")[0], -2.0));
}

#[test]
fn sinc_and_waveforms() {
    let it = run("s0 = sinc(0); s1 = sinc(1); saw = sawtooth(pi); rp = rectpuls(0); rp2 = rectpuls(1); tp = tripuls(0);");
    assert!(close(num(&it, "s0")[0], 1.0));
    assert!(num(&it, "s1")[0].abs() < 1e-9);
    assert!(close(num(&it, "saw")[0], 0.0));
    assert!(close(num(&it, "rp")[0], 1.0));
    assert!(close(num(&it, "rp2")[0], 0.0));
    assert!(close(num(&it, "tp")[0], 1.0));
}

#[test]
fn moving_average_centres_window() {
    let it = run("m = movmean([1 2 3 4 5], 3);");
    let m = num(&it, "m");
    assert!(close(m[0], 1.5) && close(m[1], 2.0) && close(m[2], 3.0) && close(m[3], 4.0) && close(m[4], 4.5));
}

#[test]
fn unwrap_removes_big_jumps() {
    let it = run("u = unwrap([0 6.5]);");
    let u = num(&it, "u");
    assert!(close(u[0], 0.0) && close(u[1], 6.5 - 2.0 * std::f64::consts::PI));
}

#[test]
fn bit_and_hex_helpers() {
    let it = run("a = bitand(12, 10); o = bitor(12, 10); x = bitxor(12, 10); l = bitshift(1, 4); r = bitshift(16, -2); h = hex2dec(dec2hex(255));");
    assert_eq!(num(&it, "a"), vec![8.0]);
    assert_eq!(num(&it, "o"), vec![14.0]);
    assert_eq!(num(&it, "x"), vec![6.0]);
    assert_eq!(num(&it, "l"), vec![16.0]);
    assert_eq!(num(&it, "r"), vec![4.0]);
    assert_eq!(num(&it, "h"), vec![255.0]);
}

#[test]
fn fft_impulse_is_flat_and_ifft_inverts() {
    let it = run("y = abs(fft([1 0 0 0])); z = ifft(fft([1 2 3 4]));");
    let y = num(&it, "y");
    assert!(y.iter().all(|v| close(*v, 1.0)));
    let z = num(&it, "z");
    assert!(close(z[0], 1.0) && close(z[1], 2.0) && close(z[2], 3.0) && close(z[3], 4.0));
}

#[test]
fn instrumentation_scaling() {
    let it = run("s = scale([0 50 100], 0, 100, 4, 20); r = rescale([2 4 6]); r2 = rescale([2 4 6], 0, 100);");
    let s = num(&it, "s");
    assert!(close(s[0], 4.0) && close(s[1], 12.0) && close(s[2], 20.0));
    let r = num(&it, "r");
    assert!(close(r[0], 0.0) && close(r[1], 0.5) && close(r[2], 1.0));
    let r2 = num(&it, "r2");
    assert!(close(r2[0], 0.0) && close(r2[1], 50.0) && close(r2[2], 100.0));
}

#[test]
fn ma_percent_engineering_conversions() {
    let it = run("a = ma2pc(12); b = pc2ma(50); c = eng2ma(50, 0, 100); d = ma2eng(12, 0, 100); e = eng2pc(25, 0, 50); g = pc2eng(50, 0, 50);");
    assert!(close(num(&it, "a")[0], 50.0));
    assert!(close(num(&it, "b")[0], 12.0));
    assert!(close(num(&it, "c")[0], 12.0));
    assert!(close(num(&it, "d")[0], 50.0));
    assert!(close(num(&it, "e")[0], 50.0));
    assert!(close(num(&it, "g")[0], 25.0));
}

#[test]
fn rtd_sensors_match_standard_values() {
    let it = run("a = pt100(0); b = pt100(100); c = pt1000(0); d = pt100inv(pt100(50)); e = pt100inv(138.5055);");
    assert!((num(&it, "a")[0] - 100.0).abs() < 0.01);
    assert!((num(&it, "b")[0] - 138.5055).abs() < 0.01);
    assert!((num(&it, "c")[0] - 1000.0).abs() < 0.1);
    assert!((num(&it, "d")[0] - 50.0).abs() < 0.01);
    assert!((num(&it, "e")[0] - 100.0).abs() < 0.05);
}

#[test]
fn thermocouple_k_and_flow() {
    let it = run("z = tc2mv(0,'K'); h = tc2mv(100,'K'); t = mv2tc(tc2mv(300,'K'),'K'); q = dpflow(25,500); p = dpflow_pc(250,500);");
    assert!(num(&it, "z")[0].abs() < 0.02);
    assert!((num(&it, "h")[0] - 4.096).abs() < 0.05);
    assert!((num(&it, "t")[0] - 300.0).abs() < 0.2);
    assert!((num(&it, "q")[0] - 250.0).abs() < 1e-6);
    assert!((num(&it, "p")[0] - 25.0).abs() < 1e-6);
}

#[test]
fn pid_tuning_rules() {
    let it = run(
        "c = znclosed(10, 2, 'PID'); kp = c.Kp; ti = c.Ti; td = c.Td; o = znopen(2, 0.5, 4, 'PID'); okp = o.Kp; lam = lambdatune(2, 0.5, 4, 2); lkp = lam.Kp; lti = lam.Ti;",
    );
    assert!(close(num(&it, "kp")[0], 6.0));
    assert!(close(num(&it, "ti")[0], 1.0));
    assert!(close(num(&it, "td")[0], 0.25));
    assert!(close(num(&it, "okp")[0], 4.8));
    assert!(close(num(&it, "lkp")[0], 0.8));
    assert!(close(num(&it, "lti")[0], 4.0));
}

#[test]
fn matlab_matrix_and_set_helpers() {
    let it = run(
        "r = rot90([1 2; 3 4]); c = circshift([1 2 3 4 5], 2); s = sortrows([3 1; 1 2; 2 0]); u = union([1 2 3],[3 4]); i = intersect([1 2 3],[2 3 4]); d = setdiff([1 2 3 4],[2 4]);",
    );
    assert_eq!(num(&it, "r"), vec![2.0, 1.0, 4.0, 3.0]);
    assert_eq!(num(&it, "c"), vec![4.0, 5.0, 1.0, 2.0, 3.0]);
    assert_eq!(num(&it, "s"), vec![1.0, 2.0, 3.0, 2.0, 0.0, 1.0]);
    assert_eq!(num(&it, "u"), vec![1.0, 2.0, 3.0, 4.0]);
    assert_eq!(num(&it, "i"), vec![2.0, 3.0]);
    assert_eq!(num(&it, "d"), vec![1.0, 3.0]);
}

#[test]
fn matlab_index_and_string_helpers() {
    let it = run("p = strfind('abcabc','bc'); li = sub2ind([3 3], 2, 3); [rr, cc] = ind2sub([3 3], 8); [X, Y] = ndgrid([1 2 3],[10 20]);");
    assert_eq!(num(&it, "p"), vec![2.0, 5.0]);
    assert_eq!(num(&it, "li"), vec![8.0]);
    assert_eq!(num(&it, "rr"), vec![2.0]);
    assert_eq!(num(&it, "cc"), vec![3.0]);
    assert_eq!(num(&it, "X"), vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0]);
    assert_eq!(num(&it, "Y"), vec![10.0, 10.0, 10.0, 20.0, 20.0, 20.0]);
}

// A uicontrol callback written as an anonymous thunk over a nested function — `@(~,~) f()`, as
// MATLAB GUIs commonly do — must run that nested function over the figure's live workspace, so
// it can read the handles and parameters defined there and its changes persist. The robot demo
// `dibujo_pos.m` uses this for its "Codo abajo / Codo arriba" pop-up: picking the other elbow
// must recompute the joint angles for the same reach point.
#[test]
fn anon_callback_over_nested_function_reaches_live_workspace() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/jeralab/assets/robotizados/dibujo_pos.m");
    let src = std::fs::read_to_string(path).expect("read dibujo_pos.m");
    let mut it = Interp::new();
    // inputdlg answers: L1, L2, theta1, theta2.
    it.input_answers = ["1", "1", "30", "30"].iter().map(|s| s.to_string()).collect();
    it.run(&src).expect("run dibujo_pos");
    if it.controls.is_empty() {
        it.run("dibujocinet").expect("call dibujocinet");
    }
    let popup = it.controls.iter().position(|c| c.style == "popupmenu").expect("pop-up exists");
    // MATLAB default for a pop-up with no Value set is the first item (1), not 0.
    assert_eq!(it.controls[popup].value, 1.0, "pop-up should default to its first item");
    let sliders: Vec<usize> = it.controls.iter().enumerate().filter(|(_, c)| c.style == "slider").map(|(i, _)| i).collect();
    assert_eq!(sliders.len(), 2, "two angle sliders");
    let reach = |it: &Interp| {
        let (t1, t2) = (it.controls[sliders[0]].value.to_radians(), it.controls[sliders[1]].value.to_radians());
        (t1.cos() + (t1 + t2).cos(), t1.sin() + (t1 + t2).sin())
    };
    let before = (it.controls[sliders[0]].value, it.controls[sliders[1]].value);
    let reach_before = reach(&it);
    // Pick "Codo arriba" (second item) and fire the pop-up's callback, as the UI does.
    it.controls[popup].value = 2.0;
    it.fire_control(popup).expect("fire pop-up callback");
    let after = (it.controls[sliders[0]].value, it.controls[sliders[1]].value);
    let reach_after = reach(&it);
    assert!(after != before, "the elbow toggle must change the joint angles ({before:?} -> {after:?})");
    assert!(before.1 * after.1 < 0.0, "the two elbow solutions have opposite theta2 signs ({before:?} -> {after:?})");
    // The reach is preserved up to the ~4-significant-figure rounding of num2str in the X/Y boxes
    // the callback reads from (as in MATLAB), so compare within that display tolerance.
    assert!(
        (reach_before.0 - reach_after.0).abs() < 2e-3 && (reach_before.1 - reach_after.1).abs() < 2e-3,
        "both elbow solutions reach the same point ({reach_before:?} -> {reach_after:?})"
    );
}

#[test]
fn bodeasin_draws_the_straight_lines_of_a_hand_made_bode() {
    // 100/(s+10): 20 dB flat up to 10 rad/s, then −20 dB per decade; the phase goes from 0° at
    // 1 rad/s to −90° at 100 rad/s, −45° at the corner.
    let it = run("G = tf(100, [1 10]); [m, p, w] = bodeasin(G, [1 10 100 1000]);");
    let (m, p) = (num(&it, "m"), num(&it, "p"));
    assert!(close(m[0], 20.0) && close(m[1], 20.0) && close(m[2], 0.0) && close(m[3], -20.0), "{m:?}");
    assert!(close(p[0], 0.0) && close(p[1], -45.0) && close(p[2], -90.0) && close(p[3], -90.0), "{p:?}");
    // An integrator and a zero: −20 dB/decade from the start, flat after the zero at 10.
    let it = run("[m, p] = bodeasin(tf([1 10], [1 0]), [0.1 1 10 100]);");
    let (m, p) = (num(&it, "m"), num(&it, "p"));
    assert!(close(m[0], 40.0) && close(m[1], 20.0) && close(m[2], 0.0) && close(m[3], 0.0), "{m:?}");
    assert!(close(p[0], -90.0) && close(p[2], -45.0) && close(p[3], 0.0), "{p:?}");
    // With no outputs it draws both: the true curve and the dashed lines, in the two plots.
    let it = run("bodeasin(tf(1, [1 2 100]))");
    let f = &it.figures[0];
    assert_eq!(f.axes.len(), 2);
    assert!(f.axes.iter().all(|(_, a)| a.series.len() == 2 && a.series[1].dashed));
    assert!(Interp::new().run("bodeasin(tf(1, [1 -0.5], 0.1))").unwrap_err().to_string().contains("continuous"));
}

#[test]
fn feedforward_and_cascade_examples() {
    // Feedforward of a disturbance d that enters with the command: y/d = (1 + Kff)·G/(1 + C·G).
    let it = run("G = tf(1, [1 3 2]); C = pid(3, 2); Sd = feedback(G, C); Kff = -0.8; Sff = (1 + Kff)*Sd; \
                  t = 0:0.01:10; y0 = step(Sd, t); y1 = step(Sff, t); p = [max(y0) max(y1)]; T = feedback(C*G, 1); fin = dcgain(T);");
    let p = num(&it, "p");
    assert!(p[0] > 0.15 && p[0] < 0.25 && (p[1] - 0.2 * p[0]).abs() < 1e-6, "{p:?}");
    assert!((num(&it, "fin")[0] - 1.0).abs() < 1e-9);
    // Cascade: d enters before the fast part G2. Inner PI C2, outer P C1 = 6.
    let it = run("G2 = tf(1, [0.2 1]); G1 = tf(1, [1 0]); C2 = pid(8, 40); C1 = 6; T2 = feedback(C2*G2, 1); \
                  Tc = feedback(C1*T2*G1, 1); Ts = feedback(C1*G2*G1, 1); \
                  Ds = feedback(G2*G1, C1); Dc = feedback(G1*feedback(G2, C2), C1*C2); \
                  t = 0:0.01:8; ys = step(Ds, t); yc = step(Dc, t); e = [ys(end) yc(end)]; r = [dcgain(Tc) dcgain(Ts)];");
    let e = num(&it, "e");
    assert!((e[0] - 1.0 / 6.0).abs() < 0.01 && e[1].abs() < 0.01, "{e:?}");
    let r = num(&it, "r");
    assert!((r[0] - 1.0).abs() < 1e-6 && (r[1] - 1.0).abs() < 1e-6, "{r:?}");
}
