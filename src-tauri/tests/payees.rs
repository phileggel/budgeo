//! Flow tests: the payees service and the use case `payee_categories`, from input to stored
//! result, on SQLite in memory.

use std::collections::{HashMap, HashSet};

use budgeo_lib::changes::{Change, ChangeBus};
use budgeo_lib::context::categories::domain::{CategoryId, Fact as CategoryFact, Kind, Place};
use budgeo_lib::context::categories::error::CategoriesError;
use budgeo_lib::context::categories::repository::SqliteCategoriesRepository;
use budgeo_lib::context::categories::service::CategoriesService;
use budgeo_lib::context::payees::domain::{DefaultCategoryId, Fact, PayeeId, PayeeValues};
use budgeo_lib::context::payees::error::{PayeesError, Refusal};
use budgeo_lib::context::payees::repository::SqlitePayeesRepository;
use budgeo_lib::context::payees::service::PayeesService;
use budgeo_lib::context::transactions::repository::SqliteTransactionsRepository;
use budgeo_lib::context::transactions::service::TransactionsService;
use budgeo_lib::unit_of_work::Storage;
use budgeo_lib::use_cases::payee_categories::PayeeCategories;
use budgeo_lib::use_cases::payee_transactions::PayeeTransactions;
use sqlx::sqlite::SqlitePoolOptions;

type Categories = CategoriesService<SqliteCategoriesRepository>;
type Payees = PayeesService<SqlitePayeesRepository>;
type Transactions = TransactionsService<SqliteTransactionsRepository>;

/// The three services on one database, and the storage the use cases begin their units of
/// work on, as the application starts them.
async fn services_on(bus: &ChangeBus) -> (Categories, Payees, Transactions, Storage) {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("an in-memory database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("the migrations apply");
    (
        CategoriesService::new(SqliteCategoriesRepository::new(pool.clone()), bus.clone()),
        PayeesService::new(SqlitePayeesRepository::new(pool.clone()), bus.clone()),
        TransactionsService::new(SqliteTransactionsRepository::new(pool.clone()), bus.clone()),
        Storage::new(pool),
    )
}

fn values(name: &str) -> PayeeValues {
    PayeeValues {
        name: name.to_owned(),
        default_category_id: None,
        note: None,
    }
}

fn default_category(id: &CategoryId) -> Option<DefaultCategoryId> {
    Some(DefaultCategoryId(id.0.clone()))
}

fn published(receiver: &mut tokio::sync::broadcast::Receiver<Change>) -> Vec<Change> {
    std::iter::from_fn(|| receiver.try_recv().ok()).collect()
}

async fn category(categories: &Categories, name: &str, place: Place) -> CategoryId {
    categories
        .create_category(name, &place)
        .await
        .expect("created")
        .0
}

#[tokio::test]
async fn test_pay040_payee_created_is_stored_and_published() {
    let bus = ChangeBus::default();
    let (_, payees, _, _) = services_on(&bus).await;
    let mut receiver = bus.subscribe();
    let created = payees
        .create_payee(values("Boulangerie Brindille"), &HashSet::new())
        .await;
    let id = created.map(|(id, _)| id).expect("created");
    let stored = payees.payees(&HashMap::new()).await.expect("read");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].payee_id, id);
    assert_eq!(stored[0].transaction_count, 0);
    assert_eq!(
        published(&mut receiver),
        vec![Change::Payees {
            facts: vec![Fact::PayeeCreated]
        }]
    );
}

#[tokio::test]
async fn test_pay050_pay080_change_is_stored_and_a_change_of_nothing_publishes_nothing() {
    let bus = ChangeBus::default();
    let (_, payees, _, _) = services_on(&bus).await;
    let none = HashSet::new();
    let (baker, _) = payees
        .create_payee(values("Boulangerie Brindille"), &none)
        .await
        .expect("created");
    let mut receiver = bus.subscribe();
    let noted = PayeeValues {
        note: Some("pain du dimanche".to_owned()),
        ..values("Boulangerie Brindille")
    };
    let changed = payees.change_payee(&baker, noted.clone(), &none).await;
    assert_eq!(changed, Ok(((), vec![Fact::PayeeNoteChanged])));
    let again = payees.change_payee(&baker, noted, &none).await;
    assert_eq!(again, Ok(((), vec![])));
    assert_eq!(
        published(&mut receiver),
        vec![Change::Payees {
            facts: vec![Fact::PayeeNoteChanged]
        }]
    );
    let stored = payees.payees(&HashMap::new()).await.expect("read");
    assert_eq!(stored[0].note.as_deref(), Some("pain du dimanche"));
}

