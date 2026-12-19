use super::*;

/// Two categories the tests take as existing; the payees domain only holds their identities.
fn categories() -> HashSet<DefaultCategoryId> {
    [food(), housing()].into_iter().collect()
}

fn food() -> DefaultCategoryId {
    DefaultCategoryId("category-alimentation".to_owned())
}

fn housing() -> DefaultCategoryId {
    DefaultCategoryId("category-logement".to_owned())
}

fn values(name: &str) -> PayeeValues {
    PayeeValues {
        name: name.to_owned(),
        default_category_id: None,
        note: None,
    }
}

/// A book with Boulangerie Brindille (default category Alimentation) and Assurance Hêtre.
/// Invented names.
fn book() -> (PayeeBook, [PayeeId; 2]) {
    let mut book = PayeeBook::default();
    let baker = book
        .create(
            PayeeValues {
                default_category_id: Some(food()),
                ..values("Boulangerie Brindille")
            },
            &categories(),
        )
        .expect("admitted")
        .0;
    let insurer = book
        .create(values("Assurance Hêtre"), &categories())
        .expect("admitted")
        .0;
    (book, [baker, insurer])
}

fn get<'a>(book: &'a PayeeBook, id: &PayeeId) -> Option<&'a Payee> {
    book.payees().iter().find(|p| &p.id == id)
}

fn refused(refusals: Vec<Refusal>) -> PayeesError {
    PayeesError::Refused { refusals }
}

#[test]
fn test_pay010_name_is_kept_without_its_blanks() {
    let (mut book, _) = book();
    let created = book.create(values("  Employeur Azur \t"), &categories());
    let id = created.map(|(id, _)| id);
    let name = id
        .ok()
        .and_then(|id| get(&book, &id).map(|p| p.name.clone()));
    assert_eq!(name.as_deref(), Some("Employeur Azur"));
}

#[test]
fn test_pay010_name_empty_too_long_or_taken_ignoring_case_is_refused() {
    let (mut book, _) = book();
    assert_eq!(
        book.create(values(" \t"), &categories()),
        Err(refused(vec![Refusal::NameEmpty]))
    );
    assert_eq!(
        book.create(values(&"p".repeat(101)), &categories()),
        Err(refused(vec![Refusal::NameTooLong]))
    );
    assert_eq!(
        book.create(values("BOULANGERIE brindille"), &categories()),
        Err(refused(vec![Refusal::NameTaken]))
    );
}

#[test]
fn test_pay010_name_differing_by_an_accent_is_another_name() {
    let (mut book, _) = book();
    assert!(
        book.create(values("Assurance Hetre"), &categories())
            .is_ok()
    );
}

#[test]
fn test_pay020_default_category_that_exists_is_admitted() {
    let (mut book, _) = book();
    let created = book.create(
        PayeeValues {
            default_category_id: Some(housing()),
            ..values("Agence Nacelle")
        },
        &categories(),
    );
    let id = created.map(|(id, _)| id);
    let category = id
        .ok()
        .and_then(|id| get(&book, &id).and_then(|p| p.default_category_id.clone()));
    assert_eq!(category, Some(housing()));
}

#[test]
fn test_pay030_blank_note_means_none_and_a_note_is_kept_as_written() {
    let (mut book, _) = book();
    let blank = book
        .create(
            PayeeValues {
                note: Some("  \n".to_owned()),
                ..values("Garage Quartz")
            },
            &categories(),
        )
        .map(|(id, _)| id);
    let note = blank
        .ok()
        .and_then(|id| get(&book, &id).map(|p| p.note.clone()));
    assert_eq!(note, Some(None));
    let written = book
        .create(
            PayeeValues {
                note: Some(" ouvert le lundi ".to_owned()),
                ..values("Fleuriste Ambre")
            },
            &categories(),
        )
        .map(|(id, _)| id);
    let note = written
        .ok()
        .and_then(|id| get(&book, &id).and_then(|p| p.note.clone()));
    assert_eq!(note.as_deref(), Some(" ouvert le lundi "));
}

#[test]
fn test_pay040_payee_created_records_payee_created() {
    let (mut book, _) = book();
    let facts = book
        .create(values("Employeur Azur"), &categories())
        .map(|(_, facts)| facts);
    assert_eq!(facts, Ok(vec![Fact::PayeeCreated]));
    assert_eq!(book.payees().len(), 3);
}

