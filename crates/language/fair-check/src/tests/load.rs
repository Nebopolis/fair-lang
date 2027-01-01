//! The words of what the load check finds: the terms of a sum and the factor
//! that is not known.

use super::Design;
use crate::codes::LoadCode;
use fair_base::{DeclaredCode, Plainly};

/// The words of each load finding in `text`, one line each.
fn said(text: &str) -> Vec<String> {
    let design = Design::load(text);
    let checked = design.checked();
    let load = checked.findings().filter(|shown| {
        let code: &'static DeclaredCode = shown.code();
        LoadCode::DECLARED.contains(&code)
    });
    load.map(|shown| Plainly(&shown.message()).to_string())
        .collect()
}

/// A store that holds 4 calls at once and a limit of 2s on its one op.
const STORE: &str = "use std.clock\nuse std.load\ninterface Rows\n  op List(text) → int\n    via \
    clock.limit { most = 2s }\ncomponent client\ncomponent gateway\ncomponent store\n  via \
    load.capacity { most = 4 }\n";

#[test]
fn an_over_finding_names_each_flow_and_each_term_of_the_sum() {
    let text = format!(
        "{STORE}flow client → store {{ Rows.List }}\n  via load.rate {{ most = 5, per = 1s }}\n\
         flow gateway → store {{ Rows.List }}\n  via load.rate {{ most = 3, per = 1s }}\n  via \
         load.hedged {{ copies = 2 }}\n"
    );
    let all = said(&text).join("\n");
    assert!(all.contains("holds 4 calls at once"), "{all}");
    assert!(all.contains("its flows bring 22"), "{all}");
    assert!(all.contains("5/s × 1 copies × 1 tries × 2s = 10"), "{all}");
    assert!(
        all.contains(", from `a.gateway` over `a.Rows.List` 3/s × 2 copies × 1 tries × 2s = 12"),
        "{all}"
    );
}

#[test]
fn an_op_with_no_limit_is_a_hold_that_is_not_known() {
    let text = "use std.load\ninterface Rows\n  op List(text) → int\ncomponent client\ncomponent \
        store\n  via load.capacity { most = 4 }\nflow client → store { Rows.List }\n  via \
        load.rate { most = 1, per = 1s }\n";
    let all = said(text).join("\n");
    assert!(all.contains("has no clock.limit"), "{all}");
}

#[test]
fn a_flows_own_limit_that_is_tighter_than_the_ops_sets_the_hold() {
    let text = format!(
        "{STORE}flow client → store {{ Rows.List }}\n  via load.rate {{ most = 5, per = 1s }}\n  via \
         clock.limit {{ most = 500ms }}\n"
    );
    assert_eq!(said(&text), Vec::<String>::new());
}

#[test]
fn a_flow_that_carries_etc_holds_over_each_op_its_receiver_takes() {
    let text = format!(
        "{STORE}  rule r_list must when Rows.List then answer ≥ 0\nflow client → store \
         {{ etc }}\n  via load.rate {{ most = 5, per = 1s }}\n"
    );
    let all = said(&text).join("\n");
    assert!(
        all.contains("over `a.Rows.List` 5/s × 1 copies × 1 tries × 2s = 10"),
        "{all}"
    );
}

#[test]
fn a_flow_that_carries_etc_holds_over_an_op_a_rule_of_no_component_serves() {
    let text = format!(
        "{STORE}rule r_list must when Rows.List then answer ≥ 0\nflow client → store {{ etc \
         }}\n  via load.rate {{ most = 5, per = 1s }}\n"
    );
    let all = said(&text).join("\n");
    assert!(
        all.contains("over `a.Rows.List` 5/s × 1 copies × 1 tries × 2s = 10"),
        "{all}"
    );
}

#[test]
fn a_capacity_that_is_no_number_is_not_known() {
    let text = "use std.load\ncomponent store\n  via load.capacity { most = 1 / 0 }\n";
    let all = said(text).join("\n");
    assert!(
        all.contains("holds a number of calls the check does not compute"),
        "{all}"
    );
}

#[test]
fn a_detached_op_has_no_limit_and_holds_nothing() {
    let text = "\
use std.clock
use std.load
use std.process
via clock.limit { most = 10s }
interface Jobs
  op Spawn(text) → int
    via process.detached
component client
component runner
  via load.capacity { most = 1 }
flow client → runner { Jobs.Spawn }
  via load.rate { most = 10, per = 1s }
";
    assert_eq!(said(text), Vec::<String>::new());

    // Direct Eval::ends_within check on the detached op returns None even with a folder limit.
    let design = Design::load(text);
    let model = design.modelled();
    let op = model
        .declared::<fair_sema::model::declared::kind::Op>()
        .next()
        .expect("Spawn op");
    let line = model.lines().next();
    let mut eval = fair_interp::eval::Eval::over(design.interpreted());
    assert_eq!(eval.ends_within(op, line).expect("evaluates"), None);
}

