//! The saved words of a step a finding names, one for each way a step is made.

use fair_base::{Name, Word};

use crate::model::machine::{NamedBy, NamedCase, NamedStep, OtherwiseAnswer};

fn case() -> NamedCase<Name> {
    NamedCase {
        transition: fair_base::fixed!(Name, "t"),
        case: 1,
        on: 2,
    }
}

fn word(by: NamedBy<Name>) -> String {
    let step = NamedStep {
        machine: fair_base::fixed!(Name, "m"),
        by,
    };
    step.word().to_string()
}

#[test]
fn each_way_a_step_is_made_has_its_saved_word() {
    assert_eq!(word(NamedBy::Case(case())), "m~case~t~1~2");
    assert_eq!(
        word(NamedBy::Otherwise(OtherwiseAnswer::Stays)),
        "m~otherwise~stays"
    );
    assert_eq!(word(NamedBy::Restart), "m~restart");
    assert_eq!(
        word(NamedBy::Crash {
            of: case(),
            call: 3
        }),
        "m~crash~t~1~2~3"
    );
    assert_eq!(
        word(NamedBy::Served(fair_base::fixed!(Name, "op"))),
        "m~served~op"
    );
}
