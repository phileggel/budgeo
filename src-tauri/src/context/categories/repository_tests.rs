use super::*;
use crate::context::categories::domain::Place;

async fn repository() -> SqliteCategoriesRepository {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    SqliteCategoriesRepository::new(pool)
}

#[tokio::test]
async fn test_categories_saved_are_loaded_as_they_were() {
    let repository = repository().await;
    let before = repository.load().await.unwrap();
    let mut after = before.clone();
    let food = after
        .create(
            "Alimentation",
            &Place::Top {
                kind: Kind::Expense,
            },
        )
        .unwrap()
        .0;
    let place = Place::Under {
        category_id: food.clone(),
    };
    after.create("Courses", &place).unwrap();
    repository.save(&before, &after).await.unwrap();
    let loaded = repository.load().await.unwrap();
    assert_eq!(loaded.nodes(), after.nodes());
}

#[tokio::test]
async fn test_categories_moved_and_deleted_are_saved() {
    let repository = repository().await;
    let empty = repository.load().await.unwrap();
    let mut first = empty.clone();
    let food = first
        .create(
            "Alimentation",
            &Place::Top {
                kind: Kind::Expense,
            },
        )
        .unwrap()
        .0;
    let housing = first
        .create(
            "Logement",
            &Place::Top {
                kind: Kind::Expense,
            },
        )
        .unwrap()
        .0;
    repository.save(&empty, &first).await.unwrap();
    let mut second = first.clone();
    second
        .move_to(
            &food,
            &Place::Under {
                category_id: housing.clone(),
            },
        )
        .unwrap();
    repository.save(&first, &second).await.unwrap();
    let mut third = second.clone();
    third.delete(&food, 0).unwrap();
    repository.save(&second, &third).await.unwrap();
    let loaded = repository.load().await.unwrap();
    assert_eq!(loaded.nodes(), third.nodes());
}
