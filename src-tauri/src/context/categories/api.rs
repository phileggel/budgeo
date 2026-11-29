//! The categories domain's commands (`docs/contracts/categories-contract.md`).

use tauri::State;

use super::domain::{CategoryId, CategoryNode, Outcome, Place};
use super::error::CategoriesError;
use super::repository::SqliteCategoriesRepository;
use super::service::CategoriesService;

/// The categories service the window's commands share.
pub type Categories = CategoriesService<SqliteCategoriesRepository>;

/// A command's result; its facts reach the window through the change bus (ADR-002).
fn without_facts<T>(outcome: Outcome<T>) -> Result<T, CategoriesError> {
    Ok(outcome?.0)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_categories(
    categories: State<'_, Categories>,
) -> Result<Vec<CategoryNode>, CategoriesError> {
    categories.categories().await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_category(
    categories: State<'_, Categories>,
    name: String,
    place: Place,
) -> Result<CategoryId, CategoriesError> {
    without_facts(categories.create_category(&name, &place).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rename_category(
    categories: State<'_, Categories>,
    category_id: CategoryId,
    name: String,
) -> Result<(), CategoriesError> {
    without_facts(categories.rename_category(&category_id, &name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reorder_category(
    categories: State<'_, Categories>,
    category_id: CategoryId,
    position: u32,
) -> Result<(), CategoriesError> {
    without_facts(categories.reorder_category(&category_id, position).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn move_category(
    categories: State<'_, Categories>,
    category_id: CategoryId,
    place: Place,
) -> Result<(), CategoriesError> {
    without_facts(categories.move_category(&category_id, &place).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_category(
    categories: State<'_, Categories>,
    category_id: CategoryId,
) -> Result<(), CategoriesError> {
    without_facts(categories.delete_category(&category_id).await)
}
