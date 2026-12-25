//! Interpreter tests (split from interp.rs, D6; test modules unchanged).
use super::*;

#[test]
fn range_length_and_index_are_extreme_safe() {
    let billion = RangeVal::new(1, 1_000_000_000, 1, true).unwrap();
    assert_eq!(billion.len_u128(), 1_000_000_000);
    assert_eq!(billion.get(500), Some(501));

    let full = RangeVal::new(i64::MIN, i64::MAX, 1, true).unwrap();
    assert_eq!(full.len_u128(), 1u128 << 64);
    assert_eq!(full.get(i64::MAX), Some(-1));
    assert_eq!(full.last(), Some(i64::MAX));

    let descending = RangeVal::new(10, 1, 2, false).unwrap();
    assert_eq!(descending.len_u128(), 5);
    assert_eq!(descending.get(4), Some(2));
    assert_eq!(descending.reversed().get(0), Some(2));
}

#[test]
fn int_float_comparison_is_exact() {
    assert_eq!(
        cmp_int_float(i64::MAX, 9_223_372_036_854_775_808.0),
        Some(Ordering::Less)
    );
    assert_eq!(
        cmp_int_float(i64::MIN, -9_223_372_036_854_775_808.0),
        Some(Ordering::Equal)
    );
    assert_eq!(cmp_int_float(1, 1.0), Some(Ordering::Equal));
    assert_eq!(cmp_int_float(1, 1.5), Some(Ordering::Less));
    assert_eq!(cmp_int_float(2, 1.5), Some(Ordering::Greater));
    assert_eq!(cmp_int_float(0, f64::NAN), None);
}

#[test]
fn integer_overflow_never_wraps() {
    assert!(int_arith(BinOp::Add, i64::MAX, 1, Span::default()).is_err());
    assert!(int_arith(BinOp::FloorDiv, i64::MIN, -1, Span::default()).is_err());
    let zero = int_arith(BinOp::Mod, i64::MIN, -1, Span::default()).unwrap();
    assert!(matches!(zero, Value::Int(0)));
    let floored = int_arith(BinOp::FloorDiv, -7, 2, Span::default()).unwrap();
    assert!(matches!(floored, Value::Int(-4)));
    let modulo = int_arith(BinOp::Mod, -7, 2, Span::default()).unwrap();
    assert!(matches!(modulo, Value::Int(1)));
    let signed = int_arith(BinOp::Mod, 7, -2, Span::default()).unwrap();
    assert!(matches!(signed, Value::Int(-1)));
}

#[test]
fn arena_reuses_dead_slots() {
    let mut engine = Engine::new();
    {
        let first = engine.alloc_list(vec![]);
        drop(first);
    }
    let _second = engine.alloc_list(vec![]);
    assert_eq!(engine.arena_slots(), 1);
    assert_eq!(engine.arena_allocations(), 2);
}

#[test]
fn teardown_breaks_collection_cycles() {
    let mut engine = Engine::new();
    let list = engine.alloc_list(vec![]);
    let weak = match &list {
        Value::List(obj) => {
            obj.items().borrow_mut().push(list.clone());
            Rc::downgrade(obj)
        }
        _ => unreachable!(),
    };
    drop(list);
    assert!(weak.upgrade().is_some(), "cycle keeps the object alive");
    engine.teardown();
    assert!(weak.upgrade().is_none(), "teardown must break the cycle");
    assert_eq!(engine.arena_live_objects(), 0);
}

#[test]
fn excessive_recursion_is_an_error_not_a_crash() {
    // Debug-build frames are large; the guard is checked on a generous
    // stack so the test exercises E_DEPTH rather than the OS stack.
    let code = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let mut engine = Engine::new();
            let err = engine
                .run("f(n)=if n==0 {0} else {f(n-1)}; >f(1000)")
                .unwrap_err();
            err.code
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(code, codes::DEPTH);
}
#[cfg(test)]
mod lot1_bis_tests {
    use super::*;

    fn run_lines(source: &str) -> Vec<String> {
        let mut engine = Engine::new();
        engine.run(source).unwrap();
        engine.emitted_lines()
    }

    fn run_error(source: &str) -> Diagnostic {
        let mut engine = Engine::new();
        engine.run(source).unwrap_err()
    }

