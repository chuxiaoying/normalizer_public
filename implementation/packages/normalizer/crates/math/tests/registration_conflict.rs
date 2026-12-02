use math::domains::primitive::registry::{func_return_type, register_func, FuncSemantics};
use math::Primitive;
use std::{panic, sync::Barrier, thread};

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