#[tokio::test]
async fn test_pay060_merge_deletes_the_payee_merged_and_publishes_only_payees_merged() {
    let bus = ChangeBus::default();
    let (_, payees, transactions, storage) = services_on(&bus).await;
    let none = HashSet::new();
    let (baker, _) = payees
        .create_payee(values("Boulangerie Brindille"), &none)
        .await
        .expect("created");
    let (insurer, _) = payees
        .create_payee(values("Assurance Hêtre"), &none)
        .await
        .expect("created");
    let mut receiver = bus.subscribe();
    let use_case = PayeeTransactions::default();
    let into_itself = use_case
        .merge_payee(&storage, &payees, &transactions, &baker, &baker)
        .await;
    assert_eq!(into_itself, Err(PayeesError::MergedIntoItself));
    use_case
        .merge_payee(&storage, &payees, &transactions, &baker, &insurer)
        .await
        .expect("merged");
    assert_eq!(
        published(&mut receiver),
        vec![Change::Payees {
            facts: vec![Fact::PayeesMerged]
        }]
    );
    let stored: Vec<PayeeId> = payees
        .payees(&HashMap::new())
        .await
        .expect("read")
        .into_iter()
        .map(|p| p.payee_id)
        .collect();
    assert_eq!(stored, vec![insurer]);
}

#[tokio::test]
async fn test_pay070_pay100_payee_deleted_is_gone_and_an_unknown_one_is_refused() {
    let bus = ChangeBus::default();
    let (_, payees, _, _) = services_on(&bus).await;
    let (baker, _) = payees
        .create_payee(values("Boulangerie Brindille"), &HashSet::new())
        .await
        .expect("created");
    let mut receiver = bus.subscribe();
    payees.delete_payee(&baker, 0).await.expect("deleted");
    let again = payees.delete_payee(&baker, 0).await;
    assert_eq!(again, Err(PayeesError::NotFound));
    assert_eq!(
        published(&mut receiver),
        vec![Change::Payees {
            facts: vec![Fact::PayeeDeleted]
        }]
    );
    assert_eq!(payees.payees(&HashMap::new()).await, Ok(vec![]));
}

#[tokio::test]
async fn test_pay020_default_category_of_either_kind_at_any_level_is_admitted() {
    let bus = ChangeBus::default();
    let (categories, payees, _, _) = services_on(&bus).await;
    let use_case = PayeeCategories::default();
    let wages = category(&categories, "Salaires", Place::Top { kind: Kind::Income }).await;
    let food = category(
        &categories,
        "Alimentation",
        Place::Top {
            kind: Kind::Expense,
        },
    )
    .await;
    let groceries = category(
        &categories,
        "Courses",
        Place::Under {
            category_id: food.clone(),
        },
    )
    .await;
    let employer = PayeeValues {
        default_category_id: default_category(&wages),
        ..values("Employeur Azur")
    };
    let created = use_case.create_payee(&categories, &payees, employer).await;
    assert_eq!(
        created.as_ref().map(|(_, facts)| facts.clone()),
        Ok(vec![Fact::PayeeCreated])
    );
    let grocer = PayeeValues {
        default_category_id: default_category(&groceries),
        ..values("Épicerie Lune")
    };
    let (grocer_id, _) = use_case
        .create_payee(&categories, &payees, grocer)
        .await
        .expect("created");
    let moved = PayeeValues {
        default_category_id: default_category(&food),
        ..values("Épicerie Lune")
    };
    let changed = use_case
        .change_payee(&categories, &payees, &grocer_id, moved)
        .await;
    assert_eq!(changed, Ok(((), vec![Fact::PayeeDefaultCategoryChanged])));
}