    #[test]
    fn integer_power_semantics_at_limits() {
        assert_eq!(
            run_lines(">1^4294967296, 0^4294967296, (-1)^4294967297"),
            vec!["1 0 -1"]
        );
        assert_eq!(
            run_lines(">1^9223372036854775807, 0^9223372036854775807, (-1)^9223372036854775807, (-1)^9223372036854775806"),
            vec!["1 0 -1 1"]
        );
        assert_eq!(run_lines(">0^0, 1^0, (-1)^0"), vec!["1 1 1"]);
        assert_eq!(run_lines(">(-2)^63"), vec!["-9223372036854775808"]);
        assert_eq!(run_lines(">2^-2, (-2)^-1"), vec!["0.25 -0.5"]);
        assert_eq!(run_error(">2^64").code, codes::OVERFLOW);
        assert_eq!(run_error(">2^4294967296").code, codes::OVERFLOW);
        assert_eq!(run_error(">(-2)^64").code, codes::OVERFLOW);
        assert_eq!(run_error(">0^-1").code, codes::DIVZERO);
    }

    #[test]
    fn negative_indexing_for_lists_ranges_and_strings() {
        assert_eq!(
            run_lines(">[1,2,3][-1], [1,2,3][-2], [1,2,3][-3]"),
            vec!["3 2 1"]
        );
        assert_eq!(
            run_lines(">(1..10)[-1], (10..2..-2)[-1], \"abc\"[-1]"),
            vec!["10 2 c"]
        );
        assert_eq!(
            run_lines(">(-9223372036854775808..9223372036854775807)[-1]"),
            vec!["9223372036854775807"]
        );
        assert_eq!(run_error(">[][-1]").code, codes::INDEX);
        assert_eq!(run_error(">[1,2,3][-4]").code, codes::INDEX);
        assert_eq!(
            run_error(">[1,2,3][-9223372036854775808]").code,
            codes::INDEX
        );
        assert_eq!(
            run_error(">(1..10)[-9223372036854775808]").code,
            codes::INDEX
        );
        assert_eq!(
            run_error(">(1..10)[9223372036854775807]").code,
            codes::INDEX
        );
    }

    #[test]
    fn negative_index_assignment_and_slice_rule() {
        assert_eq!(run_lines("a=[1,2,3]; a[-1]=9; >a"), vec!["[1, 2, 9]"]);
        assert_eq!(run_error("a=[1,2,3]; a[-4]=0").code, codes::INDEX);
        assert_eq!(run_error(">[1,2,3][0..-1]").code, codes::RANGE);
    }

    #[test]
    fn negative_index_on_lazy_seq_never_materializes() {
        assert_eq!(run_error("s=1..5|(_*2); >s[-1]").code, codes::INDEX);
        assert_eq!(run_lines("s=1..5|(_*2); >s[2]"), vec!["6"]);
    }

    #[test]
    fn range_extremes_are_safe() {
        assert_eq!(
            run_lines(">(-9223372036854775808..9223372036854775807)[-1]"),
            vec!["9223372036854775807"]
        );
        assert_eq!(
            run_lines(">(9223372036854775807..-9223372036854775808..-1)[0], (9223372036854775807..-9223372036854775808..-1)[-1]"),
            vec!["9223372036854775807 -9223372036854775808"]
        );
    }

    #[test]
    fn arena_accounting_matches_guarantees() {
        let mut engine = Engine::new();
        let baseline = engine.arena_allocations();
        let first = engine.alloc_list(vec![]);
        assert_eq!(engine.arena_allocations(), baseline + 1);
        assert_eq!(engine.arena_live_objects(), 1);
        drop(first);
        assert_eq!(engine.arena_live_objects(), 0);
        let second = engine.alloc_list(vec![]);
        assert_eq!(engine.arena_slots(), 1, "dead slot is reused");
        assert_eq!(engine.arena_live_objects(), 1);
        drop(second);
        let _third = engine.alloc_list(vec![]);
        assert_eq!(engine.arena_slots(), 1);
    }

