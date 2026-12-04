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
    assert_eq!(
        published,
        Change::Categories {
            facts: vec![Fact::CategoryCreated]
        }
    );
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
    let refused = categories.stage_delete(&food, 0).await.err();
    assert_eq!(
        refused,
        Some(CategoriesError::HoldsCategories { category_count: 1 })
    );
    assert!(receiver.try_recv().is_err());
    let kept = categories.categories().await.unwrap();
    assert_eq!(kept.len(), 2);
}

#[tokio::test]
async fn test_cat050_cat070_cat080_rename_reorder_and_move_are_stored_and_published() {
    let bus = ChangeBus::default();
    let categories = service_on(&bus).await;
    let top = Place::Top {
        kind: Kind::Expense,
    };
    let (food, _) = categories
        .create_category("Alimentation", &top)
        .await
        .unwrap();
    let (housing, _) = categories.create_category("Logement", &top).await.unwrap();
    let mut receiver = bus.subscribe();
    categories
        .rename_category(&food, "Nourriture")
        .await
        .unwrap();
    categories.reorder_category(&housing, 1).await.unwrap();
    let under = Place::Under {
        category_id: housing.clone(),
    };
    categories.move_category(&food, &under).await.unwrap();
    let published: Vec<Change> = std::iter::from_fn(|| receiver.try_recv().ok()).collect();
    assert_eq!(
        published,
        vec![
            Change::Categories {
                facts: vec![Fact::CategoryRenamed]
            },
            Change::Categories {
                facts: vec![Fact::CategoriesReordered]
            },
            Change::Categories {
                facts: vec![Fact::CategoryMoved]
            },
        ]
    );
    let stored = categories.categories().await.unwrap();
    let moved = stored
        .iter()
        .find(|n| n.category_id == food)
        .expect("stored");
    assert_eq!(moved.name, "Nourriture");
    assert_eq!(moved.category_group_id, Some(housing));
}

#[tokio::test]
async fn test_cat110_cat120_nothing_changed_or_unknown_publishes_nothing() {
    let bus = ChangeBus::default();
    let categories = service_on(&bus).await;
    let top = Place::Top {
        kind: Kind::Expense,
    };
    let (food, _) = categories
        .create_category("Alimentation", &top)
        .await
        .unwrap();
    let mut receiver = bus.subscribe();
    categories
        .rename_category(&food, "Alimentation")
        .await
        .unwrap();
    categories.reorder_category(&food, 1).await.unwrap();
    categories.move_category(&food, &top).await.unwrap();
    let unknown = budgeo_lib::context::categories::domain::CategoryId::new();
    let elsewhere = Place::Under {
        category_id: unknown.clone(),
    };
    assert_eq!(
        categories.reorder_category(&unknown, 1).await,
        Err(CategoriesError::NotFound)
    );
    assert_eq!(
        categories.move_category(&food, &elsewhere).await,
        Err(CategoriesError::NotFound)
    );
    assert!(receiver.try_recv().is_err());
}
