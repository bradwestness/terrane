//! Thin dispatcher and TLV bridge over Terrane's self-hosted scenario runners inside
//! `plates/cli/.trn/bootstrap/cli.wasm` (`cli/verify/scenarios`).

use crate::ir::{Module, format_expr};
use crate::spec::ast::{
    CaseValue, ExpectFailure, PropertyScenario, Scenario, ScenarioAssert, ScenarioSetup,
    SequenceScenario, Spec, StatefulScenario, TypedCallScenario,
};
use crate::spec::markdown_values::{resolve_case_stdout, resolve_case_value};
use crate::spec::scenario_bridge::{
    invoke_runner, push_budget_hdr, push_module_meta, run_algebraic_property,
    run_simulate_scenario, verify_state_machine, verify_topology_diagram,
};
use crate::spec::verify::{VerifyFailure, VerifyReport};
use crate::wasm::tlv::TlvWriter;
use crate::wasm::{RunConfig, SimHttpResponse, encode_typed_val_tlv};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ScenarioMetrics {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}

impl ScenarioMetrics {
    fn merge(&mut self, other: Self) {
        self.passed += other.passed;
        self.peak_fuel = self.peak_fuel.max(other.peak_fuel);
        self.peak_arena_bytes = self.peak_arena_bytes.max(other.peak_arena_bytes);
    }
}

struct BridgeCtx<'a> {
    spec: &'a Spec,
    module: &'a Module,
    wasm: &'a [u8],
    cfg: RunConfig,
    roots: &'a [PathBuf],
    failures: &'a mut Vec<VerifyFailure>,
}

pub(crate) fn run_all_scenarios(
    spec: &Spec,
    module: &Module,
    wasm: &[u8],
    property_seed: u64,
    fixture_roots: &[PathBuf],
    failures: &mut Vec<VerifyFailure>,
) -> ScenarioMetrics {
    let fuel = spec
        .budget
        .max_fuel
        .map_or(1_000_000, |m| m.saturating_mul(2).max(1_000_000));
    let mut ctx = BridgeCtx {
        spec,
        module,
        wasm,
        cfg: RunConfig {
            fuel_limit: fuel,
            ..RunConfig::default()
        },
        roots: fixture_roots,
        failures,
    };
    let mut metrics = ScenarioMetrics::default();
    for sc in &spec.scenarios {
        let m = match sc {
            Scenario::AssertEq {
                callee,
                args,
                expected,
            } => ctx.assert_eq(callee, args, *expected),
            Scenario::TypedCall(c) => ctx.typed_call(c),
            Scenario::Sequence(s) => ctx.sequence(s),
            Scenario::Property(p) => ctx.property(p, property_seed),
            Scenario::Stateful(s) => ctx.stateful(s),
            Scenario::StateMachine(f) => {
                verify_state_machine(f, module, wasm, &ctx.cfg, &spec.budget, ctx.failures)
            }
            Scenario::Topology(t) => ScenarioMetrics {
                passed: verify_topology_diagram(t, spec, ctx.failures),
                ..ScenarioMetrics::default()
            },
            Scenario::Simulate(s) => run_simulate_scenario(
                s,
                module,
                wasm,
                &ctx.cfg,
                &spec.budget,
                ctx.roots,
                ctx.failures,
            ),
            Scenario::AlgebraicProperty(p) => run_algebraic_property(
                p,
                module,
                wasm,
                &ctx.cfg,
                &spec.budget,
                property_seed,
                ctx.failures,
            ),
        };
        metrics.merge(m);
    }
    metrics
}

