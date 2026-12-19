//! The rules of `core/accounts.md` (ACC) on the account book, one test per behaviour.

use std::collections::HashMap;

use jiff::civil::Date;

use super::*;
use crate::context::accounts::domain::*;
use crate::context::accounts::error::{AccountsError, EntityKind, Refusal};

fn day(y: i16, m: i8, d: i8) -> Date {
    Date::new(y, m, d).unwrap()
}

const TODAY: (i16, i8, i8) = (2026, 11, 28);

fn today() -> Date {
    day(TODAY.0, TODAY.1, TODAY.2)
}

/// A book after the first start in French: four account groups and the holder Moi.
fn started() -> AccountBook {
    let mut book = AccountBook::default();
    book.first_start(Language::Fr);
    book
}

fn group(book: &AccountBook, position: u32) -> AccountGroupId {
    book.account_groups
        .iter()
        .find(|g| g.position == position)
        .unwrap()
        .id
        .clone()
}

fn me(book: &AccountBook) -> HolderId {
    book.holders[0].id.clone()
}

fn new_account(book: &AccountBook, name: &str) -> NewAccount {
    NewAccount {
        name: name.to_owned(),
        account_group_id: group(book, 1),
        holder_ids: vec![me(book)],
        ..NewAccount::default()
    }
}

fn create(book: &mut AccountBook, name: &str) -> AccountId {
    let values = new_account(book, name);
    book.create_account(values, today()).unwrap().0
}

/// The account as the book holds it; a test that asks for a missing one fails here.
fn stored<'a>(book: &'a AccountBook, id: &AccountId) -> &'a Account {
    book.account(id).expect("the account exists")
}

fn values_of(book: &AccountBook, id: &AccountId) -> AccountValues {
    stored(book, id).values()
}