    #[test]
    fn depth_guard_is_effective_on_a_small_stack() {
        let code = std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(|| {
                let mut engine = Engine::new();
                engine.set_max_call_depth(8);
                engine
                    .run("f(n)=if n==0 {0} else {f(n-1)}; >f(100)")
                    .unwrap_err()
                    .code
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(code, codes::DEPTH);
    }

    #[test]
    fn mutual_recursion_is_bounded() {
        let code = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                let mut engine = Engine::new();
                engine.set_max_call_depth(8);
                engine
                    .run("even(n)=if n==0 {true} else {odd(n-1)}; odd(n)=if n==0 {false} else {even(n-1)}; >even(100)")
                    .unwrap_err()
                    .code
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(code, codes::DEPTH);
    }

    #[test]
    fn nested_functions_count_towards_the_depth() {
        let code = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                let mut engine = Engine::new();
                engine.set_max_call_depth(8);
                engine
                    .run("outer(n)={ inner(m)=if m==0 {0} else {inner(m-1)}; inner(n) }; >outer(100)")
                    .unwrap_err()
                    .code
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(code, codes::DEPTH);
    }
}

#[cfg(test)]
mod bug04_tests {
    use super::*;

    fn run_lines(source: &str) -> Vec<String> {
        let mut engine = Engine::new();
        engine.run(source).unwrap();
        engine.emitted_lines()
    }

    fn run_error(source: &str) -> Diagnostic {
        let mut engine = Engine::new();
        engine.run(source).unwrap_err()
    }

    #[test]
    fn negative_exponent_parity_is_exact() {
        // Reproduced cases: parity was lost beyond 2^53.
        assert_eq!(run_lines(">(-1)^-9007199254740993"), vec!["-1.0"]);
        assert_eq!(run_lines(">(-1)^-9223372036854775807"), vec!["-1.0"]);
        assert_eq!(run_lines(">(-2)^-9007199254740993"), vec!["-0.0"]);

        // Boundaries around 2^53 (odd / even / odd) and i64 extremes.
        assert_eq!(
            run_lines(">(-1)^-9007199254740991, (-1)^-9007199254740992, (-1)^-9007199254740994"),
            vec!["-1.0 1.0 1.0"]
        );
        assert_eq!(
            run_lines(">(-1)^9223372036854775807, (-1)^9223372036854775806"),
            vec!["-1 1"]
        );
        assert_eq!(
            run_lines(">(-1)^-9223372036854775808, (-1)^-9223372036854775806"),
            vec!["1.0 1.0"]
        );
        assert_eq!(run_lines(">(-2)^-9007199254740991"), vec!["-0.0"]);
        assert_eq!(run_lines(">(-2)^-9007199254740992"), vec!["0.0"]);
        assert_eq!(run_lines(">(-2)^-9223372036854775808"), vec!["0.0"]);
    }

    #[test]
    fn float_base_with_integer_exponent_keeps_parity() {
        assert_eq!(run_lines(">(-1.0)^-9007199254740993"), vec!["-1.0"]);
        assert_eq!(run_lines(">(-1.0)^-9007199254740992"), vec!["1.0"]);
        assert_eq!(run_lines(">(-2.0)^-9007199254740993"), vec!["-0.0"]);
        assert_eq!(run_lines(">(-2.0)^-9007199254740992"), vec!["0.0"]);
        assert_eq!(run_lines(">(-0.5)^9007199254740993"), vec!["-0.0"]);
        assert_eq!(run_lines(">(-0.5)^9007199254740992"), vec!["0.0"]);
        assert_eq!(run_lines(">(-2.0)^-9223372036854775808"), vec!["0.0"]);
        assert_eq!(run_lines(">2.0^-2, 2.0^3"), vec!["0.25 8.0"]);
    }

    #[test]
    fn power_base_rules_at_extremes() {
        assert_eq!(
            run_lines(">0^0, 0^9223372036854775807, 1^-9223372036854775808, (-1)^0"),
            vec!["1 0 1.0 1"]
        );
        assert_eq!(run_error(">0^-9223372036854775808").code, codes::DIVZERO);
        assert_eq!(run_error(">0.0^-9223372036854775808").code, codes::DIVZERO);
        // i64::MIN as base and exponent must not overflow while handling.
        assert_eq!(
            run_lines(">(-9223372036854775808)^-9223372036854775808"),
            vec!["0.0"]
        );
        assert_eq!(
            run_lines(">(-9223372036854775807)^-9223372036854775807"),
            vec!["-0.0"]
        );
    }
}

#[cfg(test)]
mod lot2_core_tests {
    use super::*;
    use crate::host::Capability;
    use std::cell::Cell;

    struct FakeLines {
        lines: Vec<Result<String, &'static str>>,
        index: usize,
        pulls: Rc<Cell<usize>>,
        dropped: Rc<Cell<bool>>,
    }

    impl LineSource for FakeLines {
        fn next_line(&mut self) -> Result<Option<String>, Diagnostic> {
            self.pulls.set(self.pulls.get() + 1);
            match self.lines.get(self.index) {
                None => Ok(None),
                Some(Ok(line)) => {
                    let line = line.clone();
                    self.index += 1;
                    Ok(Some(line))
                }
                Some(Err(code)) => {
                    self.index += 1;
                    let diagnostic = runtime_error(code, "fake source error", Span::default());
                    if *code == codes::IO {
                        Err(diagnostic.recoverable())
                    } else {
                        Err(diagnostic)
                    }
                }
            }
        }
    }

    impl Drop for FakeLines {
        fn drop(&mut self) {
            self.dropped.set(true);
        }
    }

    fn fake(
        lines: Vec<Result<String, &'static str>>,
        pulls: &Rc<Cell<usize>>,
        dropped: &Rc<Cell<bool>>,
    ) -> Box<dyn LineSource> {
        Box::new(FakeLines {
            lines,
            index: 0,
            pulls: pulls.clone(),
            dropped: dropped.clone(),
        })
    }

    #[test]
    fn stream_is_a_one_shot_shared_handle() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(
                vec![Ok("a".to_string()), Ok("b".to_string())],
                &pulls,
                &dropped,
            ),
            Span::default(),
        );
        let mut first = engine.iterate(&stream).unwrap();
        let value = engine.next_item(&mut first).unwrap().unwrap();
        assert_eq!(engine.format_value(&value).unwrap(), "a");
        drop(first);
        let mut second = engine.iterate(&stream).unwrap();
        let value = engine.next_item(&mut second).unwrap().unwrap();
        assert_eq!(engine.format_value(&value).unwrap(), "b");
        assert_eq!(pulls.get(), 2);
    }