#[test]
fn a_reply_flow_into_a_fan_out_sender_does_not_make_downstream_load_unknown() {
    let text = "\
use std.clock
use std.load
use std.observed
enum gst = idle | waiting
enum gev = req | reply
record gw { state: gst }
interface Work
  op Run(text) → int
    via clock.limit { most = 1s }
component client
  via observed.outside
component gateway
  var g: gw
  machine gm over gw.state on gev initial idle
    idle on req → waiting do Work.Run(\"x\")
    waiting on reply → idle
    idle on reply → stay
    waiting on req → stay
component worker
  via load.capacity { most = 4 }
  rule r_run must when Work.Run then send(reply)
flow client → gateway { req }
  via load.rate { most = 2, per = 1s }
flow gateway → worker { Work.Run }
  via load.fan_out { calls = 2 }
flow worker → gateway { reply }
";
    // 2/s * 2 calls * 1s = 4 <= capacity 4, and the unrated reply flow causes no warning.
    assert_eq!(said(text), Vec::<String>::new());

    // Raising fan_out to 3 exceeds capacity 4 with exact load 6 and still no unknown warning.
    let over = text.replace("calls = 2", "calls = 3");
    let findings = said(&over);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(
        findings[0].contains("holds 4 calls at once, and its flows bring 6"),
        "{}",
        findings[0]
    );
}

#[test]
fn a_reply_step_that_fans_out_downstream_still_reports_unknown_rate() {
    let text = "\
use std.clock
use std.load
use std.observed
enum gst = idle | waiting
enum gev = req | reply
record gw { state: gst }
interface Work
  op Run(text) → int
    via clock.limit { most = 1s }
component client
  via observed.outside
component gateway
  var g: gw
  machine gm over gw.state on gev initial idle
    idle on req → waiting do Work.Run(\"x\")
    waiting on reply → idle do Work.Run(\"y\")
    idle on reply → stay
    waiting on req → stay
component worker
  via load.capacity { most = 4 }
  rule r_run must when Work.Run then send(reply)
flow client → gateway { req }
  via load.rate { most = 1, per = 1s }
flow gateway → worker { Work.Run }
  via load.fan_out { calls = 1 }
flow worker → gateway { reply }
";
    let all = said(text).join("\n");
    assert!(all.contains("has no load.rate"), "{all}");
}

/// A page whose op runs `page`, which calls a gateway `api` on a quota, and
/// whose `page_fn` and `out` are its function and its flow to the gateway.
fn handler(page_fn: &str, out: &str) -> String {
    format!(
        "use std.clock\nuse std.cost\nuse std.load\nuse std.observed\n\
         record card {{ n: int }}\nrecord review {{ cards: list[card] }}\n\
         interface Rows\n  op Get(card) → int\n    via clock.limit {{ most = 1s }}\n\
         interface Front\n  op Page(review) → int\n    via cost.runs {{ body = page }}\n    \
           via clock.limit {{ most = 1s }}\n\
         component user\n  via observed.outside\n\
         component front\n  via load.capacity {{ most = 10 }}\n\
         component api\n  via observed.outside\n  via load.capacity {{ most = 5 }}\n\
         cost.quota card_reads {{ of = api, scope = \"program\", shared = \"every user\", \
           source = \"the gateway\" }}\n\
         fn get_card(n: int) → int = 1\n  via cost.call {{ to = api, quota = card_reads }}\n\
         {page_fn}\
         flow user → front {{ Front.Page }}\n  via load.rate {{ most = 2, per = 1s }}\n\
         flow front → api {{ Rows.Get }}\n{out}"
    )
}

/// A page that looks up each card of a review, with no bound on the cards.
const EACH_CARD: &str = "fn page(r: review) → int = length(each c ∈ r.cards · get_card(c.n))\n  \
    via cost.budget { within = review, calls_within = review }\n";

/// A page that looks up two cards.
const TWO_CARDS: &str = "fn page(r: review) → int = get_card(1) + get_card(2)\n  \
    via cost.budget\n";

#[test]
fn calls_that_grow_with_a_factor_exhaust_each_capacity_and_quota_whatever_their_numbers() {
    let text = handler(EACH_CARD, "  via load.retries { most = 2 }\n");
    let [said] = &said(&text)[..] else {
        panic!("one finding: {:#?}", said(&text));
    };
    assert!(
        said.starts_with("the calls over the flow from `a.front` to `a.api` grow without bound"),
        "{said}"
    );
    assert!(
        said.contains("the load.capacity of `a.api`, 5 calls at once"),
        "{said}"
    );
    assert!(
        said.contains("the load.capacity of `a.front`, 10 calls at once"),
        "{said}"
    );
    assert!(
        said.contains("`a.card_reads`, a rate limit of `a.api`"),
        "{said}"
    );
    assert!(
        said.contains(
            "`a.Front.Page` from `a.user` at 2/s × 1 copies × 1 tries × `a.review.cards` calls \
             of `a.get_card` × 1 copies × 3 tries over the flow"
        ),
        "{said}"
    );
}

#[test]
fn growth_that_enters_a_circle_of_flows_is_found_in_every_order_of_the_flows() {
    let hop = |from: &str, to: &str| {
        format!("flow {from} → {to} {{ Rows.Get }}\n  via load.fan_out {{ calls = 1 }}\n")
    };
    let base =
        handler(EACH_CARD, "") + "component b\ncomponent c\n  via load.capacity { most = 3 }\n";
    let [ab, bc, ca] = [hop("api", "b"), hop("b", "c"), hop("c", "api")];
    let orders = [[&ab, &bc, &ca], [&ca, &bc, &ab], [&bc, &ca, &ab]];
    for order in orders {
        let text = base.clone() + &order.map(String::as_str).concat();
        let all = said(&text);
        for flow in ["`a.front` to `a.api`", "`a.b` to `a.c`", "`a.c` to `a.api`"] {
            let grows = format!("the calls over the flow from {flow} grow without bound");
            assert!(
                all.iter().any(|one| one.starts_with(&grows)),
                "{grows}: {all:#?}"
            );
        }
        assert!(
            !all.iter().any(|one| one.contains("rests on itself")),
            "{all:#?}"
        );
    }
}

#[test]
fn a_handler_that_does_not_cancel_under_a_limit_adds_a_copy_for_each_retry() {
    let limited = EACH_CARD.replace(
        "calls_within = review }\n",
        "calls_within = review }\n  via clock.limit { most = 60s }\n  via clock.cancel { stops = false }\n",
    );
    let all = said(&handler(&limited, "")).join("\n");
    assert!(
        all.contains(
            "× 1 copies × 1 tries over the flow, and its function does not stop them when its \
             caller stops waiting, so each reload or retry after its clock.limit of 60s adds a \
             whole copy"
        ),
        "{all}"
    );
    let stops = limited.replace("stops = false", "stops = true");
    let all = said(&handler(&stops, "")).join("\n");
    assert!(!all.contains("adds a whole copy"), "{all}");
}

#[test]
fn calls_a_constant_bounds_take_their_count_from_a_fan_out_and_are_an_uncounted_term_without_one() {
    // A bounded number with no count is no finding of its own.
    assert_eq!(said(&handler(TWO_CARDS, "")), Vec::<String>::new());
    // It is no zero either: it stands beside a counted flow past the capacity.
    let beside = handler(
        TWO_CARDS,
        "flow user → api { Rows.Get }\n  via load.rate { most = 6, per = 1s }\n",
    );
    let [said_beside] = &said(&beside)[..] else {
        panic!("one finding: {:#?}", said(&beside));
    };
    assert!(
        said_beside.contains("`a.api` holds 5 calls at once, and its flows bring at least 6"),
        "{said_beside}"
    );
    assert!(
        said_beside.contains(
            "from `a.front` over `a.Rows.Get` a bounded number of calls no load.fan_out counts"
        ),
        "{said_beside}"
    );
    let counted = handler(
        TWO_CARDS,
        "  via load.fan_out { calls = 2 }\n  via load.retries { most = 2 }\n",
    );
    let [said] = &said(&counted)[..] else {
        panic!("one finding: {:#?}", said(&counted));
    };
    assert!(
        said.contains("`a.api` holds 5 calls at once, and its flows bring 12"),
        "{said}"
    );
}

#[test]
fn a_fan_out_stated_on_calls_that_grow_is_a_conflict() {
    let text = handler(EACH_CARD, "  via load.fan_out { calls = 3 }\n");
    let design = Design::load(&text);
    let checked = design.checked();
    let codes: Vec<&'static DeclaredCode> = checked.findings().map(|shown| shown.code()).collect();
    assert!(
        codes.contains(&LoadCode::Conflict.declared()),
        "{:#?}",
        said(&text)
    );
    assert!(
        codes.contains(&LoadCode::Unbounded.declared()),
        "{:#?}",
        said(&text)
    );
}

/// A store behind the gateway, which holds 3 calls at once, and a flow to
/// it whose fan-out `fan` states.
fn store_behind(fan: &str) -> String {
    format!(
        "component db\n  via load.capacity {{ most = 3 }}\n\
         interface Store\n  op Read(int) → int\n    via clock.limit {{ most = 1s }}\n\
         fn read(n: int) → int = 1\n  via cost.call {{ to = db }}\n\
         fn get_row(c: card) → int = read(1) + read(2)\n  via cost.budget\n\
         flow api → db {{ Store.Read }}\n{fan}"
    )
}

#[test]
fn growth_carries_on_downstream_and_its_flows_ends_have_no_other_load_finding() {
    // An op with no limit to the gateway would make its load unknown, but calls that grow exhaust it.
    let unheld = "interface Admin\n  op Ping(card) → int\nflow user → api { Admin.Ping }\n  via \
        load.rate { most = 1, per = 1s }\n";
    let stated = handler(
        EACH_CARD,
        &format!(
            "{unheld}{}",
            store_behind("  via load.fan_out { calls = 2 }\n")
        ),
    );
    let all = said(&stated);
    assert_eq!(all.len(), 2, "{all:#?}");
    assert!(
        all[1].contains("exhausts each of these: the load.capacity of `a.db`, 3 calls at once"),
        "{all:#?}"
    );
    assert!(
        all[1].contains(", then × 2 calls each over the flow from `a.api` to `a.db`"),
        "{all:#?}"
    );
    // A feed with no rate leaves the growth another feed brings standing.
    let unrated = "interface Admin\n  op Ping(card) → int\nflow user → api { Admin.Ping }\n";
    let ran = handler(EACH_CARD, &format!("{unrated}{}", store_behind(""))).replace(
        "op Get(card) → int\n",
        "op Get(card) → int\n    via cost.runs { body = get_row }\n",
    );
    let all = said(&ran).join("\n");
    assert!(
        all.contains(
            ", then × a bounded number of calls each over the flow from `a.api` to `a.db`"
        ),
        "{all}"
    );
}

#[test]
fn a_counted_feed_beside_an_uncounted_one_keeps_its_term_downstream() {
    let feeds = format!(
        "flow user → api {{ Rows.Get }}\n  via load.rate {{ most = 2, per = 1s }}\n{}",
        store_behind("  via load.fan_out { calls = 2 }\n")
    );
    let all = said(&handler(TWO_CARDS, &feeds)).join("\n");
    assert!(
        all.contains("`a.db` holds 3 calls at once, and its flows bring at least 4"),
        "{all}"
    );
    assert!(
        all.contains(
            "from `a.api` over `a.Store.Read` 4/s × 1 copies × 1 tries × 1s = 4 and a bounded \
             number of calls no load.fan_out counts"
        ),
        "{all}"
    );
}

#[test]
fn calls_that_grow_downstream_of_an_uncounted_flow_are_unbounded() {
    let grows = "fn get_rows(r: review) → int = length(each c ∈ r.cards · read(c.n))\n  \
        via cost.budget { within = review, calls_within = review }\n";
    let text = handler(TWO_CARDS, &format!("{grows}{}", store_behind(""))).replace(
        "op Get(card) → int\n",
        "op Get(review) → int\n    via cost.runs { body = get_rows }\n",
    );
    let all = said(&text).join("\n");
    assert!(
        all.contains(
            "the calls over the flow from `a.api` to `a.db` grow without bound, so a bounded \
             number of calls upstream exhausts each of these: the load.capacity of `a.db`, 3 \
             calls at once"
        ),
        "{all}"
    );
}

#[test]
fn a_call_to_an_op_the_flow_carries_counts_toward_it() {
    let text = handler(EACH_CARD, "").replace("to = api,", "to = Rows.Get,");
    let all = said(&text).join("\n");
    assert!(
        all.contains("`a.card_reads`, a rate limit of `a.api`"),
        "{all}"
    );
}

#[test]
fn an_op_that_is_a_command_of_its_own_adds_copies_by_its_own_cancellation() {
    let text = handler(EACH_CARD, "").replace(
        "via cost.runs { body = page }\n",
        "via cost.runs { body = page }\n    via cost.budget { within = review, calls_within = review }\n    \
         via clock.cancel { stops = false }\n",
    );
    let all = said(&text).join("\n");
    assert!(
        all.contains("each reload or retry after its clock.limit of 1s adds a whole copy"),
        "{all}"
    );
}