fn refusals(result: Result<impl std::fmt::Debug, AccountsError>) -> Vec<Refusal> {
    match result {
        Err(AccountsError::Refused { refusals }) => refusals,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn group_names(book: &AccountBook) -> Vec<String> {
    let mut groups = book.account_groups.clone();
    groups.sort_by_key(|g| g.position);
    groups.into_iter().map(|g| g.name).collect()
}

// ACC-030

#[test]
fn test_acc030_first_start_in_french_creates_four_groups_and_moi() {
    let mut book = AccountBook::default();
    let facts = book.first_start(Language::Fr);
    assert_eq!(
        group_names(&book),
        [
            "Courant",
            "Épargne court terme",
            "Épargne moyen terme",
            "Épargne long terme"
        ]
    );
    assert_eq!(book.holders.len(), 1);
    assert_eq!(book.holders[0].name, "Moi");
    assert_eq!(
        facts,
        [
            Fact::AccountGroupCreated,
            Fact::AccountGroupCreated,
            Fact::AccountGroupCreated,
            Fact::AccountGroupCreated,
            Fact::HolderCreated
        ]
    );
}

#[test]
fn test_acc030_first_start_in_english_names_them_in_english() {
    let mut book = AccountBook::default();
    book.first_start(Language::En);
    assert_eq!(
        group_names(&book),
        [
            "Current",
            "Short-term savings",
            "Medium-term savings",
            "Long-term savings"
        ]
    );
    assert_eq!(book.holders[0].name, "Me");
}

// ACC-040 to ACC-080

#[test]
fn test_acc040_new_account_group_comes_last() {
    let mut book = started();
    let (id, facts) = book.create_account_group("Projets").unwrap();
    let created = book.account_groups.iter().find(|g| g.id == id).unwrap();
    assert_eq!(created.position, 5);
    assert_eq!(facts, [Fact::AccountGroupCreated]);
}

#[test]
fn test_acc020_account_group_named_like_another_ignoring_case_is_refused() {
    let mut book = started();
    assert_eq!(
        refusals(book.create_account_group("  courant ")),
        [Refusal::NameTaken]
    );
}

#[test]
fn test_acc050_account_group_is_renamed() {
    let mut book = started();
    let id = group(&book, 1);
    let ((), facts) = book.rename_account_group(&id, "Quotidien").unwrap();
    assert_eq!(group_names(&book)[0], "Quotidien");
    assert_eq!(facts, [Fact::AccountGroupRenamed]);
}

#[test]
fn test_acc320_account_group_renamed_to_its_name_records_nothing() {
    let mut book = started();
    let id = group(&book, 1);
    let ((), facts) = book.rename_account_group(&id, "Courant").unwrap();
    assert!(facts.is_empty());
}

#[test]
fn test_acc070_account_group_moved_first_keeps_the_others_in_order() {
    let mut book = started();
    let id = group(&book, 3);
    let ((), facts) = book.reorder_account_group(&id, 1).unwrap();
    assert_eq!(
        group_names(&book),
        [
            "Épargne moyen terme",
            "Courant",
            "Épargne court terme",
            "Épargne long terme"
        ]
    );
    assert_eq!(facts, [Fact::AccountGroupsReordered]);
}

#[test]
fn test_acc070_account_group_moved_past_the_last_position_is_refused() {
    let mut book = started();
    let id = group(&book, 1);
    assert_eq!(
        book.reorder_account_group(&id, 5),
        Err(AccountsError::PositionOutOfRange)
    );
    assert_eq!(
        book.reorder_account_group(&id, 0),
        Err(AccountsError::PositionOutOfRange)
    );
}

#[test]
fn test_acc080_account_group_holding_a_closed_account_is_not_deleted() {
    let mut book = started();
    let account = create(&mut book, "Ancien");
    book.close_account(&account).unwrap();
    let id = group(&book, 1);
    assert_eq!(
        book.delete_account_group(&id),
        Err(AccountsError::InUse { account_count: 1 })
    );
}

#[test]
fn test_acc080_empty_account_group_is_deleted_and_the_next_move_up() {
    let mut book = started();
    let id = group(&book, 2);
    let ((), facts) = book.delete_account_group(&id).unwrap();
    assert_eq!(
        group_names(&book),
        ["Courant", "Épargne moyen terme", "Épargne long terme"]
    );
    assert_eq!(facts, [Fact::AccountGroupDeleted]);
}

// ACC-090 to ACC-140

#[test]
fn test_acc090_bank_is_created_and_acc100_renamed() {
    let mut book = started();
    let (id, facts) = book.create_bank("Banque Alpha").unwrap();
    assert_eq!(facts, [Fact::BankCreated]);
    let ((), facts) = book.rename_bank(&id, "Banque Beta").unwrap();
    assert_eq!(book.banks[0].name, "Banque Beta");
    assert_eq!(facts, [Fact::BankRenamed]);
}

#[test]
fn test_acc110_bank_an_account_refers_to_is_not_deleted() {
    let mut book = started();
    let (bank, _) = book.create_bank("Banque Alpha").unwrap();
    let mut values = new_account(&book, "Courant");
    values.bank_id = Some(bank.clone());
    book.create_account(values, today()).unwrap();
    assert_eq!(
        book.delete_bank(&bank),
        Err(AccountsError::InUse { account_count: 1 })
    );
}

#[test]
fn test_acc110_unused_bank_is_deleted() {
    let mut book = started();
    let (bank, _) = book.create_bank("Banque Alpha").unwrap();
    let ((), facts) = book.delete_bank(&bank).unwrap();
    assert!(book.banks.is_empty());
    assert_eq!(facts, [Fact::BankDeleted]);
}

#[test]
fn test_acc120_holder_is_created_and_acc130_renamed() {
    let mut book = started();
    let (id, facts) = book.create_holder("Camille").unwrap();
    assert_eq!(facts, [Fact::HolderCreated]);
    let ((), facts) = book.rename_holder(&id, "Camille D.").unwrap();
    assert_eq!(facts, [Fact::HolderRenamed]);
}

#[test]
fn test_acc140_holder_an_account_has_is_not_deleted() {
    let mut book = started();
    create(&mut book, "Courant");
    let holder = me(&book);
    assert_eq!(
        book.delete_holder(&holder),
        Err(AccountsError::InUse { account_count: 1 })
    );
}

#[test]
fn test_acc140_unused_holder_is_deleted() {
    let mut book = started();
    let (id, _) = book.create_holder("Camille").unwrap();
    let ((), facts) = book.delete_holder(&id).unwrap();
    assert_eq!(book.holders.len(), 1);
    assert_eq!(facts, [Fact::HolderDeleted]);
}

// ACC-150 to ACC-200

#[test]
fn test_acc150_account_takes_the_defaults_and_comes_last_in_its_group() {
    let mut book = started();
    create(&mut book, "Premier");
    let id = create(&mut book, "Second");
    let account = stored(&book, &id);
    assert_eq!(account.position, 2);
    assert_eq!(account.account_type, AccountType::Current);
    assert_eq!(account.account_number, None);
    assert_eq!(account.note, None);
    assert_eq!(account.opening_date, today());
    assert_eq!(account.opening_balance, Amount(0));
    assert_eq!(account.overdraft_limit, None);
    assert!(!account.left_out_of_totals);
    assert_eq!(account.account_state, AccountState::Open);
}

#[test]
fn test_acc150_account_created_records_account_created() {
    let mut book = started();
    let values = new_account(&book, "Courant");
    let (_, facts) = book.create_account(values, today()).unwrap();
    assert_eq!(facts, [Fact::AccountCreated]);
}

#[test]
fn test_acc390_every_refused_value_is_reported_at_once() {
    let mut book = started();
    create(&mut book, "Courant");
    let values = NewAccount {
        name: "COURANT".to_owned(),
        account_group_id: group(&book, 1),
        holder_ids: vec![],
        note: Some("n".repeat(2001)),
        overdraft_limit: Some(Amount(-1)),
        bank_id: Some(BankId::new()),
        ..NewAccount::default()
    };
    assert_eq!(
        refusals(book.create_account(values, today())),
        [
            Refusal::NameTaken,
            Refusal::BankUnknown,
            Refusal::NoteTooLong,
            Refusal::NegativeOverdraftLimit
        ]
    );
    assert_eq!(book.accounts.len(), 1);
}

#[test]
fn test_acc020_account_named_like_a_closed_one_is_refused() {
    let mut book = started();
    let id = create(&mut book, "Ancien");
    book.close_account(&id).unwrap();
    let values = new_account(&book, "ancien");
    assert_eq!(
        refusals(book.create_account(values, today())),
        [Refusal::NameTaken]
    );
}

#[test]
fn test_acc170_account_number_another_account_has_is_refused() {
    let mut book = started();
    let mut values = new_account(&book, "Premier");
    values.account_number = Some("FR76 0000 1111".to_owned());
    book.create_account(values, today()).unwrap();
    let mut values = new_account(&book, "Second");
    values.account_number = Some("fr7600001111".to_owned());
    assert_eq!(
        refusals(book.create_account(values, today())),
        [Refusal::AccountNumberTaken]
    );
}

#[test]
fn test_acc190_overdraft_limit_of_zero_is_kept_apart_from_none() {
    let mut book = started();
    let mut values = new_account(&book, "Courant");
    values.overdraft_limit = Some(Amount(0));
    let (id, _) = book.create_account(values, today()).unwrap();
    assert_eq!(stored(&book, &id).overdraft_limit, Some(Amount(0)));
}

#[test]
fn test_acc200_account_with_no_holder_is_created() {
    let mut book = started();
    let mut values = new_account(&book, "Courant");
    values.holder_ids = vec![];
    let (id, _) = book.create_account(values, today()).unwrap();
    assert!(stored(&book, &id).holder_ids.is_empty());
}

#[test]
fn test_acc200_account_changed_to_no_holder_keeps_none() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    let mut values = values_of(&book, &id);
    values.holder_ids = vec![];
    book.change_account(&id, values, false).unwrap();
    assert!(stored(&book, &id).holder_ids.is_empty());
}

#[test]
fn test_acc200_holder_named_twice_is_refused() {
    let mut book = started();
    let mut values = new_account(&book, "Joint");
    values.holder_ids = vec![me(&book), me(&book)];
    assert_eq!(
        refusals(book.create_account(values, today())),
        [Refusal::HolderRepeated]
    );
}

#[test]
fn test_acc310_account_in_an_unknown_group_is_refused() {
    let mut book = started();
    let mut values = new_account(&book, "Courant");
    values.account_group_id = AccountGroupId::new();
    assert_eq!(
        refusals(book.create_account(values, today())),
        [Refusal::AccountGroupUnknown]
    );
}

#[test]
fn test_acc310_unknown_account_is_not_found() {
    let mut book = started();
    assert_eq!(
        book.close_account(&AccountId::new()),
        Err(AccountsError::NotFound {
            kind: EntityKind::Account
        })
    );
}

// ACC-210 to ACC-300, ACC-320, ACC-380

#[test]
fn test_acc210_account_renamed_records_account_renamed() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    let mut values = values_of(&book, &id);
    values.name = "Quotidien".to_owned();
    let ((), facts) = book.change_account(&id, values, false).unwrap();
    assert_eq!(stored(&book, &id).name, "Quotidien");
    assert_eq!(facts, [Fact::AccountRenamed]);
}

