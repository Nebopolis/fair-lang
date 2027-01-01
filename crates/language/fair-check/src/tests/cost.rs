//! What the cost check finds of commands `via cost.budget`.

use super::Design;
use crate::codes::CostCode;
use crate::{Breach, CommandCost, CostGrade};
use fair_base::{DeclaredCode, Plainly, Severity};
use fair_interp::cost::Unit;

/// The severity, code and words of each cost finding of `text`, and what
/// the check weighs of each command.
fn checked(
    text: &str,
) -> (
    Vec<(Severity, &'static DeclaredCode, String)>,
    Vec<CommandCost>,
) {
    let design = Design::load(&format!("use std.cost\n{text}"));
    let checked = design.checked();
    let found = checked
        .findings()
        .map(|shown| {
            (
                shown.severity(),
                shown.code(),
                Plainly(&shown.message()).to_string(),
            )
        })
        .collect();
    (found, checked.costs().to_vec())
}

/// The findings of `text` of the code `code`, each with its severity.
fn of(text: &str, code: CostCode) -> Vec<(Severity, String)> {
    let (found, _) = checked(text);
    let found = found
        .into_iter()
        .filter(|(_, one, _)| *one == code.declared());
    found.map(|(severity, _, said)| (severity, said)).collect()
}

/// The command named `name` in what the check weighs of `text`.
fn command(text: &str, name: &str) -> CommandCost {
    let (_, costs) = checked(text);
    let found = costs
        .into_iter()
        .find(|cost| cost.command.to_string() == name);
    found.expect("the command")
}

/// The grade of the command named `name` of `text`.
fn grade(text: &str, name: &str) -> CostGrade {
    command(text, name).weighed.expect("weighed").grade
}

/// How many factors the product that sets the grade of the command named
/// `name` of `text` multiplies.
fn factors(text: &str, name: &str) -> u32 {
    command(text, name).weighed.expect("weighed").factors
}

/// The worst product against its budget of `unit` of the command named
/// `name` of `text`, in words, where it spends any: the one that sets its
/// grade where that one counts `unit`.
fn worst_of(text: &str, name: &str, unit: Unit) -> Option<String> {
    let weighed = command(text, name).weighed.expect("weighed");
    let setting = (weighed.unit == unit).then_some(weighed.worst);
    let other = weighed.others.into_iter().find(|(one, _)| *one == unit);
    let worst = setting.or(other.map(|(_, said)| said));
    worst.map(|said| Plainly(&said).to_string())
}

/// The product that sets the grade of the command named `name` of `text`, in words.
fn worst(text: &str, name: &str) -> String {
    Plainly(&command(text, name).weighed.expect("weighed").worst).to_string()
}

/// An instance's accounts, each with its cards, each with its
/// transactions; an account's transactions and an instance's cards are
/// unions of their members', and `commands` read them.
fn store(commands: &str) -> String {
    format!(
        "record card {{ n: int, transactions: list[int] }}\n\
         record account {{ cards: list[card], transactions: list[int] \
           via cost.union {{ over = account.cards, of = card.transactions }} }}\n\
         record instance {{ accounts: list[account], cards: list[card] \
           via cost.union {{ over = instance.accounts, of = account.cards }} }}\n{commands}"
    )
}

#[test]
fn a_union_reads_each_owner_s_fan_out_and_a_budget_admits_what_its_scope_owns() {
    let text = store(
        "fn owned(a: account) → int = count c ∈ a.cards · c.n > 0\n  \
           via cost.budget { within = account }\n\
         fn whole(i: instance) → int = count c ∈ i.cards · c.n > 0\n  \
           via cost.budget { within = account }\n\
         fn wide(i: instance) → int = count c ∈ i.cards · c.n > 0\n  \
           via cost.budget { within = instance }\n",
    );
    assert_eq!(grade(&text, "a.owned"), CostGrade::InBudget);
    assert_eq!(grade(&text, "a.wide"), CostGrade::InBudget);
    assert_eq!(factors(&text, "a.whole"), 2);
    let [(Severity::Error, said)] = &of(&text, CostCode::OverBudget)[..] else {
        panic!("one read past its budget");
    };
    assert!(
        said.starts_with("`a.whole` reads `a.instance.accounts`"),
        "{said}"
    );
}

#[test]
fn a_loop_that_reads_its_owner_s_whole_collection_for_each_member_is_a_blowup_at_any_scope() {
    let text = store(
        "fn each_card(a: account) → set[int] = each c ∈ a.cards · count t ∈ a.transactions · t > 0\n  \
           via cost.budget { all = true }\n",
    );
    let [(Severity::Error, said)] = &of(&text, CostCode::Blowup)[..] else {
        panic!("one blowup");
    };
    assert!(
        said.contains("reads `a.account.cards` more than once"),
        "{said}"
    );
    assert!(said.contains("`a.account.cards`^2"), "{said}");
    assert!(said.contains("`a.card.transactions`"), "{said}");
}

#[test]
fn a_union_states_what_a_loop_over_each_member_s_set_reads() {
    let each = "fn spend(a: account) → set[int] = each c ∈ a.cards · count t ∈ c.transactions · t > 0\n  \
        via cost.budget { within = account.transactions }\n";
    assert_eq!(grade(&store(each), "a.spend"), CostGrade::InBudget);
    let own = store(each).replace(
        " via cost.union { over = account.cards, of = card.transactions }",
        "",
    );
    assert_eq!(
        grade(&own, "a.spend"),
        CostGrade::Breach(Breach::OverBudget)
    );
    let misread = store(each).replace("of = card.transactions", "of = account.cards");
    let undecided = of(&misread, CostCode::Undecided);
    assert!(
        matches!(&undecided[..], [(_, said)] if said.contains("size of `a.account.transactions`")),
        "{undecided:?}"
    );
}

#[test]
fn a_cap_takes_the_factor_it_caps_out_of_a_product() {
    let text = store(
        "fn spend(a: account) → set[int] = each c ∈ a.cards · count t ∈ c.transactions · t > 0\n  \
           via cost.budget { within = account }\n",
    );
    assert_eq!(factors(&text, "a.spend"), 2);
    let capped = text.replace(
        "cards: list[card], transactions",
        "cards: (list[card] where length(self) ≤ 50), transactions",
    );
    assert_eq!(worst(&capped, "a.spend"), "`a.card.transactions`");
    // A number bounds a union's product as a whole.
    let union = text.replace(
        "transactions: list[int] via",
        "transactions: (list[int] where length(self) ≤ 100) via",
    );
    let whole =
        "fn whole(a: account) → int = count t ∈ a.transactions · t > 0\n  via cost.budget\n";
    assert_eq!(
        grade(&format!("{union}{whole}"), "a.whole"),
        CostGrade::InBudget
    );
}

#[test]
fn an_order_hint_orders_the_listing_and_changes_no_finding() {
    let text = "record row { n: int }\nrecord owner { small: list[row], large: list[row] }\n\
        fn a_small(o: owner) → int = count r ∈ o.small · r.n > 0\n  via cost.budget { within = owner }\n\
        fn b_large(o: owner) → int = count r ∈ o.large · r.n > 0\n  via cost.budget { within = owner }\n";
    let hinted = text.replace(
        "large: list[row]",
        "large: list[row] via cost.order { log10 = 6 }",
    );
    let rank = |text: &str, name: &str| command(text, name).rank;
    assert_eq!((rank(text, "a.a_small"), rank(text, "a.b_large")), (1, 1));
    assert!(rank(&hinted, "a.b_large") < rank(&hinted, "a.a_small"));
    assert_eq!(checked(text).0, checked(&hinted).0);
    assert!(worst(&hinted, "a.b_large").contains("~10^6"));
}

/// An account whose cards this month `create_card` adds while the plan's
/// limit allows, `month_start` empties, and `extra` moves between plans,
/// with the commands `commands` over an unpaid account.
fn subscription(paid_limit: &str, extra: &str, commands: &str) -> String {
    format!(
        "enum plan = free | starter | paid\n  subset unpaid = free | starter\n\
         enum sub_event = create_card | subscription_cancelled | month_start\nenum sub_state = open\n\
         const free_limit: int = 50\nconst paid_limit: int = {paid_limit}\n\
         record card {{ n: int, transactions: list[int] }}\n\
         record account {{ state: sub_state, plan: plan, cards_this_month: list[card], \
           fixed_cards: (list[card] where length(self) ≤ 10) }}\n\
         var acct: account\n\
         machine subscription over acct.state on sub_event initial open otherwise stay\n  \
           open on create_card\n    \
             | plan ∈ unpaid ∧ length(cards_this_month) < free_limit → stay do add_card\n    \
             | plan = paid ∧ length(cards_this_month) < paid_limit → stay do add_card\n  \
           open on month_start → stay do reset\n\
         {extra}\
         effect add_card writes cards_this_month\n  \
           rule r_add must then length(cards_this_month') = length(cards_this_month) + 1\n\
         effect reset writes cards_this_month\n  \
           rule r_reset must then length(cards_this_month') = 0\n\
         effect to_free writes plan\n  rule r_free must then plan' := free\n{commands}"
    )
}

const CANCEL: &str = "  open on subscription_cancelled\n    | plan = paid → stay do to_free\n";
const HOLE: &str = "? where result > free_limit";

/// A scan of the unpaid account's cards this month, `times` each card's
/// transactions or not, with `tolerate` where given.
fn scan(times: bool, tolerate: &str) -> String {
    let each = if times {
        "count t ∈ c.transactions · t > 0"
    } else {
        "c.n"
    };
    format!(
        "fn checks(a: account) → set[int]\n  \
           | _ when a.plan ∈ unpaid → (each c ∈ a.cards_this_month · {each})\n  \
           | else → {{}}\n  via cost.budget {{ within = account }}\n{tolerate}"
    )
}

#[test]
fn a_transition_that_breaks_a_constant_limit_is_a_regime_that_names_it() {
    assert_eq!(
        grade(&subscription(HOLE, "", &scan(true, "")), "a.checks"),
        CostGrade::InBudget
    );
    let text = subscription(HOLE, CANCEL, &scan(true, ""));
    let [(Severity::Warning, said)] = &of(&text, CostCode::Regime)[..] else {
        panic!("one regime");
    };
    assert!(
        said.contains("`a.account.cards_this_month` at most 50"),
        "{said}"
    );
    assert!(
        said.contains(
            "then at most `a.paid_limit` after step `a.sub_state.open` on `a.sub_event.subscription_cancelled`"
        ),
        "{said}"
    );
    assert!(said.contains("an unbounded multiple"), "{said}");
}

/// A tolerance of a month's cards that names `names`.
fn tolerate(names: &str) -> String {
    format!("  via cost.tolerate {{ why = \"a monthly report\"{names} }}\n")
}

const MONTH: &str = ", regime = { account.cards_this_month }";

#[test]
fn a_tolerance_accepts_the_finding_it_names_and_no_other() {
    let tolerated = subscription(HOLE, CANCEL, &scan(true, &tolerate(MONTH)));
    let [(Severity::Expected, said)] = &of(&tolerated, CostCode::Regime)[..] else {
        panic!("one expected regime");
    };
    assert!(said.contains("tolerated: a monthly report"), "{said}");
    assert_eq!(of(&tolerated, CostCode::Undecided), Vec::new());
    // A blowup of the same command fires, and the regime it names is still there.
    let twice = tolerated.replace(
        "count t ∈ c.transactions · t > 0",
        "count t ∈ c.transactions · (count u ∈ c.transactions · u > t) > 0",
    );
    let [(Severity::Error, said)] = &of(&twice, CostCode::Blowup)[..] else {
        panic!("one blowup");
    };
    assert!(
        said.contains("reads `a.card.transactions` more than once"),
        "{said}"
    );
    assert_eq!(of(&twice, CostCode::Undecided), Vec::new());
    // A blowup's tolerance leaves the regime its product rests on firing with it.
    let blowup = twice.replace(MONTH, ", blowup = { card.transactions }");
    assert!(
        matches!(&of(&blowup, CostCode::Blowup)[..], [(Severity::Error, _)]),
        "the regime under the blowup fires"
    );
    let both = twice.replace(MONTH, &format!("{MONTH}, blowup = {{ card.transactions }}"));
    assert!(
        matches!(&of(&both, CostCode::Blowup)[..], [(Severity::Expected, _)]),
        "both named, both accepted"
    );
    // A blowup of a factor the budget admits once is no read past it.
    let rows = "record row { n: int }\nrecord owner { txs: list[row] }\n\
        fn f(o: owner) → int = count t ∈ o.txs · (count u ∈ o.txs · u.n > t.n) > 0\n  \
          via cost.budget { within = owner.txs }\n  \
          via cost.tolerate { why = \"w\", blowup = { owner.txs } }\n";
    assert_eq!(grade(rows, "a.f"), CostGrade::Tolerated);
}

#[test]
fn a_tolerance_covers_a_caller_s_finding_only_where_the_callee_reads_it() {
    let callers = "fn page(a: account) → set[int] = checks(a)\n  via cost.budget { within = account }\n\
        fn own_page(a: account) → set[int]\n  \
          | _ when a.plan ∈ unpaid → checks(a) ∪ (each c ∈ a.cards_this_month · c.n)\n  \
          | else → {}\n  via cost.budget { within = account }\n";
    let text = subscription(
        HOLE,
        CANCEL,
        &format!("{}{callers}", scan(true, &tolerate(MONTH))),
    );
    let regimes = of(&text, CostCode::Regime);
    let at = |name: &str| (regimes.iter()).find(|(_, said)| said.starts_with(name));
    assert!(
        matches!(at("`a.page`"), Some((Severity::Expected, _))),
        "{regimes:?}"
    );
    assert!(
        matches!(at("`a.own_page`"), Some((Severity::Warning, _))),
        "{regimes:?}"
    );
}

#[test]
fn a_tolerance_that_names_nothing_a_command_has_is_undecided() {
    let stale = |text: &str| -> Vec<String> {
        let undecided = of(text, CostCode::Undecided).into_iter();
        undecided.map(|(_, said)| said).collect()
    };
    let blowup = tolerate(", blowup = { card.transactions }");
    let text = subscription(HOLE, CANCEL, &scan(true, &blowup));
    assert!(
        matches!(&of(&text, CostCode::Regime)[..], [(Severity::Warning, _)]),
        "the regime fires"
    );
    let found = stale(&text);
    assert!(
        matches!(&found[..], [said] if said.contains("its blowup names `a.card.transactions`")),
        "{found:?}"
    );
    let found = stale(&subscription(HOLE, CANCEL, &scan(true, &tolerate(""))));
    assert!(
        matches!(&found[..], [said] if said.contains("names no field")),
        "{found:?}"
    );
    let found = stale(&subscription(HOLE, "", &scan(true, &tolerate(MONTH))));
    assert!(
        matches!(&found[..], [said] if said.contains("its regime names")),
        "{found:?}"
    );
    // A command the check does not weigh leaves its tolerance unjudged.
    let unknown = scan(true, &tolerate(MONTH)).replace("| else → {}", "| else → mystery(a)");
    let text = subscription(
        HOLE,
        CANCEL,
        &format!("fn mystery(a: account) → set[int]\n{unknown}"),
    );
    assert_eq!(of(&text, CostCode::Unknown).len(), 1);
    assert_eq!(stale(&text), Vec::<String>::new());
    let callee = "record row { n: int }\nrecord owner { txs: list[row] }\nfn mystery(o: owner) → int\n\
        fn helper(o: owner) → int = count t ∈ o.txs · (count u ∈ o.txs · u.n > t.n) > 0\n  \
          via cost.tolerate { why = \"w\", blowup = { owner.txs } }\n\
        fn c(o: owner) → int = helper(o) + mystery(o)\n  via cost.budget { within = owner }\n";
    assert_eq!(stale(callee), Vec::<String>::new());
}

#[test]
fn a_bounded_multiple_is_no_regime_and_a_limit_a_state_never_had_gives_none() {
    let named = subscription(HOLE, CANCEL, &scan(false, ""))
        .replace("const free_limit: int = 50", "const free_limit: int = ?");
    assert_eq!(of(&named, CostCode::Regime), Vec::new());
    let regimes = command(&named, "a.checks")
        .weighed
        .expect("weighed")
        .regimes;
    assert!(
        regimes
            .iter()
            .any(|one| Plainly(one).to_string().contains("a bounded multiple")),
        "{regimes:?}"
    );
    let paid = "fn paid_scan(a: account) → set[int]\n  \
        | _ when a.plan = paid → (each c ∈ a.cards_this_month · c.n)\n  | else → {}\n  \
        via cost.budget { within = account }\n";
    let text = subscription(HOLE, "", paid);
    assert_eq!(of(&text, CostCode::Regime), Vec::new());
    assert_eq!(
        command(&text, "a.paid_scan")
            .weighed
            .expect("weighed")
            .regimes,
        Vec::new()
    );
}

#[test]
fn a_limit_a_case_states_holds_only_in_the_states_its_step_leaves() {
    let text = "enum plan_state = free_s | trial_s | paid_s\n\
        enum plan_event = create | upgrade | cancel\nconst free_limit: int = 50\n\
        record card { n: int }\nrecord account { state: plan_state, cards: list[card] }\n\
        var acct: account\n\
        machine plan over acct.state on plan_event initial free_s otherwise stay\n  \
          free_s, trial_s on create\n    | length(cards) < free_limit → stay do add_card\n  \
          free_s, trial_s on upgrade → paid_s\n  paid_s on create → stay do add_card\n  \
          paid_s on cancel → free_s\n\
        effect add_card writes cards\n  \
          rule r_add must then length(cards') = length(cards) + 1\n\
        fn paid_scan(a: account) → set[int]\n  | _ when a.state = paid_s → (each c ∈ a.cards · c.n)\n  \
          | else → {}\n  via cost.budget { within = account }\n\
        fn free_scan(a: account) → set[int]\n  | _ when a.state = free_s → (each c ∈ a.cards · c.n)\n  \
          | else → {}\n  via cost.budget { within = account }\n";
    let regime: Vec<String> = of(text, CostCode::Regime)
        .into_iter()
        .map(|(_, said)| said)
        .collect();
    assert!(
        matches!(&regime[..], [said] if said.starts_with("`a.free_scan`")),
        "{regime:?}"
    );
}

#[test]
fn a_limit_the_step_check_leaves_unsettled_says_so_where_it_gives_no_regime() {
    let text = "enum plan_state = free_s | paid_s\nenum plan_event = create | cancel\n\
        const free_limit: int = 50\n\
        record card { n: int }\nrecord account { state: plan_state, cards: list[card] }\n\
        var acct: account\nfn grown(n: int) → int\n\
        machine plan over acct.state on plan_event initial free_s otherwise stay\n  \
          free_s on create\n    | length(cards) < free_limit → stay do add_card\n  \
          paid_s on cancel → free_s\n\
        effect add_card writes cards\n  \
          rule r_add must then length(cards') = grown(length(cards))\n\
        fn paid_scan(a: account) → set[int]\n  | _ when a.state = paid_s → (each c ∈ a.cards · c.n)\n  \
          | else → {}\n  via cost.budget { within = account }\n";
    let undecided = of(text, CostCode::Undecided);
    assert!(
        matches!(&undecided[..], [(_, said)] if said.contains("did not settle")),
        "{undecided:?}"
    );
    // A limit the cards keep that is tighter than the one dropped leaves nothing unsettled.
    let capped = text.replace(
        "cards: list[card]",
        "cards: (list[card] where length(self) ≤ 10)",
    );
    assert_eq!(of(&capped, CostCode::Undecided), Vec::new());
}

/// A store of transactions with a unique uuid, a card id `card_id`
/// declares, and a command that reads those `filter` picks.
fn indexed(card_id: &str, filter: &str) -> String {
    format!(
        "record transaction {{ card_id: int {card_id}, uuid: text via cost.key, amount: int }}\n\
         record store {{ transactions: list[transaction] }}\n\
         fn spent(s: store, u: text, id: int) → set[int] = each t ∈ s.transactions where \
           {filter} · t.amount\n  via cost.budget\n"
    )
}

#[test]
fn a_keyed_filter_on_a_unique_key_reads_one_value_and_on_another_a_set_of_the_collection() {
    assert_eq!(
        grade(&indexed("", "t.uuid = u"), "a.spent"),
        CostGrade::InBudget
    );
    let picked = indexed("via cost.key { unique = false }", "t.card_id = id");
    assert_eq!(
        worst(&picked, "a.spent"),
        "what one value of `a.transaction.card_id` picks of `a.store.transactions`"
    );
    let within = picked.replace(
        "via cost.budget\n",
        "via cost.budget { within = store.transactions }\n",
    );
    assert_eq!(grade(&within, "a.spent"), CostGrade::InBudget);
}

/// A box of items under the limit `items`, and the command `command`.
fn boxed(items: &str, command: &str) -> String {
    format!(
        "record item {{ u: text via cost.key, n: int, etc }}\nrecord box {{ items: (list[item] \
           where length(self) ≤ {items}) }}\n{command}  via cost.budget\n"
    )
}

#[test]
fn a_hole_s_constant_bound_fixes_a_loop_and_a_call_s_result_in_every_command() {
    let hole = "const h: int = ? where result ≥ 0 ∧ result ≤ 1_000_000\n";
    let commands = "fn first(b: box) → int = length(b.items)\n  via cost.budget\n\
        fn supply(b: box) → (list[item] where length(self) ≤ h) ∈ list[item]\n  via cost.uses { n = 1 }\n\
        fn one(b: box) → int = length(each i ∈ supply(b) · i) + length(each i ∈ b.items · i)\n";
    assert_eq!(
        factors(&format!("{hole}{}", boxed("h", commands)), "a.one"),
        0
    );
}

#[test]
fn a_page_bounded_by_cases_and_a_key_filter_of_an_owners_rows_are_fixed() {
    let commands = "record req { b: box, u: text? = none, limit: int = 0, etc }\n\
        fn page[T](limit: int, rows: set[T]) → set[T] ∈ set[T] where (\n  \
          length(self) ≤ limit ∧ length(self) ≤ length(rows)\n)\n  via cost.uses\n\
        fn by_cases(r: req) → set[item]\n  \
          | _ when r.u ≠ none → (each i ∈ r.b.items where i.u = r.u · i)\n  \
          | else → (each i ∈ r.b.items · i)\n\
        fn one(r: req) → int = length(each i ∈ page(r.limit, by_cases(r)) · i)\n";
    assert_eq!(factors(&boxed("1_000", commands), "a.one"), 0);
    let keyed = "record row { kind: text via cost.key { unique = false }, etc }\n\
        record account { rows: (list[row] where length(self) ≤ 1000) }\n\
        fn one(a: account) → int = length(each r ∈ a.rows where r.kind = \"x\" · r)\n  \
          via cost.budget\n";
    assert_eq!(grade(keyed, "a.one"), CostGrade::InBudget);
}

#[test]
fn reads_follow_calls_ranges_ops_and_records_a_command_makes() {
    let items = "record box { items: list[int] }\n";
    let ranged =
        "fn one(k: (int where self ≤ 50)) → int = count i ∈ 1 .. k · i > 0\n  via cost.budget\n";
    assert_eq!(factors(&format!("{items}{ranged}"), "a.one"), 0);
    let runs = "fn listed(b: box) → set[int] = each i ∈ b.items · i\n\
        interface Store\n  op List(box) → set[int]\n    via cost.runs { body = listed }\n\
        fn one(s: Store, b: box) → int = count i ∈ s.List(b) · i > 0\n  via cost.budget\n";
    assert_eq!(worst(&format!("{items}{runs}"), "a.one"), "`a.box.items`");
    let made = "record ask { b: box, tags: list[int] }\n\
        fn scan(r: ask) → int = length(each t ∈ r.tags · count i ∈ r.b.items · i > t)\n\
        fn one(b: box) → int = scan(ask { b = b, tags = [1] })\n  via cost.budget\n";
    assert_eq!(worst(&format!("{items}{made}"), "a.one"), "`a.box.items`");
    let itself = "fn total(l: list[int]) → int\n  | [] → 0\n  | [@x, ...@rest] → x + total(rest)\n\
        fn one(b: box) → int = total(b.items)\n  via cost.budget\n";
    let calls = of(&format!("{items}{itself}"), CostCode::Unknown);
    assert!(
        matches!(&calls[..], [(Severity::Error, said)] if said.contains("`a.total`")),
        "{calls:?}"
    );
}

#[test]
fn a_comparison_below_a_key_and_a_binder_over_a_type_read_whole_collections() {
    let ledger = "record card { holder: account }\nrecord transaction { card: card, amount: int }\n  \
          via cost.table { keys = { card } }\n\
        record account { transactions: list[transaction] }\n";
    let below = "fn one(a: account, c: card) → set[int] = each t ∈ a.transactions where \
        t.card.holder = c.holder · t.amount\n  via cost.budget\n";
    assert_eq!(
        worst(&format!("{ledger}{below}"), "a.one"),
        "`a.account.transactions`"
    );
    let binder = "record card { active: bool }\n\
        fn one(least: int) → int = count c ∈ card · c.active ∧ least > 0\n  via cost.budget\n";
    assert_eq!(
        worst(binder, "a.one"),
        "a collection the design names nowhere"
    );
}

#[test]
fn a_table_no_union_structures_is_unstructured_and_ranks_above_an_owners_set() {
    let text = "record row { n: int }\n  via cost.table\n\
        record db { rows: list[row] }\nvar store: db\n\
        record owner { rows: list[row] }\n\
        fn table(d: db) → int = count r ∈ d.rows · r.n > 0\n  via cost.budget { within = db }\n\
        fn owned(o: owner) → int = count r ∈ o.rows · r.n > 0\n  via cost.budget { within = owner }\n";
    assert_eq!(
        grade(text, "a.table"),
        CostGrade::Breach(Breach::OverBudget)
    );
    assert_eq!(grade(text, "a.owned"), CostGrade::InBudget);
    let all = text.replace("{ within = db }", "{ all = true }");
    let rank = |name: &str| command(&all, name).rank;
    assert!(rank("a.table") < rank("a.owned"));
}

#[test]
fn a_call_of_a_function_with_no_body_and_no_uses_is_unknown() {
    let text = "record box { items: list[int] }\nfn weigh(n: int) → int\n\
        fn heaviest(b: box) → set[int] = each i ∈ b.items · weigh(i)\n  via cost.budget\n";
    let [(Severity::Error, said)] = &of(text, CostCode::Unknown)[..] else {
        panic!("one unknown");
    };
    assert!(
        said.contains("calls `a.weigh`, whose reads are not known"),
        "{said}"
    );
}

#[test]
fn a_case_a_call_s_known_guard_rules_out_reads_nothing() {
    let text = "record box { items: list[int] }\nrecord req { b: box, flag: bool = false, etc }\n\
        fn flag_set(r: req) → bool = r.flag\n\
        fn through_call(r: req) → int\n  \
          | _ when flag_set(r) → length(each i ∈ r.b.items · length(r.b.items))\n  | else → 1\n\
        fn via_call(b: box) → int = through_call(_ { b = b })\n  via cost.budget\n";
    assert_eq!(grade(text, "a.via_call"), CostGrade::InBudget);
}

#[test]
fn a_key_among_a_set_reads_the_set_once_whether_the_key_is_optional_or_not() {
    let text = "record batch { trace_id: int? via cost.key { unique = false }, \
          sent: int via cost.key { unique = false }, etc }\n  via cost.table\n\
        record core_db { batches: list[batch] }\nvar db: core_db\n\
        record returns { trace_ids: set[int], etc }\n\
        fn by_optional_key(r: returns) → int = length(each b ∈ db.batches where b.trace_id ∈ r.trace_ids · b)\n  \
          via cost.budget\n\
        fn by_plain_key(r: returns) → int = length(each b ∈ db.batches where b.sent ∈ r.trace_ids · b)\n  \
          via cost.budget\n";
    for name in ["a.by_optional_key", "a.by_plain_key"] {
        assert_eq!(factors(text, name), 2, "{name}");
    }
}

#[test]
fn an_uncapped_list_is_a_factor_as_a_request_field_and_as_a_parameter() {
    let text = "record card { uuid: text via cost.key, etc }\n  via cost.table\n\
        record core_db { cards: list[card] }\nvar db: core_db\n\
        record get_request { uuids: list[text], etc }\n\
        fn field(r: get_request) → int = length(each u ∈ r.uuids · each c ∈ db.cards where c.uuid = u · c)\n  \
          via cost.budget\n\
        fn param(uuids: list[text]) → int = length(each u ∈ uuids · each c ∈ db.cards where c.uuid = u · c)\n  \
          via cost.budget\n";
    assert_eq!(worst(text, "a.field"), "`a.get_request.uuids`");
    assert_eq!(worst(text, "a.param"), "`a.param.uuids`");
}

#[test]
fn a_ceil_of_a_quotient_by_a_constant_is_of_the_dividend_s_size() {
    let text = "use std.num\nrecord box { items: list[int] }\nconst chunk: int = 50\n\
        fn chunks(b: box, rows: int) → int = count c ∈ 1 .. num.ceil(rows / chunk) · length(b.items) > c\n\
        fn one(b: box) → int = chunks(b, 1)\n  via cost.budget\n\
        fn sized(b: box, size: int) → int = chunks(b, size)\n  via cost.budget\n";
    assert_eq!(factors(text, "a.one"), 1);
    assert_eq!(factors(text, "a.sized"), 2);
    assert!(worst(text, "a.sized").contains("`a.sized.size`"));
    let signed = |contract: &str| {
        factors(
            &format!(
                "record item {{ tags: list[int] }}\nrecord shelf {{ items: list[item] }}\n\
                 fn lim(s: shelf) → int ∈ int where self ≤ 5\n  via cost.uses {{ n = 1 }}\n\
                 fn page(s: shelf) → list[item] ∈ list[item] where {contract}\n  \
                   via cost.uses {{ n = 1 }}\n\
                 fn one(s: shelf) → int = length(each i ∈ page(s) · count t ∈ i.tags · t > 0)\n  \
                   via cost.budget\n"
            ),
            "a.one",
        )
    };
    assert_eq!(signed("length(self) ≤ lim(s) × 1000"), 1);
    assert_eq!(signed("length(self) + lim(s) ≤ 5"), 2);
    assert_eq!(signed("length(self) ≤ lim(s) × lim(s)"), 2);
}

#[test]
fn a_disjunction_of_a_whole_read_and_a_key_lookup_reads_the_larger_of_the_two() {
    let text = "record card { uuid: text via cost.key, etc }\n  via cost.table\n\
        record account { cards: list[card], etc }\n  via cost.table\n\
        record req { a: account, u: text? = none, uuids: list[text] = [], etc }\n\
        fn one(r: req) → int = length(each c ∈ r.a.cards where r.uuids = [] ∨ c.uuid ∈ r.uuids · c)\n  \
          via cost.budget\n";
    assert_eq!(factors(text, "a.one"), 1);
    let both = text.replace(
        "where r.uuids = [] ∨",
        "where (r.u = none ∨ c.uuid = r.u) ∧ (r.uuids = [] ∨",
    );
    assert_eq!(factors(&both.replace(" · c)\n", ") · c)\n"), "a.one"), 1);
}

#[test]
fn a_none_case_reads_nothing_where_the_argument_is_a_value_put_into_the_optional() {
    let text = "record card { uuid: text via cost.key, spend: list[int], etc }\n  via cost.table\n\
        record acct { cards: list[card], etc }\n  via cost.table\n\
        record get_request { a: acct, card_uuid: text? = none, etc }\n\
        fn named(a: acct, cu: text?) → set[card]\n  | _, none → (each c ∈ a.cards · c)\n  \
          | _, @u → (each c ∈ a.cards where c.uuid = u · c)\n\
        fn spend_reads(a: acct, cs: set[card]) → int = length(each c ∈ cs · length(c.spend))\n\
        fn get_cards(r: get_request) → int = spend_reads(r.a, named(r.a, r.card_uuid))\n\
        fn by_param(a: acct, u: text) → int = spend_reads(a, named(a, u))\n  via cost.budget\n\
        fn by_field(a: acct, u: text) → int = get_cards(get_request { a = a, card_uuid = u })\n  \
          via cost.budget\n";
    let costly = "fn costly(a: acct, x: int) → int? = x + length(each c ∈ a.cards · length(c.spend))\n\
        fn matched(a: acct) → int = match costly(a, 1) | none → 0 | @v → 1\n  via cost.budget\n";
    assert_eq!(factors(&format!("{text}{costly}"), "a.matched"), 2);
    for name in ["a.by_param", "a.by_field"] {
        assert_eq!(worst(text, name), "`a.card.spend`", "{name}");
    }
}

#[test]
fn a_parameter_s_refinement_rules_out_the_cases_it_contradicts() {
    let text = "record card { uuid: text via cost.key, spend: list[int], etc }\n  via cost.table\n\
        record acct { cards: list[card], etc }\n  via cost.table\n\
        record apikey { a: acct, inst: int?, etc }\n\
        fn by_list(a: acct, l: list[text]) → set[card]\n  | _, [] → (each c ∈ a.cards · c)\n  \
          | _, _ → (each c ∈ a.cards where c.uuid ∈ l · c)\n\
        fn spend_reads(cs: set[card]) → int = length(each c ∈ cs · length(c.spend))\n\
        fn listed(a: acct, l: (list[text] where 1 ≤ length(self) ∧ length(self) ≤ 100)) → int = \
          spend_reads(by_list(a, l))\n  via cost.budget\n\
        fn setup(k: apikey, i: int?) → int\n  | _, none → length(each c ∈ k.a.cards · length(c.spend))\n  \
          | _, _ → 0\n\
        fn keyed(k: (apikey where self.inst ≠ none)) → int = setup(k, k.inst)\n  via cost.budget\n";
    assert_eq!(
        (factors(text, "a.listed"), factors(text, "a.keyed")),
        (1, 0)
    );
    let open = text
        .replace("1 ≤ length(self) ∧ ", "")
        .replace("(apikey where self.inst ≠ none)", "apikey");
    assert_eq!(
        (factors(&open, "a.listed"), factors(&open, "a.keyed")),
        (2, 2)
    );
    let field = open.replace("inst: int?", "inst: (int? where self ≠ none)");
    assert_eq!(factors(&field, "a.keyed"), 0);
    // An optional list that holds a value may hold no member.
    let present = format!(
        "{text}record box {{ tags: list[text]?, etc }}\n\
         fn boxed(a: acct, b: (box where self.tags ≠ none)) → int = \
           (match b.tags | none → 0 | @t → spend_reads(by_list(a, t)))\n  via cost.budget\n"
    );
    assert_eq!(factors(&present, "a.boxed"), 2);
}

#[test]
fn a_list_written_with_members_rules_out_the_empty_list_case() {
    let text = "record card { uuid: text via cost.key, spend: list[int], etc }\n  via cost.table\n\
        record acct { cards: list[card], etc }\n  via cost.table\n\
        record get_request { a: acct, uuids: list[text] = [], etc }\n\
        fn named(a: acct, l: list[text]) → set[card]\n  | _, [] → (each c ∈ a.cards · c)\n  \
          | _, _ → (each c ∈ a.cards where c.uuid ∈ l · c)\n\
        fn spend_reads(cs: set[card]) → int = length(each c ∈ cs · length(c.spend))\n\
        fn get_cards(r: get_request) → int = spend_reads(named(r.a, r.uuids))\n\
        fn by_list(a: acct, u: text) → int = spend_reads(named(a, [u]))\n  via cost.budget\n\
        fn by_field(a: acct, u: text) → int = get_cards(get_request { a = a, uuids = [u] })\n  \
          via cost.budget\n\
        fn by_empty(a: acct) → int = spend_reads(named(a, []))\n  via cost.budget\n";
    let found = (
        factors(text, "a.by_list"),
        factors(text, "a.by_field"),
        factors(text, "a.by_empty"),
    );
    assert_eq!(found, (1, 1, 2));
}

#[test]
fn a_keyed_comparison_written_twice_reads_the_collection_once_for_each_member_picked() {
    let text = |filter: &str| {
        format!(
            "record card {{ uuid: text via cost.key, etc }}\n  via cost.table\n\
             record account {{ cards: list[card], etc }}\n  via cost.table\n\
             record req {{ a: account, uuids: list[text], etc }}\n\
             fn one(r: req) → int = length(each c ∈ r.a.cards where {filter} · c)\n  via cost.budget\n"
        )
    };
    let once = "c.uuid ∈ r.uuids";
    let twice = "c.uuid ∈ r.uuids ∧ c.uuid ∈ r.uuids";
    assert_eq!(worst(&text(once), "a.one"), "`a.req.uuids`");
    assert_eq!(worst(&text(twice), "a.one"), "`a.req.uuids`^2");
}

#[test]
fn an_op_s_body_read_first_keeps_a_hole_s_bound_for_every_command() {
    let text = "const h: int = ? where result ≥ 0 ∧ result ≤ 1_000\n\
        record box { items: (list[int] where length(self) ≤ h) }\n\
        fn listed(b: box) → int = length(b.items)\n\
        interface Store\n  op Count(box) → int\n    via cost.runs { body = listed }\n\
        fn one(b: box) → int = count i ∈ b.items · i > 0\n  via cost.budget\n";
    assert_eq!(grade(text, "a.one"), CostGrade::InBudget);
}

#[test]
fn a_known_enum_argument_picks_the_cases_of_a_contract_s_rows() {
    let text = "enum window = month | forever\nrecord item { n: int, etc }\n\
        record box { all: list[item], recent: (list[item] where length(self) ≤ 100) }\n\
        record ask { b: box, w: window }\n\
        fn plan_rows(b: box, w: window) → list[item]\n  | _, forever → b.all\n  | _, _ → b.recent\n\
        fn spend(b: box, w: window) → int = count i ∈ b.all · i.n > 0\n  \
          via cost.uses { rows = plan_rows(b, w) }\n\
        fn one(b: box) → int = spend(b, window.month)\n  via cost.budget\n\
        fn all_time(b: box) → int = spend(b, window.forever)\n  via cost.budget\n\
        fn asked(r: ask) → int\n  | _ when r.w = month → spend(r.b, r.w)\n  | else → 0\n  \
          via cost.budget\n";
    let found = (
        factors(text, "a.one"),
        factors(text, "a.all_time"),
        factors(text, "a.asked"),
    );
    assert_eq!(found, (0, 1, 0));
}

#[test]
fn record_invariants_that_read_each_other_s_store_are_each_asked_once() {
    let text = "record left { items: list[int] } where length(items) ≤ length(rights.items)\n\
        record right { items: list[int] } where length(items) ≤ length(lefts.items)\n\
        var lefts: left\nvar rights: right\n\
        fn one(l: left) → int = count i ∈ l.items · i > 0\n  via cost.budget\n";
    assert_eq!(factors(text, "a.one"), 1);
}

#[test]
fn bound_call_arguments_and_match_subjects_pay_their_cost_once() {
    let text = "record box { items: list[int] }\n\
        fn helper(xs: list[int], copy: set[int]) → int = count x ∈ xs · x > 0 ∧ copy ≠ {}\n\
        fn via_call(b: box) → int = helper(b.items, each i ∈ b.items · i)\n  via cost.budget { all = true }\n\
        fn via_match(b: box) → int = match (each i ∈ b.items · i) | @copy → (count x ∈ b.items · x > 0 ∧ copy ≠ {})\n  via cost.budget { all = true }\n";
    let (found, _) = checked(text);
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(grade(text, "a.via_call"), CostGrade::InBudget);
    assert_eq!(grade(text, "a.via_match"), CostGrade::InBudget);
    assert_eq!(factors(text, "a.via_call"), 1);
    assert_eq!(factors(text, "a.via_match"), 1);
}

#[test]
fn a_subset_of_a_union_stands_for_its_factors_whether_an_invariant_or_a_contract_states_it() {
    let length = "record box { all: list[int], some: list[int] } where length(some) ≤ length(all)\n\
        fn pairs(b: box) → set[int] = each a ∈ b.all · count s ∈ b.some · s > a\n  \
          via cost.budget { within = box }\n";
    assert_eq!(worst(length, "a.pairs"), "`a.box.all`^2");
    let text = "use std.sets\nrecord card { transactions: list[int] }\n\
        record account { cards: list[card], transactions: list[int] \
          via cost.union { over = account.cards, of = card.transactions }, recent: list[int] \
        } where sets.set_of(recent) ⊆ sets.set_of(transactions)\nrecord user { account: account }\n\
        fn invariant(a: account) → set[int] = each c ∈ a.cards · count t ∈ a.recent · t > 0\n  \
          via cost.budget { within = account }\n\
        fn through_user(u: user) → set[int] = each c ∈ u.account.cards · count t ∈ u.account.recent · t > 0\n  \
          via cost.budget { within = account }\n\
        fn recent_of(a: account) → set[int] ∈ set[int] where self ⊆ sets.set_of(a.transactions)\n  \
          via cost.uses\n\
        fn contract(a: account) → set[int] = each c ∈ a.cards · count t ∈ recent_of(a) · t > 0\n  \
          via cost.budget { within = account }\n\
        fn recent(a: account) → int = count t ∈ a.recent · t > 0\n  \
          via cost.budget { within = account.recent }\n\
        fn all(a: account) → int = count t ∈ a.transactions · t > 0\n  \
          via cost.budget { within = account.recent }\n";
    for name in ["a.invariant", "a.through_user", "a.contract"] {
        assert_eq!(
            worst(text, name),
            "`a.card.transactions` × `a.account.cards`^2",
            "{name}"
        );
    }
    // A budget within the subset admits the subset, and not the union.
    assert_eq!(
        (grade(text, "a.recent"), grade(text, "a.all")),
        (CostGrade::InBudget, CostGrade::Breach(Breach::OverBudget))
    );
}

#[test]
fn a_factor_a_sum_bounds_stands_for_each_of_its_products_in_turn() {
    let text = "record row { n: int }\n\
        record box { a: list[row], b: list[row], c: list[row], x: list[row] } \
          where length(x) ≤ length(a) + length(b)\n\
        fn by_c(bx: box) → set[int] = each r ∈ bx.x · count s ∈ bx.c · s.n > r.n\n  \
          via cost.budget { within = box }\n\
        fn by_a(bx: box) → set[int] = each r ∈ bx.x · count s ∈ bx.a · s.n > r.n\n  \
          via cost.budget { within = box }\n\
        fn within_a(bx: box) → int = count r ∈ bx.x · r.n > 0\n  \
          via cost.budget { within = box.a }\n";
    assert_eq!(factors(text, "a.by_c"), 2);
    assert_eq!(worst(text, "a.by_a"), "`a.box.a`^2");
    assert_eq!(
        (grade(text, "a.within_a"), worst(text, "a.within_a")),
        (
            CostGrade::Breach(Breach::OverBudget),
            "`a.box.b`".to_owned()
        )
    );
}

#[test]
fn a_factor_fits_a_budget_through_a_chain_of_limits_and_the_constant_limit_of_one_it_admits() {
    let text = "record row { n: int }\n\
        record box { all: list[row], some: list[row], few: list[row] } \
          where length(some) ≤ length(all) ∧ length(few) ≤ length(some)\n\
        fn few(b: box) → int = count r ∈ b.few · r.n > 0\n  via cost.budget { within = box.some }\n\
        fn all(b: box) → int = count r ∈ b.all · r.n > 0\n  via cost.budget { within = box.some }\n";
    assert_eq!(
        (grade(text, "a.few"), grade(text, "a.all")),
        (CostGrade::InBudget, CostGrade::Breach(Breach::OverBudget))
    );
    // A factor the ceiling admits once still stands for its constant limit where read twice.
    let capped = "record row { n: int }\nrecord box { a: (list[row] where length(self) ≤ 100) }\n\
        fn all(b: box) → set[int] = each r ∈ b.a · count s ∈ b.a · s.n > r.n\n  via cost.budget { all = true }\n\
        fn a(b: box) → set[int] = each r ∈ b.a · count s ∈ b.a · s.n > r.n\n  via cost.budget { within = box.a }\n";
    for name in ["a.all", "a.a"] {
        assert_eq!(grade(capped, name), CostGrade::InBudget, "{name}");
    }
}

#[test]
fn a_table_key_a_contract_s_parameter_and_an_optional_s_refinement_bound_what_is_read() {
    let keyed = "record card { transactions: (list[transaction] where length(self) ≤ 100) }\n\
        record transaction { card: card, amount: int }\n  via cost.table { keys = { card } }\n\
        record account { transactions: list[transaction] }\n\
        fn one(a: account, c: card) → set[int] = each t ∈ a.transactions where t.card = c · \
          t.amount\n  via cost.budget\n";
    assert_eq!(grade(keyed, "a.one"), CostGrade::InBudget);
    let paged = "record item { tags: list[int] }\nrecord shelf { items: list[item] }\n\
        fn page(n: int, s: shelf) → list[item] ∈ list[item] where length(self) ≤ n\n  \
          via cost.uses { n = 1 }\n\
        fn one(s: shelf) → int = length(each i ∈ page(20, s) · count t ∈ i.tags · t > 0)\n  \
          via cost.budget\n\
        fn sized(s: shelf, n: int) → int = length(each i ∈ page(n, s) · count t ∈ i.tags · t > 0)\n  \
          via cost.budget\n";
    assert_eq!((factors(paged, "a.one"), factors(paged, "a.sized")), (1, 2));
    let optional = |refined: &str| {
        factors(
            &format!(
                "record shelf {{ items: list[int] }}\nrecord req {{ s: {refined}?, etc }}\n\
                 fn one(r: req) → int = match r.s | none → 0 | @s → length(each i ∈ s.items · i)\n  \
                   via cost.budget\n"
            ),
            "a.one",
        )
    };
    let refined = "(shelf where length(self.items) ≤ 10)";
    assert_eq!((optional(refined), optional("shelf")), (0, 1));
}

/// A service with a quota and a case of cards whose `commands` make calls
/// of `get_card`, one call to the service on the quota.
fn service(commands: &str) -> String {
    format!(
        "use std.clock\nuse std.observed\n\
         component api\n  via observed.outside\n\
         component store\n  via observed.outside\n\
         cost.quota card_reads {{ of = api, scope = \"program\", shared = \"every user of the program\", \
           source = \"the gateway\" }}\n\
         record card {{ n: int }}\nrecord review {{ cards: list[card] }}\n\
         fn get_card(c: card) → int = 1\n  via cost.call {{ to = api, quota = card_reads }}\n\
         fn row(n: int) → int = 1\n  via cost.call {{ to = store }}\n{commands}"
    )
}

const EACH_CARD: &str = "length(each c ∈ r.cards · get_card(c))";

#[test]
fn calls_per_member_of_an_unbounded_list_name_the_quota_and_a_constant_number_pass() {
    let text = service(&format!(
        "fn cards(r: review) → int = {EACH_CARD}\n  \
           via cost.budget {{ within = review, calls_within = review }}\n\
         fn two(c: card) → int = get_card(c) + get_card(c)\n  via cost.budget\n"
    ));
    let [(Severity::Error, said)] = &of(&text, CostCode::Rate)[..] else {
        panic!("one rate finding");
    };
    assert!(
        said.contains("grow with `a.review.cards` on `a.card_reads`"),
        "{said}"
    );
    assert!(
        said.contains("counted per program and shared by every user of the program"),
        "{said}"
    );
    assert_eq!(grade(&text, "a.cards"), CostGrade::Breach(Breach::Rate));
    assert_eq!(grade(&text, "a.two"), CostGrade::InBudget);
    assert_eq!(
        worst_of(&text, "a.cards", Unit::Calls).as_deref(),
        Some("`a.review.cards` calls of `a.get_card`")
    );
}

#[test]
fn a_listing_row_shows_the_product_whose_judgment_sets_its_grade() {
    let text = service(
        "record box { cards: list[card], tags: list[int] }\n\
         fn mixed(b: box) → int = length(each c ∈ b.cards · length(each t ∈ b.tags · t) + get_card(c))\n  \
           via cost.budget { within = box, calls_within = box }\n",
    );
    assert_eq!(grade(&text, "a.mixed"), CostGrade::Breach(Breach::Rate));
    assert_eq!(factors(&text, "a.mixed"), 1);
    assert_eq!(
        worst(&text, "a.mixed"),
        "`a.box.cards` calls of `a.get_card`"
    );
    assert_eq!(
        worst_of(&text, "a.mixed", Unit::Rows).as_deref(),
        Some("`a.box.cards` × `a.box.tags`")
    );
    // A tolerance of the rows' blowup is no fact of a row its calls' rate sets.
    let blowup = service(
        "record box { cards: list[card] }\n\
         fn twice(b: box) → int = length(each c ∈ b.cards · length(each d ∈ b.cards · d.n) + get_card(c))\n  \
           via cost.budget { within = box, calls_within = box }\n  \
           via cost.tolerate { blowup = { box.cards }, why = \"known\" }\n",
    );
    let weighed = command(&blowup, "a.twice").weighed.expect("weighed");
    assert_eq!(
        (weighed.grade, weighed.unit, weighed.tolerated),
        (
            CostGrade::Breach(Breach::Rate),
            Unit::Calls,
            Vec::<String>::new()
        )
    );
}

#[test]
fn a_call_budget_left_unstated_allows_a_constant_number_of_calls() {
    let text = service(
        "fn rows(r: review) → int = length(each c ∈ r.cards · row(c.n))\n  \
           via cost.budget { within = review }\n",
    );
    let [(Severity::Error, said)] = &of(&text, CostCode::OverBudget)[..] else {
        panic!("one call past its budget");
    };
    assert!(
        said.contains(
            "makes calls that grow with `a.review.cards`, past its budget of a number of \
                       calls a constant bounds"
        ),
        "{said}"
    );
    let stated = text.replace(
        "within = review }",
        "within = review, calls_within = review }",
    );
    assert_eq!(grade(&stated, "a.rows"), CostGrade::InBudget);
}

#[test]
fn the_calls_a_call_s_body_makes_are_its_service_s_own() {
    let text = service(
        "fn list_cards(r: review) → int = length(each c ∈ r.cards · row(c.n))\n  \
           via cost.call { to = api }\n\
         fn page(r: review) → int = list_cards(r)\n  via cost.budget { within = review }\n\
         fn scan(r: review) → int = length(each c ∈ r.cards · row(c.n))\n  \
           via cost.call { to = store }\n  via cost.budget { within = review, calls_within = review }\n",
    );
    assert_eq!(grade(&text, "a.page"), CostGrade::InBudget);
    assert_eq!(grade(&text, "a.scan"), CostGrade::InBudget);
    assert_eq!(worst_of(&text, "a.scan", Unit::Calls), None);
}

#[test]
fn unbounded_calls_under_a_time_limit_that_do_not_stop_cannot_finish_and_outlive_the_request() {
    let text = service(&format!(
        "fn slow(r: review) → int = {EACH_CARD}\n  \
           via cost.budget {{ within = review, calls_within = review }}\n  \
           via clock.limit {{ most = 60s }}\n  via clock.cancel {{ stops = false }}\n"
    ));
    let [(Severity::Error, unfinished)] = &of(&text, CostCode::Unfinished)[..] else {
        panic!("one unfinished");
    };
    assert!(
        unfinished.contains("under its clock.limit of 60s, so it cannot finish"),
        "{unfinished}"
    );
    let [(Severity::Warning, outlives)] = &of(&text, CostCode::Outlives)[..] else {
        panic!("one outlives");
    };
    assert!(
        outlives.contains("each retry or reload adds a whole copy"),
        "{outlives}"
    );
    let stops = text.replace("stops = false", "stops = true");
    assert_eq!(of(&stops, CostCode::Outlives), Vec::new());
}

#[test]
fn a_tolerance_that_names_the_call_factor_accepts_that_breach_alone() {
    let text = service(&format!(
        "fn slow(r: review) → int = {EACH_CARD}\n  \
           via cost.budget {{ within = review, calls_within = review }}\n  \
           via clock.limit {{ most = 60s }}\n  \
           via cost.tolerate {{ why = \"a page of a few cards\", rate = {{ review.cards }} }}\n"
    ));
    assert!(
        matches!(&of(&text, CostCode::Rate)[..], [(Severity::Expected, said)] if said.contains("tolerated: a page of a few cards")),
        "{:?}",
        of(&text, CostCode::Rate)
    );
    assert!(
        matches!(&of(&text, CostCode::Unfinished)[..], [(Severity::Error, _)]),
        "the time limit's finding is not the rate's"
    );
    assert_eq!(
        grade(&text, "a.slow"),
        CostGrade::Breach(Breach::Unfinished)
    );
}

#[test]
fn an_op_that_runs_a_call_and_a_call_with_no_body_are_each_one_call() {
    let text = service(
        "fn fetch(c: card) → int = row(c.n)\n  via cost.call { to = api, quota = card_reads }\n\
         interface Api\n  op Fetch(card) → int\n    via cost.runs { body = fetch }\n\
         fn via_op(s: Api, r: review) → int = length(each c ∈ r.cards · s.Fetch(c))\n  \
           via cost.budget { within = review, calls_within = review }\n\
         fn ask(c: card) → int ∈ int\n  via cost.call { to = api, quota = card_reads }\n\
         fn bodiless(r: review) → int = length(each c ∈ r.cards · ask(c))\n  \
           via cost.budget { within = review, calls_within = review }\n  \
           via cost.tolerate { why = \"a few cards\", rate = { review.cards } }\n",
    );
    let rates = of(&text, CostCode::Rate);
    let at = |name: &str| (rates.iter()).find(|(_, said)| said.starts_with(name));
    assert!(
        matches!(at("`a.via_op`"), Some((Severity::Error, said)) if said.contains("calls of `a.Api.Fetch`")),
        "{rates:?}"
    );
    assert!(
        matches!(at("`a.bodiless`"), Some((Severity::Expected, _))),
        "{rates:?}"
    );
    assert_eq!(of(&text, CostCode::Unknown), Vec::new());
    let tolerated = command(&text, "a.bodiless")
        .weighed
        .expect("weighed")
        .tolerated;
    assert_eq!(tolerated, vec!["a few cards".to_owned()]);
}

#[test]
fn a_call_at_known_arguments_is_one_call_and_its_body_s_calls_are_its_own() {
    let text = service(
        "fn inner(path: text) → int\n  via cost.call { to = store }\n  via cost.uses\n\
         fn outer(path: text) → int = inner(path)\n  via cost.call { to = api, quota = card_reads }\n\
         fn each_row(r: review) → int = length(each c ∈ r.cards · outer(\"GET\"))\n  \
           via cost.budget { within = review, calls_within = review }\n",
    );
    assert_eq!(
        worst_of(&text, "a.each_row", Unit::Calls).as_deref(),
        Some("`a.review.cards` calls of `a.outer`")
    );
}

#[test]
fn each_quota_and_each_measure_past_its_budget_is_a_finding_of_its_own() {
    let text = service(
        "cost.quota row_reads { of = store, scope = \"store\", shared = \"every caller\", source = \"s\" }\n\
         fn quoted_row(n: int) → int = 1\n  via cost.call { to = store, quota = row_reads }\n\
         fn both(r: review) → int = length(each c ∈ r.cards · get_card(c) + quoted_row(c.n))\n  \
           via cost.budget\n",
    );
    let rates = of(&text, CostCode::Rate);
    assert_eq!(rates.len(), 2, "{rates:?}");
    let over = of(&text, CostCode::OverBudget);
    assert!(
        over.iter().any(|(_, said)| said.contains("`a.both` reads"))
            && over
                .iter()
                .any(|(_, said)| said.contains("`a.both` makes calls")),
        "{over:?}"
    );
}

#[test]
fn a_call_a_cost_uses_names_is_rows_and_no_call() {
    let text = service(
        "fn listed(r: review) → list[card] = each c ∈ r.cards · c\n  via cost.call { to = store }\n\
         fn scan(r: review) → int ∈ int\n  via cost.uses { rows = listed(r) }\n\
         fn page(r: review) → int = scan(r)\n  via cost.budget { within = review }\n",
    );
    assert_eq!(worst_of(&text, "a.page", Unit::Calls), None);
}

#[test]
fn a_budget_on_a_command_with_no_body_needs_cost_uses_or_runs() {
    let types = "record card { id: int }\nrecord account { cards: list[card] }\n  \
        op contract_op(self) → int ∈ int where self = length(self.cards)\n    via cost.budget\n  \
        op hole_op(self) → int = ? where result = length(self.cards)\n    via cost.budget\n  \
        op stated_op(self) → int ∈ int where self = length(self.cards)\n    \
          via cost.uses { rows = self.cards }\n    via cost.budget { within = account }\n  \
        op over_op(self) → int = ? where result = length(self.cards)\n    \
          via cost.uses { rows = self.cards }\n    via cost.budget\n";
    let fns = "fn contract_fn(a: account) → int ∈ int where self = length(a.cards)\n  \
          via cost.budget\n\
        fn hole_fn(a: account) → int = ? where result = length(a.cards)\n  \
          via cost.budget\n\
        fn stated_fn(a: account) → int ∈ int where self = length(a.cards)\n  \
          via cost.uses { rows = a.cards }\n  via cost.budget { within = account }\n\
        fn over_fn(a: account) → int = ? where result = length(a.cards)\n  \
          via cost.uses { rows = a.cards }\n  via cost.budget\n";
    let ops = "interface Api\n  \
        op Mystery(account) → int\n    via cost.budget\n  \
        op Stated(a: account) → int\n    via cost.uses { rows = a.cards }\n    \
          via cost.budget { within = account }\n  \
        op Over(account) → int\n    via cost.uses { rows = input.cards }\n    via cost.budget\n  \
        op Paged(k: int) → int\n    via cost.uses { n = k }\n\
        fn call_const(s: Api) → int = s.Paged(10)\n  via cost.budget\n\
        fn call_param(s: Api, n: int) → int = s.Paged(n)\n  via cost.budget\n";
    let text = format!("{types}{fns}{ops}");
    let unknown: Vec<String> = of(&text, CostCode::Unknown)
        .into_iter()
        .map(|(_, said)| said)
        .collect();
    assert_eq!(unknown.len(), 5, "{unknown:?}");
    for name in [
        "`a.account.contract_op`",
        "`a.account.hole_op`",
        "`a.contract_fn`",
        "`a.hole_fn`",
        "`a.Api.Mystery`",
    ] {
        assert!(
            unknown
                .iter()
                .any(|said| said.starts_with(name) && said.contains("has no body")),
            "expected unknown for {name} in {unknown:?}"
        );
    }
    for ok in [
        "a.account.stated_op",
        "a.stated_fn",
        "a.Api.Stated",
        "a.call_const",
    ] {
        assert_eq!(grade(&text, ok), CostGrade::InBudget, "{ok}");
    }
    for over in [
        "a.account.over_op",
        "a.over_fn",
        "a.Api.Over",
        "a.call_param",
    ] {
        assert_eq!(
            grade(&text, over),
            CostGrade::Breach(Breach::OverBudget),
            "{over}"
        );
    }
    // A folder budget covers bodied functions and leaves bodiless contract helpers unbudgeted.
    let folder = "via cost.budget\nrecord card { id: int }\nrecord account { cards: list[card] }\n\
        fn helper(a: account) → int ∈ int where self = length(a.cards)\n\
        fn fast(a: account) → int = 1\n";
    assert_eq!(of(folder, CostCode::Unknown), Vec::new());
    assert_eq!(grade(folder, "a.fast"), CostGrade::InBudget);
}