impl BridgeCtx<'_> {
    fn invoke(&mut self, name: &str, w: TlvWriter) -> ScenarioMetrics {
        let buf = w.into_vec();
        invoke_runner(
            name,
            Some(self.wasm),
            &buf,
            Some(self.module),
            "scenario",
            self.failures,
        )
    }

    fn typed_hdr(&self, cap: usize, seed: Option<u64>, count: usize) -> TlvWriter {
        let mut w = TlvWriter::with_capacity(cap);
        push_budget_hdr(&mut w, self.cfg.fuel_limit, &self.spec.budget);
        w.push_u8(u8::from(seed.is_some()));
        w.push_i64(i64::from_ne_bytes(seed.unwrap_or(0).to_ne_bytes()));
        push_module_meta(&mut w, self.module);
        w.push_u32(count);
        w
    }

    fn assert_eq(&mut self, callee: &str, args: &[i64], expected: i64) -> ScenarioMetrics {
        let mut aw = TlvWriter::with_capacity(4 + args.len() * 9);
        aw.push_u32(args.len());
        for &a in args {
            aw.push_u8(1);
            aw.push_i64(a);
        }
        let mut ew = TlvWriter::with_capacity(9);
        ew.push_u8(1);
        ew.push_i64(expected);
        let mut w = self.typed_hdr(128, None, 1);
        w.push_u32_str(callee);
        w.push_u32_str(&format!("{callee}({args:?})"));
        w.push_u32_bytes(&aw.into_vec());
        w.push_u8(1);
        w.push_u32_bytes(&ew.into_vec());
        w.push_u8(0);
        self.invoke("run_typed_steps", w)
    }

    fn push_step(
        &mut self,
        w: &mut TlvWriter,
        callee: &str,
        label: Option<&str>,
        args: &[CaseValue],
        exp_ret: Option<&CaseValue>,
        exp_out: Option<&CaseValue>,
    ) -> bool {
        let pfx = label.unwrap_or(callee);
        let Some((atlv, rnd)) = resolve_args_tlv(args, self.roots, "scenario", pfx, self.failures)
        else {
            return false;
        };
        let rtlv = match exp_ret.map(|c| resolve_val(c, self.roots, pfx, self.failures)) {
            Some(Some(v)) => Some(v),
            Some(None) => return false,
            None => None,
        };
        let ostr = match exp_out.map(|c| resolve_case_stdout(c, self.roots)) {
            Some(Ok(s)) => Some(s),
            Some(Err(m)) => {
                self.failures.push(VerifyFailure::new(
                    "scenario",
                    format!("{pfx} stdout fixture load failed: {m}"),
                ));
                return false;
            }
            None => None,
        };
        let lbl = match label {
            Some(l) if l.starts_with("sequence '") => l.to_owned(),
            Some(l) => format!("{callee} [case '{l}']"),
            None => format!("{callee}({rnd})"),
        };
        w.push_u32_str(callee);
        w.push_u32_str(&lbl);
        w.push_u32_bytes(&atlv);
        w.push_u8(u8::from(rtlv.is_some()));
        if let Some(rt) = rtlv {
            w.push_u32_bytes(&rt);
        }
        w.push_u8(u8::from(ostr.is_some()));
        if let Some(os) = ostr {
            w.push_u32_str(&os);
        }
        true
    }

    fn typed_call(&mut self, c: &TypedCallScenario) -> ScenarioMetrics {
        let mut w = self.typed_hdr(192, c.seed, 1);
        let ok = self.push_step(
            &mut w,
            &c.callee,
            c.label.as_deref(),
            &c.args,
            c.expected_return.as_ref(),
            c.expected_stdout.as_ref(),
        );
        if !ok {
            return ScenarioMetrics::default();
        }
        self.invoke("run_typed_steps", w)
    }

    fn sequence(&mut self, seq: &SequenceScenario) -> ScenarioMetrics {
        let name = seq.label.as_deref().unwrap_or("unnamed");
        let mut sw = TlvWriter::with_capacity(256);
        let mut cnt = 0usize;
        for (i, st) in seq.steps.iter().enumerate() {
            let lbl = format!("sequence '{name}' step {} ({})", i + 1, st.callee);
            if self.push_step(
                &mut sw,
                &st.callee,
                Some(&lbl),
                &st.args,
                st.expected_return.as_ref(),
                st.expected_stdout.as_ref(),
            ) {
                cnt += 1;
            }
        }
        if cnt == 0 {
            return ScenarioMetrics::default();
        }
        let mut w = self.typed_hdr(256, seq.seed, cnt);
        w.push_raw(&sw.into_vec());
        self.invoke("run_typed_steps", w)
    }

    fn property(&mut self, p: &PropertyScenario, seed: u64) -> ScenarioMetrics {
        let mut w = TlvWriter::with_capacity(256);
        push_budget_hdr(&mut w, self.cfg.fuel_limit, &self.spec.budget);
        w.push_u32_str(&p.callee);
        w.push_u32_str(&p.var);
        w.push_i64(p.lo);
        w.push_i64(p.hi);
        w.push_u32(p.seeds as usize);
        w.push_i64(i64::from_ne_bytes(seed.to_ne_bytes()));
        w.push_u32(p.args.len());
        for a in &p.args {
            w.push_u32_str(&format_expr(a));
        }
        w.push_u32_str(&format_expr(&p.expected));
        self.invoke("run_range_property", w)
    }

    fn stateful(&mut self, sc: &StatefulScenario) -> ScenarioMetrics {
        let base = sc.label.as_deref().map_or_else(
            || format!("{} [scenario]", sc.owner),
            |l| format!("{} [scenario '{l}']", sc.owner),
        );
        let (vf, seed, clk, db, fs, http) = encode_vhost_state(&sc.givens, &self.cfg);
        let mut w = TlvWriter::with_capacity(384);
        push_budget_hdr(&mut w, self.cfg.fuel_limit, &self.spec.budget);
        w.push_u32_str(&base);
        w.push_u8(vf);
        w.push_i64(seed);
        w.push_i64(clk);
        w.push_u32_bytes(&db);
        w.push_u32_bytes(&fs);
        w.push_u32_bytes(&http);
        push_module_meta(&mut w, self.module);
        w.push_u32(sc.steps.len());
        for (i, st) in sc.steps.iter().enumerate() {
            if let Some(d) = st.advance_clock_ms {
                w.push_u8(1);
                w.push_i64(d);
                continue;
            }
            let lbl = if sc.steps.len() > 1 {
                format!("{base} step {} ({})", i + 1, st.callee)
            } else {
                base.clone()
            };
            let Some((atlv, _)) =
                resolve_args_tlv(&st.args, self.roots, "scenario", &lbl, self.failures)
            else {
                return ScenarioMetrics::default();
            };
            w.push_u8(0);
            w.push_u32_str(&st.callee);
            w.push_u32_bytes(&atlv);
            w.push_u32(st.assertions.len());
            for a in &st.assertions {
                if !push_assert(&mut w, a, &lbl, self.roots, self.failures) {
                    return ScenarioMetrics::default();
                }
            }
        }
        self.invoke("run_stateful_scenario", w)
    }
}