#[test]
fn test_acc220_account_moved_goes_last_and_its_old_group_closes_up() {
    let mut book = started();
    let first = create(&mut book, "Premier");
    let second = create(&mut book, "Second");
    let mut values = values_of(&book, &first);
    values.account_group_id = group(&book, 2);
    let ((), facts) = book.change_account(&first, values, false).unwrap();
    assert_eq!(stored(&book, &first).position, 1);
    assert_eq!(stored(&book, &second).position, 1);
    assert_eq!(facts, [Fact::AccountMoved]);
}

#[test]
fn test_acc230_account_reordered_keeps_the_others_in_order() {
    let mut book = started();
    let first = create(&mut book, "Premier");
    let second = create(&mut book, "Second");
    let third = create(&mut book, "Troisième");
    let ((), facts) = book.reorder_account(&third, 1).unwrap();
    assert_eq!(stored(&book, &third).position, 1);
    assert_eq!(stored(&book, &first).position, 2);
    assert_eq!(stored(&book, &second).position, 3);
    assert_eq!(facts, [Fact::AccountsReordered]);
}

#[test]
fn test_acc230_account_reordered_past_its_group_is_refused() {
    let mut book = started();
    let id = create(&mut book, "Seul");
    assert_eq!(
        book.reorder_account(&id, 2),
        Err(AccountsError::PositionOutOfRange)
    );
}

