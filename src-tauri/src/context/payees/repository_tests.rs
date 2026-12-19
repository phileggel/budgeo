use std::collections::HashSet;

use super::*;
use crate::context::payees::domain::{DefaultCategoryId, PayeeValues};

async fn repository() -> SqlitePayeesRepository {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("an in-memory database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("the migrations apply");
    SqlitePayeesRepository::new(pool)
}

#[tokio::test]
async fn test_payees_saved_are_loaded_as_they_were() {
    let repository = repository().await;
    let empty = repository.load().await.expect("loaded");
    let food = DefaultCategoryId("category-alimentation".to_owned());
    let categories: HashSet<_> = [food.clone()].into_iter().collect();
    let mut after = empty.clone();
    let baker = PayeeValues {
        name: "Boulangerie Brindille".to_owned(),
        default_category_id: Some(food),
        note: Some("pain du dimanche".to_owned()),
    };
    after.create(baker, &categories).expect("admitted");
    let insurer = PayeeValues {
        name: "Assurance Hêtre".to_owned(),
        ..PayeeValues::default()
    };
    after.create(insurer, &categories).expect("admitted");
    repository.save(&empty, &after).await.expect("saved");
    let loaded = repository.load().await.expect("loaded");
    assert_eq!(loaded.summaries(|_| 0), after.summaries(|_| 0));
}

#[tokio::test]
async fn test_payees_changed_merged_and_deleted_are_saved() {
    let repository = repository().await;
    let empty = repository.load().await.expect("loaded");
    let none = HashSet::new();
    let mut first = empty.clone();
    let mut create = |name: &str| {
        let values = PayeeValues {
            name: name.to_owned(),
            ..PayeeValues::default()
        };
        first.create(values, &none).expect("admitted").0
    };
    let baker = create("Boulangerie Brindille");
    let insurer = create("Assurance Hêtre");
    let garage = create("Garage Quartz");
    repository.save(&empty, &first).await.expect("saved");
    let mut second = first.clone();
    let changed = PayeeValues {
        name: "Garage du Quartz".to_owned(),
        default_category_id: None,
        note: Some("pneus".to_owned()),
    };
    second.change(&garage, changed, &none).expect("admitted");
    second.merge(&baker, &insurer).expect("merged");
    second.delete(&insurer, 0).expect("deleted");
    repository.save(&first, &second).await.expect("saved");
    let loaded = repository.load().await.expect("loaded");
    assert_eq!(loaded.summaries(|_| 0), second.summaries(|_| 0));
    assert_eq!(loaded.payees().len(), 1);
}