    #[test]
    fn take_zero_pulls_nothing() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Ok("a".to_string())], &pulls, &dropped),
            Span::default(),
        );
        let zero = engine.stream_take(stream.clone(), 0, Span::default());
        let mut iter = engine.iterate(&zero).unwrap();
        assert!(engine.next_item(&mut iter).unwrap().is_none());
        assert_eq!(pulls.get(), 0);
        let mut iter = engine.iterate(&stream).unwrap();
        assert!(engine.next_item(&mut iter).unwrap().is_some());
        assert_eq!(pulls.get(), 1);
    }

    #[test]
    fn dropping_the_last_reference_closes_the_source() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        {
            let stream = engine.make_line_stream(
                fake(vec![Ok("a".to_string())], &pulls, &dropped),
                Span::default(),
            );
            let mut iter = engine.iterate(&stream).unwrap();
            engine.next_item(&mut iter).unwrap();
        }
        assert!(dropped.get(), "source must close with its last reference");
    }

    #[test]
    fn stream_error_closes_and_poisons_further_pulls() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        let mut iter = engine.iterate(&stream).unwrap();
        let error = engine.next_item(&mut iter).unwrap_err();
        assert_eq!(error.code, codes::IO);
        assert!(dropped.get(), "source must close on error");
        let second = engine.next_item(&mut iter).unwrap_err();
        assert_eq!(second.code, codes::STREAM_CLOSED);
    }

    #[test]
    fn capabilities_never_bypass_the_host() {
        let mut engine = Engine::new();
        let error = engine.host_read_file("x", Span::default()).unwrap_err();
        assert_eq!(error.code, codes::CAPABILITY);
        engine.grant_capability(Capability::FsRead);
        let error = engine.host_read_file("x", Span::default()).unwrap_err();
        assert_eq!(error.code, codes::CAPABILITY);
    }

    #[test]
    fn deferred_capability_error_is_not_recovered() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::CAPABILITY)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        let error = engine.run(">+/s ?? 0").unwrap_err();
        assert_eq!(error.code, codes::CAPABILITY);

        let mut engine = Engine::new();
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        engine.run(">+/s ?? 0").unwrap();
        assert_eq!(engine.emitted_lines(), vec!["0"]);
    }

    #[test]
    fn json_diagnostics_escape_and_match_text_positions() {
        let message = "quote \" backslash \\ newline\n tab\t control \u{1} unicode é";
        let diagnostic = Diagnostic::syntax(codes::SYNTAX, message, Span::new(2, 4))
            .with_suggestion("try \\ this \"now\"");
        let source = "éabc";
        let json = diagnostic.render_json(source);
        assert!(json.contains("\\\""), "{json}");
        assert!(json.contains("\\\\"), "{json}");
        assert!(json.contains("\\n"), "{json}");
        assert!(json.contains("\\t"), "{json}");
        assert!(json.contains("\\u0001"), "{json}");
        assert!(json.contains('é'), "{json}");
        assert!(json.contains("\"line\":1"), "{json}");
        assert!(json.contains("\"column\":2"), "{json}");
        assert!(json.contains("\"start\":2"), "{json}");
        assert!(json.contains("\"end\":4"), "{json}");
        assert!(diagnostic.render(source).contains("--> 1:2"));
    }
    #[test]
    fn derived_stream_error_closes_the_chain_but_not_an_aliased_source() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(
                vec![Ok("a".to_string()), Ok("b".to_string())],
                &pulls,
                &dropped,
            ),
            Span::default(),
        );
        let derived = engine.stream_map(stream.clone(), Value::Int(1), false, Span::default());
        let mut iter = engine.iterate(&derived).unwrap();
        let error = engine.next_item(&mut iter).unwrap_err();
        assert_eq!(error.code, codes::TYPE);
        let closed = engine.next_item(&mut iter).unwrap_err();
        assert_eq!(closed.code, codes::STREAM_CLOSED);
        // The source is still referenced by `stream` and keeps its position.
        let mut source_iter = engine.iterate(&stream).unwrap();
        let next = engine.next_item(&mut source_iter).unwrap().unwrap();
        assert_eq!(engine.format_value(&next).unwrap(), "b");
        assert!(!dropped.get());
    }

    #[test]
    fn derived_stream_exhaustion_releases_the_source() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(fake(Vec::new(), &pulls, &dropped), Span::default());
        let derived = engine.stream_map(stream, Value::Int(1), false, Span::default());
        let mut iter = engine.iterate(&derived).unwrap();
        assert!(engine.next_item(&mut iter).unwrap().is_none());
        assert!(
            dropped.get(),
            "exhausted derived stream releases its source"
        );
    }

    #[test]
    fn derived_stream_error_releases_an_unaliased_source() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        let derived = engine.stream_map(stream, Value::Int(1), false, Span::default());
        let mut iter = engine.iterate(&derived).unwrap();
        assert!(engine.next_item(&mut iter).is_err());
        assert!(dropped.get(), "errored derived stream releases its source");
    }

    fn consume_native(
        engine: &mut Engine,
        args: &[Value],
        _span: Span,
    ) -> Result<Value, Diagnostic> {
        let mut iter = engine.iterate(&args[0])?;
        engine.next_item(&mut iter)?;
        Ok(Value::None)
    }

    #[test]
    fn deferred_host_error_uses_the_consuming_call_span() {
        let mut engine = Engine::new();
        engine.register_native("consume", 1, Some(1), consume_native);
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        let error = engine.run(">consume(s)").unwrap_err();
        assert_eq!(error.code, codes::IO);
        assert_eq!(error.span.start, 1, "span of the consuming call");
        assert!(error.span.end > error.span.start);
    }
    #[test]
    fn loop_and_reduction_localize_deferred_errors() {
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));

        let mut engine = Engine::new();
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        let error = engine.run("i:s { >i }").unwrap_err();
        assert_eq!(error.code, codes::IO);
        assert_eq!(error.span.start, 2, "span of the iteration source");

        let mut engine = Engine::new();
        let stream = engine.make_line_stream(
            fake(vec![Err(codes::IO)], &pulls, &dropped),
            Span::default(),
        );
        engine.set_global("s", stream);
        let error = engine.run(">+/s").unwrap_err();
        assert_eq!(error.code, codes::IO);
        assert_eq!(error.span.start, 1, "span of the reduction");
    }

    #[test]
    fn fuel_covers_stream_traversal() {
        let mut engine = Engine::new();
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let lines: Vec<Result<String, &'static str>> =
            (0..100).map(|i| Ok(i.to_string())).collect();
        let stream = engine.make_line_stream(fake(lines, &pulls, &dropped), Span::default());
        engine.set_fuel(4);
        let mut iter = engine.iterate(&stream).unwrap();
        let mut error = None;
        loop {
            match engine.next_item(&mut iter) {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(diagnostic) => {
                    error = Some(diagnostic);
                    break;
                }
            }
        }
        assert_eq!(error.unwrap().code, codes::FUEL);
    }

    #[test]
    fn enumerate_stream_max_index_is_valid_then_honest() {
        let pulls = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(false));
        let mut engine = Engine::new();
        let source = engine.make_line_stream(
            fake(vec![Ok("a".to_string())], &pulls, &dropped),
            Span::default(),
        );
        let stream = engine.alloc_stream(
            StreamKind::Enumerate {
                source,
                index: i64::MAX as i128,
            },
            Span::default(),
        );
        let mut iter = engine.iterate(&stream).unwrap();
        let value = engine.next_item(&mut iter).unwrap().unwrap();
        assert_eq!(
            engine.format_value(&value).unwrap(),
            "[9223372036854775807, \"a\"]"
        );
        // Exhaustion is not a false overflow.
        assert!(engine.next_item(&mut iter).unwrap().is_none());

        let mut engine = Engine::new();
        let source = engine.make_line_stream(
            fake(
                vec![Ok("a".to_string()), Ok("b".to_string())],
                &pulls,
                &dropped,
            ),
            Span::default(),
        );
        let stream = engine.alloc_stream(
            StreamKind::Enumerate {
                source,
                index: i64::MAX as i128,
            },
            Span::default(),
        );
        let mut iter = engine.iterate(&stream).unwrap();
        assert!(engine.next_item(&mut iter).unwrap().is_some());
        // A second element would need i64::MAX + 1.
        assert_eq!(
            engine.next_item(&mut iter).unwrap_err().code,
            codes::OVERFLOW
        );
    }

    #[test]
    fn flatten_stream_buffer_is_counted_in_live_memory() {
        let mut engine = Engine::new();
        let before = engine.arena_live_bytes();
        let stream = engine.alloc_stream(
            StreamKind::Flatten {
                source: Value::None,
                pending: vec![Value::Int(1); 1000],
                index: 0,
            },
            Span::default(),
        );
        let after = engine.arena_live_bytes();
        assert!(
            after >= before + 1000 * std::mem::size_of::<Value>(),
            "persistent flatten buffer is not accounted"
        );
        drop(stream);
    }
}