#[test]
fn test_acc240_acc250_acc260_acc270_each_change_records_its_fact() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    let mut values = values_of(&book, &id);
    values.opening_balance = Amount(-12_345);
    values.opening_date = day(2019, 9, 3);
    values.account_type = AccountType::Savings;
    values.left_out_of_totals = true;
    let ((), facts) = book.change_account(&id, values, false).unwrap();
    assert_eq!(
        facts,
        [
            Fact::OpeningBalanceChanged,
            Fact::OpeningDateChanged,
            Fact::AccountDetailsChanged,
            Fact::AccountLeftOutOfTotals
        ]
    );
    let mut values = values_of(&book, &id);
    values.left_out_of_totals = false;
    let ((), facts) = book.change_account(&id, values, false).unwrap();
    assert_eq!(facts, [Fact::AccountCountedInTotals]);
}

#[test]
fn test_acc320_account_saved_unchanged_records_nothing() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    let values = values_of(&book, &id);
    let ((), facts) = book.change_account(&id, values, false).unwrap();
    assert!(facts.is_empty());
}

#[test]
fn test_acc380_one_refused_change_applies_none() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    let before = book.clone();
    let mut values = values_of(&book, &id);
    values.opening_balance = Amount(500);
    values.holder_ids = vec![me(&book), me(&book)];
    assert_eq!(
        refusals(book.change_account(&id, values, false)),
        [Refusal::HolderRepeated]
    );
    assert_eq!(book, before);
}

#[test]
fn test_acc020_account_renamed_to_its_own_name_in_another_case_is_admitted() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    let mut values = values_of(&book, &id);
    values.name = "COURANT".to_owned();
    assert!(book.change_account(&id, values, false).is_ok());
}

#[test]
fn test_acc280_account_closed_keeps_its_group_and_position() {
    let mut book = started();
    create(&mut book, "Premier");
    let id = create(&mut book, "Second");
    let ((), facts) = book.close_account(&id).unwrap();
    let account = stored(&book, &id);
    assert_eq!(account.account_state, AccountState::Closed);
    assert_eq!(account.position, 2);
    assert_eq!(facts, [Fact::AccountClosed]);
    assert_eq!(book.close_account(&id), Err(AccountsError::AlreadyClosed));
}