fn push_assert(
    w: &mut TlvWriter,
    a: &ScenarioAssert,
    lbl: &str,
    roots: &[PathBuf],
    fails: &mut Vec<VerifyFailure>,
) -> bool {
    let pair = |w: &mut TlvWriter, tag: u8, k: &str, v: &[u8]| {
        w.push_u8(tag);
        w.push_u32_str(k);
        w.push_u32_bytes(v);
    };
    let one = |w: &mut TlvWriter, tag: u8, v: &[u8]| {
        w.push_u8(tag);
        w.push_u32_bytes(v);
    };
    match a {
        ScenarioAssert::ReturnsEq(cv) => {
            let Some(v) = resolve_val(cv, roots, lbl, fails) else {
                return false;
            };
            one(w, 0, &v);
        }
        ScenarioAssert::ReturnsContains(n) => one(w, 1, n),
        ScenarioAssert::StatusEq(st) => {
            w.push_u8(2);
            w.push_u16_raw(*st);
        }
        ScenarioAssert::StdoutEq(s) => one(w, 3, s.as_bytes()),
        ScenarioAssert::StdoutContains(n) => one(w, 4, n.as_bytes()),
        ScenarioAssert::DbEq { key, value } => pair(w, 5, key, value),
        ScenarioAssert::DbAbsent { key } => one(w, 6, key.as_bytes()),
        ScenarioAssert::FsEq { path, value } => pair(w, 7, path, value),
        ScenarioAssert::FsAbsent { path } => one(w, 8, path.as_bytes()),
        ScenarioAssert::HttpCalled { method, url } => pair(w, 9, method, url.as_bytes()),
        ScenarioAssert::HttpCalledWith { method, url, body } => {
            pair(w, 10, method, url.as_bytes());
            w.push_u32_bytes(body);
        }
        ScenarioAssert::HttpNotCalled { method, url } => pair(w, 11, method, url.as_bytes()),
    }
    true
}