#[cfg(test)]
mod lot4_tests {
    use super::*;

    fn reenter_native(
        engine: &mut Engine,
        _args: &[Value],
        _span: Span,
    ) -> Result<Value, Diagnostic> {
        engine.run("1")?;
        Ok(Value::None)
    }

    #[test]
    fn instances_are_isolated() {
        let mut first = Engine::new();
        let mut second = Engine::new();
        first.run("x=1").unwrap();
        second.run("x=2").unwrap();
        first.run(">x").unwrap();
        second.run(">x").unwrap();
        assert_eq!(first.emitted_lines(), vec!["1"]);
        assert_eq!(second.emitted_lines(), vec!["2"]);
        assert!(second.run(">y").is_err());
    }

    #[test]
    fn fuel_stops_an_infinite_program() {
        let mut engine = Engine::new();
        engine.set_fuel(10_000);
        let error = engine.run("while true {}").unwrap_err();
        assert_eq!(error.code, codes::FUEL);
    }

    #[test]
    fn deadline_stops_an_infinite_program() {
        let mut engine = Engine::new();
        engine.set_deadline_after(std::time::Duration::from_millis(20));
        let error = engine.run("while true {}").unwrap_err();
        assert_eq!(error.code, codes::DEADLINE);

        // D6 reliquat: set_deadline_after must neither erase nor extend an
        // existing deadline. A finite program keeps this biting without
        // hanging if the semantics regress (old code silently succeeded).
        let mut engine = Engine::new();
        engine.set_deadline(std::time::Instant::now());
        engine.set_deadline_after(std::time::Duration::from_secs(3600));
        let error = engine.run("1+1").unwrap_err();
        assert_eq!(error.code, codes::DEADLINE);

        // An unrepresentable duration must not erase the existing deadline.
        let mut engine = Engine::new();
        engine.set_deadline(std::time::Instant::now());
        engine.set_deadline_after(std::time::Duration::MAX);
        let error = engine.run("1+1").unwrap_err();
        assert_eq!(error.code, codes::DEADLINE);

        // A fresh engine with an unrepresentable duration installs no
        // deadline and does not panic.
        let mut engine = Engine::new();
        engine.set_deadline_after(std::time::Duration::MAX);
        engine.run(">1").unwrap();
        assert_eq!(engine.emitted_lines(), vec!["1"]);

        // An earlier candidate still tightens an existing deadline.
        let mut engine = Engine::new();
        engine.set_deadline_after(std::time::Duration::from_secs(3600));
        engine.set_deadline_after(std::time::Duration::ZERO);
        let error = engine.run("1+1").unwrap_err();
        assert_eq!(error.code, codes::DEADLINE);
    }