#[test]
fn test_pay040_every_refused_value_is_reported_and_nothing_is_created() {
    let (mut book, _) = book();
    let before = book.clone();
    let created = book.create(
        PayeeValues {
            name: "assurance hêtre".to_owned(),
            default_category_id: Some(DefaultCategoryId("category-inconnue".to_owned())),
            note: Some("n".repeat(2001)),
        },
        &categories(),
    );
    assert_eq!(
        created,
        Err(refused(vec![
            Refusal::NameTaken,
            Refusal::DefaultCategoryUnknown,
            Refusal::NoteTooLong,
        ]))
    );
    assert_eq!(book, before);
}

#[test]
fn test_pay050_each_changed_field_records_its_own_fact() {
    let (mut book, [baker, _]) = book();
    let changed = book.change(
        &baker,
        PayeeValues {
            name: "Boulangerie des Brindilles".to_owned(),
            default_category_id: Some(housing()),
            note: Some("pain du dimanche".to_owned()),
        },
        &categories(),
    );
    assert_eq!(
        changed,
        Ok((
            (),
            vec![
                Fact::PayeeRenamed,
                Fact::PayeeDefaultCategoryChanged,
                Fact::PayeeNoteChanged,
            ]
        ))
    );
    let payee = get(&book, &baker).cloned();
    assert_eq!(
        payee,
        Some(Payee::restore(
            baker,
            "Boulangerie des Brindilles".to_owned(),
            Some(housing()),
            Some("pain du dimanche".to_owned()),
        ))
    );
}

#[test]
fn test_pay050_default_category_removed_records_its_fact_only() {
    let (mut book, [baker, _]) = book();
    let changed = book.change(&baker, values("Boulangerie Brindille"), &categories());
    assert_eq!(changed, Ok(((), vec![Fact::PayeeDefaultCategoryChanged])));
}

#[test]
fn test_pay050_rename_to_its_own_name_in_other_case_is_admitted() {
    let (mut book, [_, insurer]) = book();
    let changed = book.change(&insurer, values("ASSURANCE HÊTRE"), &categories());
    assert_eq!(changed, Ok(((), vec![Fact::PayeeRenamed])));
}

#[test]
fn test_pay050_one_refused_value_applies_none_and_reports_every_refusal() {
    let (mut book, [baker, _]) = book();
    let before = book.clone();
    let changed = book.change(
        &baker,
        PayeeValues {
            name: "Assurance Hêtre".to_owned(),
            default_category_id: Some(housing()),
            note: Some("n".repeat(2001)),
        },
        &categories(),
    );
    assert_eq!(
        changed,
        Err(refused(vec![Refusal::NameTaken, Refusal::NoteTooLong]))
    );
    assert_eq!(book, before);
}

#[test]
fn test_pay060_merge_deletes_the_payee_merged_and_records_only_payees_merged() {
    let (mut book, [baker, insurer]) = book();
    let kept = get(&book, &insurer).cloned();
    assert_eq!(
        book.merge(&baker, &insurer),
        Ok(((), vec![Fact::PayeesMerged]))
    );
    assert_eq!(get(&book, &baker), None);
    // The payee kept keeps its name, default category and note.
    assert_eq!(get(&book, &insurer).cloned(), kept);
}

#[test]
fn test_pay060_merge_into_itself_is_refused() {
    let (mut book, [baker, _]) = book();
    let before = book.clone();
    assert_eq!(
        book.merge(&baker, &baker),
        Err(PayeesError::MergedIntoItself)
    );
    assert_eq!(book, before);
}

#[test]
fn test_pay070_payee_no_transaction_has_is_deleted() {
    let (mut book, [baker, _]) = book();
    assert_eq!(book.delete(&baker, 0), Ok(((), vec![Fact::PayeeDeleted])));
    assert_eq!(get(&book, &baker), None);
}

#[test]
fn test_pay070_payee_transactions_have_is_refused_with_their_count() {
    let (mut book, [baker, _]) = book();
    let before = book.clone();
    assert_eq!(
        book.delete(&baker, 3),
        Err(PayeesError::HasTransactions {
            transaction_count: 3
        })
    );
    assert_eq!(book, before);
}