#[test]
fn test_acc290_closed_account_is_reopened_once() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    book.close_account(&id).unwrap();
    let ((), facts) = book.reopen_account(&id).unwrap();
    assert_eq!(facts, [Fact::AccountReopened]);
    assert_eq!(book.reopen_account(&id), Err(AccountsError::AlreadyOpen));
}

#[test]
fn test_acc300_closed_account_is_renamed_like_an_open_one() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    book.close_account(&id).unwrap();
    let mut values = values_of(&book, &id);
    values.name = "Ancien courant".to_owned();
    let ((), facts) = book.change_account(&id, values, false).unwrap();
    assert_eq!(facts, [Fact::AccountRenamed]);
}

// ACC-330 to ACC-370

#[test]
fn test_acc330_acc340_balances_equal_the_opening_balance_without_transactions() {
    let mut book = started();
    let mut values = new_account(&book, "Courant");
    values.opening_balance = Some(Amount(150_000));
    book.create_account(values, today()).unwrap();
    let account = &book.overview(&HashMap::new()).account_groups[0].accounts[0];
    assert_eq!(account.real_balance, Amount(150_000));
    assert_eq!(account.bank_balance, Amount(150_000));
}

#[test]
fn test_acc330_acc340_balances_add_all_transactions_and_the_reconciled_ones() {
    let mut book = started();
    let mut values = new_account(&book, "Courant");
    values.opening_balance = Some(Amount(150_000));
    let (id, _) = book.create_account(values, today()).unwrap();
    let sums = TransactionSums {
        all_transactions: Amount(-42_000),
        reconciled_transactions: Amount(-30_000),
        ..TransactionSums::default()
    };
    let overview = book.overview(&HashMap::from([(id.clone(), sums)]));
    let account = &overview.account_groups[0].accounts[0];
    assert_eq!(account.real_balance, Amount(108_000));
    assert_eq!(account.bank_balance, Amount(120_000));
    let alone = Totals::of_account(Amount(150_000), &sums);
    assert_eq!(
        (alone.real_balance, alone.bank_balance),
        (Amount(108_000), Amount(120_000))
    );
}

#[test]
fn test_acc310_opening_balance_of_an_unknown_account_is_refused() {
    let mut book = started();
    let mut values = new_account(&book, "Courant");
    values.opening_balance = Some(Amount(-2_500));
    let (id, _) = book.create_account(values, today()).unwrap();
    let known = book.known_account(&id).map(Account::opening_balance);
    assert_eq!(known, Ok(Amount(-2_500)));
    let unknown = book
        .known_account(&AccountId::new())
        .map(Account::opening_balance);
    assert_eq!(unknown, Err(AccountsError::not_found(EntityKind::Account)));
}

#[test]
fn test_acc010_e3_account_group_total_adds_the_amounts_as_held() {
    let mut book = started();
    let mut ids = Vec::new();
    for name in ["A", "B"] {
        let mut values = new_account(&book, name);
        values.opening_balance = Some(Amount(0));
        let (id, _) = book.create_account(values, today()).unwrap();
        ids.push(id);
    }
    // 0.33333 euro on one account, 0.66667 euro on the other.
    let sums = |all| TransactionSums {
        all_transactions: Amount(all),
        reconciled_transactions: Amount(all),
        ..TransactionSums::default()
    };
    let overview = book.overview(&HashMap::from([
        (ids[0].clone(), sums(33_333)),
        (ids[1].clone(), sums(66_667)),
    ]));
    assert_eq!(
        overview.account_groups[0].account_group_total.real_balance,
        Amount(100_000)
    );
    assert_eq!(overview.overall_total.real_balance, Amount(100_000));
}