#[tokio::test]
async fn test_pay100_unknown_default_category_is_refused_and_nothing_changes() {
    let bus = ChangeBus::default();
    let (categories, payees, _, _) = services_on(&bus).await;
    let use_case = PayeeCategories::default();
    let (baker, _) = use_case
        .create_payee(&categories, &payees, values("Boulangerie Brindille"))
        .await
        .expect("created");
    let mut receiver = bus.subscribe();
    let unknown = PayeeValues {
        default_category_id: Some(DefaultCategoryId("category-inconnue".to_owned())),
        ..values("")
    };
    let created = use_case
        .create_payee(&categories, &payees, unknown.clone())
        .await;
    assert_eq!(
        created,
        Err(PayeesError::Refused {
            refusals: vec![Refusal::NameEmpty, Refusal::DefaultCategoryUnknown]
        })
    );
    let changed = use_case
        .change_payee(
            &categories,
            &payees,
            &baker,
            PayeeValues {
                name: "Boulangerie Brindille".to_owned(),
                ..unknown
            },
        )
        .await;
    assert_eq!(
        changed,
        Err(PayeesError::Refused {
            refusals: vec![Refusal::DefaultCategoryUnknown]
        })
    );
    assert!(published(&mut receiver).is_empty());
    let stored = payees.payees(&HashMap::new()).await.expect("read");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].default_category_id, None);
}

#[tokio::test]
async fn test_cat090_category_deleted_is_cleared_from_its_payees_and_their_facts_published() {
    let bus = ChangeBus::default();
    let (categories, payees, transactions, storage) = services_on(&bus).await;
    let use_case = PayeeCategories::default();
    let top = Place::Top {
        kind: Kind::Expense,
    };
    let food = category(&categories, "Alimentation", top.clone()).await;
    let housing = category(&categories, "Logement", top).await;
    for (name, category) in [
        ("Boulangerie Brindille", &food),
        ("Épicerie Lune", &food),
        ("Agence Nacelle", &housing),
    ] {
        let payee = PayeeValues {
            default_category_id: default_category(category),
            ..values(name)
        };
        use_case
            .create_payee(&categories, &payees, payee)
            .await
            .expect("created");
    }
    let mut receiver = bus.subscribe();
    let deleted = use_case
        .delete_category(&storage, &categories, &payees, &transactions, &food)
        .await;
    assert_eq!(deleted, Ok(()));
    assert_eq!(
        published(&mut receiver),
        vec![
            Change::Categories {
                facts: vec![CategoryFact::CategoryDeleted]
            },
            Change::Payees {
                facts: vec![
                    Fact::PayeeDefaultCategoryChanged,
                    Fact::PayeeDefaultCategoryChanged,
                ]
            },
        ]
    );
    let stored = payees.payees(&HashMap::new()).await.expect("read");
    let kept: Vec<(&str, Option<DefaultCategoryId>)> = stored
        .iter()
        .map(|p| (p.name.as_str(), p.default_category_id.clone()))
        .collect();
    assert_eq!(
        kept,
        vec![
            ("Agence Nacelle", default_category(&housing)),
            ("Boulangerie Brindille", None),
            ("Épicerie Lune", None),
        ]
    );
    let left: Vec<CategoryId> = categories
        .categories()
        .await
        .expect("read")
        .into_iter()
        .map(|c| c.category_id)
        .collect();
    assert_eq!(left, vec![housing]);
}

#[tokio::test]
async fn test_cat090_category_no_payee_has_publishes_only_its_deletion() {
    let bus = ChangeBus::default();
    let (categories, payees, transactions, storage) = services_on(&bus).await;
    let use_case = PayeeCategories::default();
    let food = category(
        &categories,
        "Alimentation",
        Place::Top {
            kind: Kind::Expense,
        },
    )
    .await;
    let mut receiver = bus.subscribe();
    let deleted = use_case
        .delete_category(&storage, &categories, &payees, &transactions, &food)
        .await;
    assert_eq!(deleted, Ok(()));
    assert_eq!(
        published(&mut receiver),
        vec![Change::Categories {
            facts: vec![CategoryFact::CategoryDeleted]
        }]
    );
}

