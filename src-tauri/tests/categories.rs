//! Flow tests: the categories service from input to stored result, on SQLite in memory.

use budgeo_lib::changes::{Change, ChangeBus};
use budgeo_lib::context::categories::domain::{Fact, Kind, Place};
use budgeo_lib::context::categories::error::CategoriesError;
use budgeo_lib::context::categories::repository::SqliteCategoriesRepository;
use budgeo_lib::context::categories::service::CategoriesService;
use sqlx::sqlite::SqlitePoolOptions;

async fn service_on(bus: &ChangeBus) -> CategoriesService<SqliteCategoriesRepository> {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    CategoriesService::new(SqliteCategoriesRepository::new(pool), bus.clone())
}

#[tokio::test]
async fn test_cat040_category_created_is_stored_and_published() {
    let bus = ChangeBus::default();
    let mut receiver = bus.subscribe();
    let categories = service_on(&bus).await;
    let (id, _) = categories
        .create_category(
            "Loisirs",
            &Place::Top {
                kind: Kind::Expense,
            },
        )
        .await
        .unwrap();
    let stored = categories.categories().await.unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].category_id, id);
    let published = receiver.try_recv().expect("a change is published");
    assert_eq!(published, Change::Categories(vec![Fact::CategoryCreated]));
}

#[tokio::test]
async fn test_cat090_refused_delete_publishes_nothing_and_keeps_the_tree() {
    let bus = ChangeBus::default();
    let categories = service_on(&bus).await;
    let top = Place::Top {
        kind: Kind::Expense,
    };
    let (food, _) = categories
        .create_category("Alimentation", &top)
        .await
        .unwrap();
    let under = Place::Under {
        category_id: food.clone(),
    };
    categories.create_category("Courses", &under).await.unwrap();
    let mut receiver = bus.subscribe();
    let refused = categories.delete_category(&food).await;
    assert_eq!(
        refused,
        Err(CategoriesError::HoldsCategories { category_count: 1 })
    );
    assert!(receiver.try_recv().is_err());
    let kept = categories.categories().await.unwrap();
    assert_eq!(kept.len(), 2);
}