    #[test]
    fn memory_limit_is_accounted_and_structured() {
        let mut engine = Engine::new();
        engine.set_memory_limit(Some(16 * 1024));
        let error = engine.run("a=[1]; i:1..100000 { a=[a] }").unwrap_err();
        assert_eq!(error.code, codes::MEMORY);

        let mut engine = Engine::new();
        engine.set_memory_limit(Some(1024 * 1024));
        engine.run("a=[1]; i:1..1000 { a=[a] }").unwrap();
    }

    #[test]
    fn reentrancy_is_an_error_not_a_panic() {
        let mut engine = Engine::new();
        engine.register_native("reenter", 0, Some(0), reenter_native);
        let error = engine.run("reenter()").unwrap_err();
        assert_eq!(error.code, codes::REENTRANT);
        // The instance is still usable after the rejected re-entry.
        engine.run(">1").unwrap();
        assert_eq!(engine.emitted_lines(), vec!["1"]);
    }

    #[test]
    fn host_values_are_owned_copies() {
        let mut engine = Engine::new();
        engine.run("x=[1,2.5,\"a\",true,none]").unwrap();
        let value = engine.run("x").unwrap().last_value.unwrap();
        let host = engine.to_host_value(&value).unwrap();
        assert_eq!(
            host,
            HostValue::List(vec![
                HostValue::Int(1),
                HostValue::Float(2.5),
                HostValue::Str("a".to_string()),
                HostValue::Bool(true),
                HostValue::None,
            ])
        );

        engine.run("d={}; d[\"self\"]=d").unwrap();
        let value = engine.run("d").unwrap().last_value.unwrap();
        let host = engine.to_host_value(&value).unwrap();
        let HostValue::Dict(entries) = host else {
            panic!("expected a dict");
        };
        assert_eq!(entries[0].0, HostValue::Str("self".to_string()));
        assert_eq!(entries[0].1, HostValue::Cycle);

        assert!(matches!(
            engine.eval_source("2+3").unwrap(),
            EvalOutcome::Value(Value::Int(5))
        ));
    }

