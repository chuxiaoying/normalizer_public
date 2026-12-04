use math::domains::primitive::registry::{func_return_type, register_func, FuncSemantics};
use math::{func_semantics, Lit, Primitive};
use std::{
    panic,
    sync::{Arc, Barrier},
    thread,
};

#[test]
fn racing_contract_conflicts_leave_the_winning_registration_usable() {
    for round in 0..16 {
        let name = format!("concurrent_contract_{round}");
        let barrier = Barrier::new(8);
        thread::scope(|scope| {
            let mut calls = Vec::new();
            for result_type in [Primitive::Number, Primitive::Boolean].repeat(4) {
                let name = &name;
                let barrier = &barrier;
                calls.push(scope.spawn(move || {
                    barrier.wait();
                    let result = panic::catch_unwind(|| {
                        register_func(name, vec![], Some(result_type), FuncSemantics::default())
                    });
                    (result_type, result)
                }));
            }

            let mut winners = Vec::new();
            for call in calls {
                let (result_type, result) = call.join().unwrap();
                match result {
                    Ok(key) => winners.push((result_type, key)),
                    Err(payload) => {
                        let diagnostic = payload.downcast_ref::<String>().unwrap();
                        assert!(diagnostic.contains("[NORM-INVARIANT] conflicting contracts"));
                    }
                }
            }
            assert_eq!(winners.len(), 4);
            let (result_type, key) = winners[0];
            assert!(winners.iter().all(|winner| *winner == (result_type, key)));
            assert_eq!(func_return_type(key), Some(result_type));
        });
    }
}

#[test]
fn conflicting_registration_preserves_the_original_evaluator() {
    let contract = |offset: i64| {
        FuncSemantics::pure_function().with_evaluator(Arc::new(move |args| match args {
            [Lit::Int(value)] => value.checked_add(offset).map(Lit::Int),
            _ => None,
        }))
    };
    let register = |semantics| {
        register_func(
            "registration_test_offset",
            vec![Primitive::Number],
            Some(Primitive::Number),
            semantics,
        )
    };

    let original = contract(1);
    let key = register(original.clone());
    assert_eq!(register(original), key);
    let conflict = panic::catch_unwind(|| register(contract(2))).unwrap_err();
    assert_eq!(
        conflict.downcast_ref::<String>().map(String::as_str),
        Some("[NORM-INVARIANT] conflicting contracts for canonical operation registration_test_offset")
    );

    let evaluate = func_semantics(key).evaluator.unwrap();
    assert_eq!(evaluate(&[Lit::Int(5)]), Some(Lit::Int(6)));
}