pub(crate) fn eval_expect_failure(
    exp: &ExpectFailure,
    rep: &VerifyReport,
) -> (bool, Vec<VerifyFailure>) {
    let mut w = TlvWriter::with_capacity(128);
    w.push_u8(u8::from(rep.passed));
    w.push_u32_str(&exp.stage);
    w.push_u8(u8::from(exp.contains.is_some()));
    if let Some(sub) = &exp.contains {
        w.push_u32_str(sub);
    }
    w.push_u32(rep.failures.len());
    for f in &rep.failures {
        w.push_u32_str(&f.stage);
        w.push_u32_str(&f.message);
    }
    let mut fails = Vec::new();
    let m = invoke_runner(
        "eval_expect_failure",
        None,
        &w.into_vec(),
        None,
        "test",
        &mut fails,
    );
    (m.passed > 0 && fails.is_empty(), fails)
}

pub(crate) fn resolve_args_tlv(
    args: &[CaseValue],
    roots: &[PathBuf],
    stage: &str,
    prefix: &str,
    fails: &mut Vec<VerifyFailure>,
) -> Option<(Vec<u8>, String)> {
    let mut raw = u32::try_from(args.len())
        .unwrap_or(0)
        .to_le_bytes()
        .to_vec();
    let mut rendered = Vec::with_capacity(args.len());
    for a in args {
        match resolve_case_value(a, roots) {
            Ok(v) => {
                rendered.push(v.to_string());
                encode_typed_val_tlv(&v, &mut raw).ok()?;
            }
            Err(m) => {
                fails.push(VerifyFailure::new(
                    stage,
                    format!("{prefix} fixture load failed: {m}"),
                ));
                return None;
            }
        }
    }
    Some((raw, rendered.join(", ")))
}

fn resolve_val(
    cv: &CaseValue,
    roots: &[PathBuf],
    prefix: &str,
    fails: &mut Vec<VerifyFailure>,
) -> Option<Vec<u8>> {
    let v = resolve_case_value(cv, roots).map_err(|m| {
        fails.push(VerifyFailure::new(
            "scenario",
            format!("{prefix} expected fixture load failed: {m}"),
        ));
    });
    let mut raw = Vec::new();
    encode_typed_val_tlv(&v.ok()?, &mut raw).ok()?;
    Some(raw)
}

pub(crate) fn encode_vhost_state(
    givens: &[ScenarioSetup],
    base: &RunConfig,
) -> (u8, i64, i64, Vec<u8>, Vec<u8>, Vec<u8>) {
    let (mut db, mut fs, mut http) = (
        base.db_entries.clone(),
        base.fs_files.clone(),
        base.http_routes.clone(),
    );
    let (mut seed, mut clk) = (base.seed, base.start_clock);
    let mut vf = if base.clock_step == 0 { 2u8 } else { 0u8 };
    for g in givens {
        match g {
            ScenarioSetup::DbSet { key, value } => _ = db.insert(key.clone(), value.clone()),
            ScenarioSetup::DbAbsent { key } => _ = db.remove(key),
            ScenarioSetup::FsSet { path, value } => _ = fs.insert(path.clone(), value.clone()),
            ScenarioSetup::FsAbsent { path } => _ = fs.remove(path),
            ScenarioSetup::HttpMock {
                method,
                url,
                status,
                body,
            } => {
                let resp = SimHttpResponse::with_status(*status, body.clone());
                http.insert(format!("{method} {url}"), resp);
            }
            ScenarioSetup::Seed(s) => (seed, vf) = (*s, vf | 1),
            ScenarioSetup::Clock(ms) => (clk, vf) = (*ms, vf | 2),
        }
    }
    let kv = |m: &BTreeMap<String, Vec<u8>>| {
        let mut w = TlvWriter::with_capacity(64);
        w.push_u32(m.len());
        for (k, v) in m {
            w.push_u32_str(k);
            w.push_u32_bytes(v);
        }
        w.into_vec()
    };
    let mut hw = TlvWriter::with_capacity(64);
    hw.push_u32(http.len());
    for (k, r) in &http {
        hw.push_u32_str(k);
        hw.push_u16_raw(r.status);
        hw.push_u32_bytes(&r.body);
    }
    (
        vf,
        i64::from_ne_bytes(seed.to_ne_bytes()),
        clk,
        kv(&db),
        kv(&fs),
        hw.into_vec(),
    )
}