    #[test]
    fn arena_registration_is_amortized() {
        let mut engine = Engine::new();
        let mut kept = Vec::new();
        for _ in 0..10_000 {
            kept.push(engine.alloc_list(vec![]));
        }
        kept.truncate(5_000);
        for _ in 0..10_000 {
            let temporary = engine.alloc_list(vec![]);
            drop(temporary);
        }
        assert!(
            engine.arena_slots() < 25_000,
            "slots grew to {}",
            engine.arena_slots()
        );
        assert!(
            engine.arena_scans() < 10_000,
            "scans={}",
            engine.arena_scans()
        );
        drop(kept);
        engine.teardown();
        assert_eq!(engine.arena_live_objects(), 0);
    }
    #[test]
    fn capability_scope_is_intersected_with_the_granted_set() {
        let mut engine = Engine::new();
        engine.grant_all_capabilities();
        engine.set_required_capabilities([Capability::FsRead]);
        assert!(engine.has_capability(Capability::FsRead));
        assert!(!engine.has_capability(Capability::Env));

        let mut engine = Engine::new();
        engine.grant_capability(Capability::FsRead);
        engine.set_required_capabilities([Capability::FsRead, Capability::Env]);
        assert!(engine.has_capability(Capability::FsRead));
        assert!(!engine.has_capability(Capability::Env));

        let mut engine = Engine::new();
        engine.grant_capability(Capability::FsRead);
        assert!(engine.has_capability(Capability::FsRead));
        assert!(!engine.has_capability(Capability::Env));

        let mut engine = Engine::new();
        engine.grant_all_capabilities();
        engine.clear_required_capabilities();
        assert!(engine.has_capability(Capability::Env));
    }

    #[test]
    fn fuel_covers_collection_traversal() {
        let mut engine = Engine::new();
        engine.set_fuel(4);
        assert_eq!(engine.run("+/(1..100000)").unwrap_err().code, codes::FUEL);
    }

    #[test]
    fn an_already_expired_deadline_fails_immediately() {
        let mut engine = Engine::new();
        engine.set_deadline(std::time::Instant::now());
        assert_eq!(engine.run("1+1").unwrap_err().code, codes::DEADLINE);
    }