#[test]
fn test_acc350_acc360_totals_leave_out_closed_and_left_out_accounts() {
    let mut book = started();
    for (name, amount, left_out) in [("A", 1_000, false), ("B", 2_000, true), ("C", 4_000, false)] {
        let mut values = new_account(&book, name);
        values.opening_balance = Some(Amount(amount));
        values.left_out_of_totals = Some(left_out);
        book.create_account(values, today()).unwrap();
    }
    let id_of = |book: &AccountBook, name: &str| {
        book.accounts
            .iter()
            .find(|a| a.name == name)
            .unwrap()
            .id
            .clone()
    };
    let (a, b, c) = (id_of(&book, "A"), id_of(&book, "B"), id_of(&book, "C"));
    book.close_account(&c).unwrap();
    let mut values = new_account(&book, "D");
    values.account_group_id = group(&book, 2);
    values.opening_balance = Some(Amount(8_000));
    let (d, _) = book.create_account(values, today()).unwrap();
    let sums = |all, reconciled| TransactionSums {
        all_transactions: Amount(all),
        reconciled_transactions: Amount(reconciled),
        ..TransactionSums::default()
    };
    let overview = book.overview(&HashMap::from([
        (a.clone(), sums(500, 200)),
        (b.clone(), sums(70_000, 70_000)),
        (c.clone(), sums(-90_000, 0)),
        (d.clone(), sums(-3_000, -1_000)),
    ]));
    assert_eq!(
        overview.account_groups[0].account_group_total.real_balance,
        Amount(1_500)
    );
    assert_eq!(
        overview.account_groups[0].account_group_total.bank_balance,
        Amount(1_200)
    );
    assert_eq!(overview.account_groups[0].accounts.len(), 3);
    assert_eq!(overview.overall_total.real_balance, Amount(6_500));
    assert_eq!(overview.overall_total.bank_balance, Amount(8_200));
}

#[test]
fn test_acc370_account_counts_include_closed_accounts() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    create(&mut book, "Joint");
    book.close_account(&id).unwrap();
    let lists = book.lists();
    assert_eq!(lists.account_groups[0].account_count, 2);
    assert_eq!(lists.account_groups[1].account_count, 0);
    assert_eq!(lists.holders[0].account_count, 2);
}

#[test]
fn test_acc320_holders_given_in_a_new_order_alone_record_nothing() {
    let mut book = started();
    let (camille, _) = book.create_holder("Camille").unwrap();
    let mut values = new_account(&book, "Joint");
    values.holder_ids = vec![me(&book), camille.clone()];
    let (id, _) = book.create_account(values, today()).unwrap();
    let mut values = values_of(&book, &id);
    values.holder_ids = vec![camille, me(&book)];
    let ((), facts) = book.change_account(&id, values, false).unwrap();
    assert!(facts.is_empty());
}

#[test]
fn test_acc320_account_reordered_to_its_position_records_nothing() {
    let mut book = started();
    let id = create(&mut book, "Seul");
    let ((), facts) = book.reorder_account(&id, 1).unwrap();
    assert!(facts.is_empty());
}

#[test]
fn test_acc030_first_start_on_a_book_with_an_account_group_creates_nothing() {
    let mut book = AccountBook::default();
    book.create_account_group("Projets").unwrap();
    assert!(book.first_start(Language::Fr).is_empty());
    assert_eq!(book.account_groups.len(), 1);
    assert!(book.holders.is_empty());
}

#[test]
fn test_acc260_bank_holders_number_note_and_limit_changed_record_one_fact() {
    let mut book = started();
    let (bank, _) = book.create_bank("Banque Alpha").unwrap();
    let (camille, _) = book.create_holder("Camille").unwrap();
    let id = create(&mut book, "Courant");
    let mut values = values_of(&book, &id);
    values.bank_id = Some(bank);
    values.holder_ids = vec![me(&book), camille];
    values.account_number = Some("FR76 1111".to_owned());
    values.note = Some("Compte du quotidien".to_owned());
    values.overdraft_limit = Some(Amount(50_000));
    let ((), facts) = book.change_account(&id, values, false).unwrap();
    assert_eq!(facts, [Fact::AccountDetailsChanged]);
    let mut values = values_of(&book, &id);
    values.bank_id = None;
    let ((), facts) = book.change_account(&id, values, false).unwrap();
    assert_eq!(facts, [Fact::AccountDetailsChanged]);
    assert_eq!(stored(&book, &id).bank_id, None);
}

