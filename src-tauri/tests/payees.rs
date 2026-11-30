//! Flow tests: the payees service and the use case `payee_categories`, from input to stored
//! result, on SQLite in memory.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use budgeo_lib::changes::{Change, ChangeBus};
use budgeo_lib::context::categories::domain::{CategoryId, Fact as CategoryFact, Kind, Place};
use budgeo_lib::context::categories::error::CategoriesError;
use budgeo_lib::context::categories::repository::SqliteCategoriesRepository;
use budgeo_lib::context::categories::service::CategoriesService;
use budgeo_lib::context::payees::domain::{
    DefaultCategoryId, Fact, PayeeBook, PayeeId, PayeeValues,
};
use budgeo_lib::context::payees::error::{PayeesError, Refusal};
use budgeo_lib::context::payees::repository::{PayeesRepository, SqlitePayeesRepository};
use budgeo_lib::context::payees::service::PayeesService;
use budgeo_lib::context::transactions::repository::SqliteTransactionsRepository;
use budgeo_lib::context::transactions::service::TransactionsService;
use budgeo_lib::use_cases::payee_categories::PayeeCategories;
use sqlx::sqlite::SqlitePoolOptions;

type Categories = CategoriesService<SqliteCategoriesRepository>;
type Payees = PayeesService<SqlitePayeesRepository>;
type Transactions = TransactionsService<SqliteTransactionsRepository>;

/// The three services on one database, as the application starts them.
async fn services_on(bus: &ChangeBus) -> (Categories, Payees, Transactions) {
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
        TransactionsService::new(SqliteTransactionsRepository::new(pool), bus.clone()),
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
    let (_, payees, _) = services_on(&bus).await;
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
    let (_, payees, _) = services_on(&bus).await;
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
    let (_, payees, _) = services_on(&bus).await;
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
    let into_itself = payees.merge_payee(&baker, &baker).await;
    assert_eq!(into_itself, Err(PayeesError::MergedIntoItself));
    payees.merge_payee(&baker, &insurer).await.expect("merged");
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
    let (_, payees, _) = services_on(&bus).await;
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
    let (categories, payees, _) = services_on(&bus).await;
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
    let (categories, payees, _) = services_on(&bus).await;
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
    let (categories, payees, transactions) = services_on(&bus).await;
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
        .delete_category(&categories, &payees, &transactions, &food)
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
    let (categories, payees, transactions) = services_on(&bus).await;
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
        .delete_category(&categories, &payees, &transactions, &food)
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
    let (categories, payees, transactions) = services_on(&bus).await;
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
        .delete_category(&categories, &payees, &transactions, &food)
        .await;
    assert_eq!(
        refused,
        Err(CategoriesError::HoldsCategories { category_count: 1 })
    );
    let unknown = CategoryId("category-inconnue".to_owned());
    let missing = use_case
        .delete_category(&categories, &payees, &transactions, &unknown)
        .await;
    assert_eq!(missing, Err(CategoriesError::NotFound));
    assert!(published(&mut receiver).is_empty());
    let stored = payees.payees(&HashMap::new()).await.expect("read");
    assert_eq!(stored[0].default_category_id, default_category(&food));
}

/// The payees in SQLite, whose writes fail while `failing` is set.
struct FailingPayees {
    stored: SqlitePayeesRepository,
    failing: Arc<AtomicBool>,
}

impl PayeesRepository for FailingPayees {
    async fn load(&self) -> Result<PayeeBook, PayeesError> {
        self.stored.load().await
    }

    async fn save(&self, before: &PayeeBook, after: &PayeeBook) -> Result<(), PayeesError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(PayeesError::StorageFailure);
        }
        self.stored.save(before, after).await
    }
}

#[tokio::test]
async fn test_cat090_payees_not_written_after_a_deletion_read_its_category_as_none() {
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
    let failing = Arc::new(AtomicBool::new(false));
    let payees = PayeesService::new(
        FailingPayees {
            stored: SqlitePayeesRepository::new(pool.clone()),
            failing: failing.clone(),
        },
        bus.clone(),
    );
    let transactions =
        TransactionsService::new(SqliteTransactionsRepository::new(pool), bus.clone());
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
    let (baker_id, _) = use_case
        .create_payee(&categories, &payees, baker)
        .await
        .expect("created");
    failing.store(true, Ordering::SeqCst);
    let deleted = use_case
        .delete_category(&categories, &payees, &transactions, &food)
        .await;
    assert_eq!(deleted, Err(CategoriesError::StorageFailure));
    failing.store(false, Ordering::SeqCst);
    assert_eq!(categories.categories().await, Ok(vec![]));
    let counts = transactions.transaction_counts().await.expect("read");
    let read = use_case
        .payees(&categories, &payees, &counts)
        .await
        .expect("read");
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].default_category_id, None);
    // Changed with the none it reads, the payee no longer has the category deleted.
    let changed = use_case
        .change_payee(
            &categories,
            &payees,
            &baker_id,
            values("Boulangerie Brindille"),
        )
        .await;
    assert_eq!(changed, Ok(((), vec![Fact::PayeeDefaultCategoryChanged])));
    let stored = payees.payees(&HashMap::new()).await.expect("read");
    assert_eq!(stored[0].default_category_id, None);
}