    #[test]
    fn memory_limit_is_checked_at_the_host_boundary() {
        let mut engine = Engine::new();
        engine.set_memory_limit(Some(1024));
        let literal = format!(
            "a=[{}]",
            (1..=50)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        assert_eq!(engine.run(&literal).unwrap_err().code, codes::MEMORY);
    }

    #[test]
    fn deep_value_traversals_are_bounded() {
        let mut engine = Engine::new();
        let error = engine.run("a=1; i:1..2000 { a=[a] }; >a").unwrap_err();
        assert_eq!(error.code, codes::DEPTH);

        let mut engine = Engine::new();
        engine.run("a=1; i:1..2000 { a=[a] }").unwrap();
        let value = engine.run("a").unwrap().last_value.unwrap();
        assert_eq!(engine.to_host_value(&value).unwrap_err().code, codes::DEPTH);

        let mut engine = Engine::new();
        let error = engine
            .run("a=1; b=1; i:1..2000 { a=[a]; b=[b] }; >a==b")
            .unwrap_err();
        assert_eq!(error.code, codes::DEPTH);
    }
    #[test]
    fn an_expired_deadline_is_checked_on_each_new_evaluation() {
        let mut engine = Engine::new();
        engine.set_deadline(std::time::Instant::now());
        assert_eq!(engine.run("1+1").unwrap_err().code, codes::DEADLINE);
        // Reused instance: the second evaluation must fail too.
        assert_eq!(engine.run("1+1").unwrap_err().code, codes::DEADLINE);
        // Even an evaluation with no statement to tick.
        assert_eq!(engine.run("").unwrap_err().code, codes::DEADLINE);
    }

    #[test]
    fn exhausted_fuel_fails_before_the_first_instruction() {
        let mut engine = Engine::new();
        engine.set_fuel(0);
        assert_eq!(engine.run("").unwrap_err().code, codes::FUEL);
    }

    #[test]
    fn memory_hint_accounts_in_progress_materialization() {
        let mut engine = Engine::new();
        engine.set_memory_limit(Some(1024));
        assert_eq!(
            engine
                .check_memory_hint(2048, Span::default())
                .unwrap_err()
                .code,
            codes::MEMORY
        );
        assert!(engine.check_memory_hint(512, Span::default()).is_ok());
    }
    #[test]
    fn collection_snapshots_are_budgeted_and_temporary() {
        let mut engine = Engine::new();
        let list = engine.alloc_list((0..10_000).map(Value::Int).collect());
        let Value::List(obj) = &list else {
            unreachable!()
        };
        let before = engine.arena_live_bytes();
        engine.set_fuel(4);
        let error = engine.snapshot_budgeted(obj, Span::default()).unwrap_err();
        assert_eq!(error.code, codes::FUEL);
        assert_eq!(engine.arena_live_bytes(), before);

        let mut engine = Engine::new();
        let list = engine.alloc_list((0..10_000).map(Value::Int).collect());
        let Value::List(obj) = &list else {
            unreachable!()
        };
        engine.set_memory_limit(Some(1024));
        let error = engine.snapshot_budgeted(obj, Span::default()).unwrap_err();
        assert_eq!(error.code, codes::MEMORY);

        let mut engine = Engine::new();
        let list = engine.alloc_list((0..1000).map(Value::Int).collect());
        let Value::List(obj) = &list else {
            unreachable!()
        };
        let before = engine.arena_live_bytes();
        let snapshot = engine.snapshot_budgeted(obj, Span::default()).unwrap();
        assert_eq!(snapshot.len(), 1000);
        drop(snapshot);
        assert_eq!(engine.arena_live_bytes(), before);
    }
    #[test]
    fn temporary_allocations_are_cumulative_and_released() {
        let mut engine = Engine::new();
        engine.set_memory_limit(Some(1024));
        let mut first = engine.temporary_guard();
        first.grow(600);
        assert!(engine.check_temporary_memory(Span::default()).is_ok());
        let mut second = engine.temporary_guard();
        second.grow(600);
        assert_eq!(
            engine
                .check_temporary_memory(Span::default())
                .unwrap_err()
                .code,
            codes::MEMORY
        );
        assert_eq!(engine.temporary_bytes(), 1200);
        drop(second);
        assert!(engine.check_temporary_memory(Span::default()).is_ok());
        drop(first);
        assert_eq!(engine.temporary_bytes(), 0);
    }
}

#[test]
fn format_depth_limit_reports_error() {
    // Build nested lists deeper than MAX_VALUE_DEPTH.
    let mut value = Value::Int(1);
    let mut engine = Engine::new();
    for _ in 0..140 {
        value = engine.make_list(vec![value]);
    }
    let err = engine.format_value(&value).unwrap_err();
    assert_eq!(err.code, codes::DEPTH);
}

#[test]
fn engine_usable_after_memory_error_during_format() {
    let mut engine = Engine::new();
    // Force memory failure during formatting by setting a tiny limit.
    engine.set_memory_limit(Some(64));
    let big = engine.make_list((0..200).map(Value::Int).collect());
    let err = engine.format_value(&big).unwrap_err();
    assert_eq!(err.code, codes::MEMORY);
    // Engine should still answer simple requests after the error.
    engine.set_memory_limit(None);
    let out = engine.eval_source("1+1").unwrap();
    assert!(matches!(out, EvalOutcome::Value(Value::Int(2))));
}

#[test]
fn engine_usable_after_fuel_error_during_format() {
    let mut engine = Engine::new();
    let big = engine.make_list((0..5000).map(Value::Int).collect());
    engine.set_fuel(10);
    let err = engine.format_value(&big).unwrap_err();
    assert_eq!(err.code, codes::FUEL);
    // Reset fuel and ensure engine is usable.
    engine.set_fuel(u64::MAX);
    let out = engine.eval_source("2+2").unwrap();
    assert!(matches!(out, EvalOutcome::Value(Value::Int(4))));
}