#[test]
fn test_acc390_every_refused_value_of_a_change_is_reported_at_once() {
    let mut book = started();
    create(&mut book, "Courant");
    let id = create(&mut book, "Joint");
    let mut values = values_of(&book, &id);
    values.name = " ".to_owned();
    values.holder_ids = vec![HolderId::new()];
    values.account_number = Some("1".repeat(51));
    assert_eq!(
        refusals(book.change_account(&id, values, false)),
        [
            Refusal::NameEmpty,
            Refusal::HolderUnknown,
            Refusal::AccountNumberTooLong
        ]
    );
}

#[test]
fn test_acc310_unknown_group_bank_or_holder_targets_are_not_found() {
    let mut book = started();
    assert_eq!(
        book.rename_account_group(&AccountGroupId::new(), "X"),
        Err(AccountsError::NotFound {
            kind: EntityKind::AccountGroup
        })
    );
    assert_eq!(
        book.delete_bank(&BankId::new()),
        Err(AccountsError::NotFound {
            kind: EntityKind::Bank
        })
    );
    assert_eq!(
        book.rename_holder(&HolderId::new(), "X"),
        Err(AccountsError::NotFound {
            kind: EntityKind::Holder
        })
    );
}

#[test]
fn test_acc320_group_reordered_to_its_position_and_bank_holder_renamed_to_their_names_record_nothing()
 {
    let mut book = started();
    let group_id = group(&book, 2);
    assert!(
        book.reorder_account_group(&group_id, 2)
            .unwrap()
            .1
            .is_empty()
    );
    let (bank, _) = book.create_bank("Banque Alpha").unwrap();
    assert!(
        book.rename_bank(&bank, " Banque Alpha ")
            .unwrap()
            .1
            .is_empty()
    );
    let holder = me(&book);
    let ((), facts) = book.rename_holder(&holder, "Moi").unwrap();
    assert!(facts.is_empty());
}

#[test]
fn test_acc020_bank_named_like_another_ignoring_case_is_refused() {
    let mut book = started();
    book.create_bank("Banque Alpha").unwrap();
    assert_eq!(
        refusals(book.create_bank("BANQUE ALPHA")),
        [Refusal::NameTaken]
    );
    let (camille, _) = book.create_holder("Camille").unwrap();
    assert_eq!(
        refusals(book.rename_holder(&camille, "moi")),
        [Refusal::NameTaken]
    );
}

#[test]
fn test_acc370_bank_count_includes_closed_accounts() {
    let mut book = started();
    let (bank, _) = book.create_bank("Banque Alpha").unwrap();
    let mut values = new_account(&book, "Courant");
    values.bank_id = Some(bank);
    let (id, _) = book.create_account(values, today()).unwrap();
    book.close_account(&id).unwrap();
    assert_eq!(book.lists().banks[0].account_count, 1);
}

#[test]
fn test_account_group_stored_at_position_0_cannot_be_restored() {
    assert_eq!(
        AccountGroup::restore(AccountGroupId("g".to_owned()), "Épargne".to_owned(), 0).err(),
        Some(Unrestorable("account_group.position"))
    );
}

#[test]
fn test_uxc190_checking_new_values_reports_every_refusal_and_saves_nothing() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    let mut values = values_of(&book, &id);
    values.name = " ".to_owned();
    values.note = Some("n".repeat(2001));
    let before = book.accounts.clone();
    assert_eq!(
        refusals(book.check_account(None, values.clone(), false)),
        [Refusal::NameEmpty, Refusal::NoteTooLong]
    );
    assert_eq!(book.accounts, before);
    values.name = "Joint".to_owned();
    values.note = None;
    assert_eq!(book.check_account(None, values, false), Ok(()));
    assert_eq!(book.accounts, before);
}

#[test]
fn test_uxc190_checking_an_account_s_values_admits_its_own_name() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    create(&mut book, "Joint");
    let mut values = values_of(&book, &id);
    assert_eq!(book.check_account(Some(&id), values.clone(), false), Ok(()));
    values.name = "JOINT".to_owned();
    assert_eq!(
        refusals(book.check_account(Some(&id), values, false)),
        [Refusal::NameTaken]
    );
}

#[test]
fn test_acc310_checking_an_unknown_account_s_values_is_not_found() {
    let mut book = started();
    let id = create(&mut book, "Courant");
    let values = values_of(&book, &id);
    assert!(matches!(
        book.check_account(Some(&AccountId::new()), values, false),
        Err(AccountsError::NotFound { .. })
    ));
}