#[test]
fn test_pay080_change_that_changes_nothing_records_no_fact() {
    let (mut book, [baker, _]) = book();
    let before = book.clone();
    let same = PayeeValues {
        name: " Boulangerie Brindille ".to_owned(),
        default_category_id: Some(food()),
        note: Some("   ".to_owned()),
    };
    assert_eq!(book.change(&baker, same, &categories()), Ok(((), vec![])));
    assert_eq!(book, before);
}

#[test]
fn test_pay090_transaction_count_is_given_for_each_payee() {
    let (book, [baker, insurer]) = book();
    let summaries = book.summaries(|id| if id == &baker { 2 } else { 0 });
    let count = |id: &PayeeId| {
        summaries
            .iter()
            .find(|s| &s.payee_id == id)
            .map(|s| s.transaction_count)
    };
    assert_eq!(count(&baker), Some(2));
    assert_eq!(count(&insurer), Some(0));
}

#[test]
fn test_pay100_unknown_payee_is_refused_and_nothing_changes() {
    let (mut book, [baker, _]) = book();
    let before = book.clone();
    let unknown = PayeeId("payee-inconnu".to_owned());
    assert_eq!(
        book.change(&unknown, values("Garage Quartz"), &categories()),
        Err(PayeesError::NotFound)
    );
    assert_eq!(book.merge(&unknown, &baker), Err(PayeesError::NotFound));
    assert_eq!(book.merge(&baker, &unknown), Err(PayeesError::NotFound));
    assert_eq!(book.delete(&unknown, 0), Err(PayeesError::NotFound));
    assert_eq!(book, before);
}

#[test]
fn test_pay100_unknown_default_category_is_refused_and_nothing_changes() {
    let (mut book, [_, insurer]) = book();
    let before = book.clone();
    let unknown = PayeeValues {
        default_category_id: Some(DefaultCategoryId("category-inconnue".to_owned())),
        ..values("Assurance Hêtre")
    };
    assert_eq!(
        book.change(&insurer, unknown.clone(), &categories()),
        Err(refused(vec![Refusal::DefaultCategoryUnknown]))
    );
    assert_eq!(
        book.create(
            PayeeValues {
                name: "Garage Quartz".to_owned(),
                ..unknown
            },
            &categories()
        ),
        Err(refused(vec![Refusal::DefaultCategoryUnknown]))
    );
    assert_eq!(book, before);
}

#[test]
fn test_pay110_every_payee_is_given_with_its_default_category_and_note() {
    let (mut book, [baker, insurer]) = book();
    let noted = PayeeValues {
        note: Some("contrat habitation".to_owned()),
        ..values("Assurance Hêtre")
    };
    assert!(book.change(&insurer, noted, &categories()).is_ok());
    let summaries = book.summaries(|_| 0);
    assert_eq!(
        summaries,
        vec![
            PayeeSummary {
                payee_id: insurer,
                name: "Assurance Hêtre".to_owned(),
                default_category_id: None,
                note: Some("contrat habitation".to_owned()),
                transaction_count: 0,
            },
            PayeeSummary {
                payee_id: baker,
                name: "Boulangerie Brindille".to_owned(),
                default_category_id: Some(food()),
                note: None,
                transaction_count: 0,
            },
        ]
    );
}

#[test]
fn test_cat090_category_deleted_leaves_its_payees_without_default_category() {
    let (mut book, [baker, insurer]) = book();
    let second = PayeeValues {
        default_category_id: Some(food()),
        ..values("Épicerie Lune")
    };
    let grocer = book.create(second, &categories()).map(|(id, _)| id);
    assert_eq!(
        book.clear_default_category(&food()),
        Ok((
            (),
            vec![
                Fact::PayeeDefaultCategoryChanged,
                Fact::PayeeDefaultCategoryChanged,
            ]
        ))
    );
    let category = |id: &PayeeId| get(&book, id).map(|p| p.default_category_id.clone());
    assert_eq!(category(&baker), Some(None));
    assert_eq!(category(&insurer), Some(None));
    assert_eq!(grocer.map(|id| category(&id)), Ok(Some(None)));
}

#[test]
fn test_cat090_category_no_payee_has_records_no_fact() {
    let (mut book, _) = book();
    let before = book.clone();
    assert_eq!(book.clear_default_category(&housing()), Ok(((), vec![])));
    assert_eq!(book, before);
}

#[test]
fn test_imp016_emptying_removes_every_payee() {
    let (mut book, _) = book();
    assert_eq!(book.empty(), [Fact::BudgeoEmptied]);
    assert_eq!(book, PayeeBook::default());
}