#[tokio::test]
async fn test_cat090_refused_category_deletion_changes_no_payee() {
    let bus = ChangeBus::default();
    let (categories, payees, transactions, storage) = services_on(&bus).await;
    let use_case = PayeeCategories::default();
    let food = category(
        &categories,
        "Alimentation",
        Place::Top {
            kind: Kind::Expense,
        },
    )
    .await;
    category(
        &categories,
        "Courses",
        Place::Under {
            category_id: food.clone(),
        },
    )
    .await;
    let baker = PayeeValues {
        default_category_id: default_category(&food),
        ..values("Boulangerie Brindille")
    };
    use_case
        .create_payee(&categories, &payees, baker)
        .await
        .expect("created");
    let mut receiver = bus.subscribe();
    let refused = use_case
        .delete_category(&storage, &categories, &payees, &transactions, &food)
        .await;
    assert_eq!(
        refused,
        Err(CategoriesError::HoldsCategories { category_count: 1 })
    );
    let unknown = CategoryId("category-inconnue".to_owned());
    let missing = use_case
        .delete_category(&storage, &categories, &payees, &transactions, &unknown)
        .await;
    assert_eq!(missing, Err(CategoriesError::NotFound));
    assert!(published(&mut receiver).is_empty());
    let stored = payees.payees(&HashMap::new()).await.expect("read");
    assert_eq!(stored[0].default_category_id, default_category(&food));
}

/// Makes every later write of a payee fail in the database itself, as a full disk would.
async fn payees_unwritable(pool: &sqlx::SqlitePool) {
    sqlx::raw_sql(
        "CREATE TRIGGER payee_insert_fails BEFORE INSERT ON payee \
           BEGIN SELECT RAISE(ABORT, 'unwritable'); END; \
         CREATE TRIGGER payee_update_fails BEFORE UPDATE ON payee \
           BEGIN SELECT RAISE(ABORT, 'unwritable'); END; \
         CREATE TRIGGER payee_delete_fails BEFORE DELETE ON payee \
           BEGIN SELECT RAISE(ABORT, 'unwritable'); END;",
    )
    .execute(pool)
    .await
    .expect("triggers");
}

#[tokio::test]
async fn test_cat090_deletion_whose_payees_cannot_be_written_changes_nothing() {
    let bus = ChangeBus::default();
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("an in-memory database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("the migrations apply");
    let categories =
        CategoriesService::new(SqliteCategoriesRepository::new(pool.clone()), bus.clone());
    let payees = PayeesService::new(SqlitePayeesRepository::new(pool.clone()), bus.clone());
    let transactions =
        TransactionsService::new(SqliteTransactionsRepository::new(pool.clone()), bus.clone());
    let storage = Storage::new(pool.clone());
    let use_case = PayeeCategories::default();
    let food = category(
        &categories,
        "Alimentation",
        Place::Top {
            kind: Kind::Expense,
        },
    )
    .await;
    let baker = PayeeValues {
        default_category_id: default_category(&food),
        ..values("Boulangerie Brindille")
    };
    use_case
        .create_payee(&categories, &payees, baker)
        .await
        .expect("created");
    payees_unwritable(&pool).await;
    let mut receiver = bus.subscribe();
    let deleted = use_case
        .delete_category(&storage, &categories, &payees, &transactions, &food)
        .await;
    assert_eq!(deleted, Err(CategoriesError::StorageFailure));
    let left: Vec<CategoryId> = categories
        .categories()
        .await
        .expect("read")
        .into_iter()
        .map(|c| c.category_id)
        .collect();
    assert_eq!(left, vec![food.clone()]);
    let stored = payees.payees(&HashMap::new()).await.expect("read");
    assert_eq!(stored[0].default_category_id, default_category(&food));
    assert!(published(&mut receiver).is_empty());
}
