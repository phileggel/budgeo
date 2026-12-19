//! The category tree and its rules (CAT-010 to CAT-120).

use serde::{Deserialize, Serialize};
use specta::Type;
use unicode_normalization::UnicodeNormalization;

use super::values::{CategoryId, Fact, Kind};
use crate::context::categories::error::{CategoriesError, Refusal};

/// What a rule gives back: its value and the facts it recorded, or why it was refused.
pub type Outcome<T> = Result<(T, Vec<Fact>), CategoriesError>;

/// A stored value the core cannot read: the column it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unrestorable(pub &'static str);

/// The most characters a name has (CAT-010).
pub const NAME_MAX: usize = 100;
/// The deepest level (CAT-030).
pub const DEEPEST: u32 = 4;

/// Where a category goes: at the top of a kind, or under another category (CAT-040, CAT-080).
/// An unknown field is rejected before the command runs, as the boundary's argument error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "at", rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    Top { kind: Kind },
    Under { category_id: CategoryId },
}

/// A category as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: CategoryId,
    pub name: String,
    pub kind: Kind,
    /// The category it is under; none at the top.
    pub group: Option<CategoryId>,
    pub position: u32,
}

impl Category {
    /// A category as stored; its position runs from 1 (CAT-060).
    pub fn restore(
        id: CategoryId,
        name: String,
        kind: Kind,
        group: Option<CategoryId>,
        position: u32,
    ) -> Result<Self, Unrestorable> {
        if position == 0 {
            return Err(Unrestorable("category.position"));
        }
        Ok(Self {
            id,
            name,
            kind,
            group,
            position,
        })
    }
}

/// A category as the view reads it, with its level and its count (CAT-030, CAT-100).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct CategoryNode {
    pub category_id: CategoryId,
    pub name: String,
    pub kind: Kind,
    pub category_group_id: Option<CategoryId>,
    pub position: u32,
    pub level: u32,
    pub category_count: u32,
    /// The names of the category groups it is under, from the top of its kind, then its own
    /// (CAT-130).
    pub path: Vec<String>,
}

/// CAT-010, as ACC-020 keeps names: composed, without leading and trailing blanks, at most
/// 100 characters.
fn clean_name(raw: &str) -> Result<String, Refusal> {
    // Far past 100 characters once its blanks are gone, whatever their encoding: refused
    // before any work on it.
    if raw.trim_matches(char::is_whitespace).len() > NAME_MAX * 16 {
        return Err(Refusal::NameTooLong);
    }
    let raw: String = raw.nfc().collect();
    let name = raw.trim_matches(char::is_whitespace);
    if name.is_empty() {
        return Err(Refusal::NameEmpty);
    }
    if name.chars().count() > NAME_MAX {
        return Err(Refusal::NameTooLong);
    }
    Ok(name.to_owned())
}

/// CAT-010, as ACC-020 compares names: ignoring case; an accent still counts.
fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// CAT-010's key of a name as typed: composed and without its leading and trailing blanks,
/// as the tree keeps it, then compared ignoring case.
pub fn name_key_of(raw: &str) -> String {
    let composed: String = raw.nfc().collect();
    name_key(composed.trim_matches(char::is_whitespace))
}

/// Every category, under its two kinds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CategoryTree {
    categories: Vec<Category>,
}

impl CategoryTree {
    /// The tree as stored: every category group exists and no category is under itself, or
    /// the rules that walk up the tree would never end.
    pub fn restore(categories: Vec<Category>) -> Result<Self, Unrestorable> {
        for category in &categories {
            let mut steps = 0;
            let mut group = category.group.as_ref();
            while let Some(id) = group {
                steps += 1;
                let above = categories.iter().find(|c| &c.id == id);
                if above.is_none() || steps > categories.len() {
                    return Err(Unrestorable("category.category_group_id"));
                }
                group = above.and_then(|c| c.group.as_ref());
            }
        }
        Ok(Self { categories })
    }

    pub fn categories(&self) -> &[Category] {
        &self.categories
    }

    /// IMP-016: removes every category.
    pub fn empty(&mut self) -> Vec<Fact> {
        self.categories.clear();
        vec![Fact::BudgeoEmptied]
    }

    fn find(&self, id: &CategoryId) -> Result<&Category, CategoriesError> {
        self.categories
            .iter()
            .find(|c| &c.id == id)
            .ok_or(CategoriesError::NotFound)
    }

    /// CAT-030: 1 at the top, one more under each category group.
    fn level(&self, id: &CategoryId) -> u32 {
        let mut level = 1;
        let mut current = self.categories.iter().find(|c| &c.id == id);
        while let Some(group) = current.and_then(|c| c.group.as_ref()) {
            level += 1;
            current = self.categories.iter().find(|c| &c.id == group);
        }
        level
    }

    /// How many levels the categories `id` holds add below it (0 when it holds none).
    fn height(&self, id: &CategoryId) -> u32 {
        self.categories
            .iter()
            .filter(|c| c.group.as_ref() == Some(id))
            .map(|c| 1 + self.height(&c.id))
            .max()
            .unwrap_or(0)
    }

    /// Whether `id` is `ancestor` or a category it holds, at any depth.
    fn within(&self, id: &CategoryId, ancestor: &CategoryId) -> bool {
        let mut current = Some(id.clone());
        while let Some(at) = current {
            if &at == ancestor {
                return true;
            }
            current = self
                .categories
                .iter()
                .find(|c| c.id == at)
                .and_then(|c| c.group.clone());
        }
        false
    }

    /// The categories beside each other: at the top of `kind`, or under `group`.
    fn beside(&self, kind: Kind, group: Option<&CategoryId>) -> usize {
        self.categories
            .iter()
            .filter(|c| c.kind == kind && c.group.as_ref() == group)
            .count()
    }

    /// CAT-010: the name, cleaned, unless another category has it.
    fn admitted_name(
        &self,
        raw: &str,
        except: Option<&CategoryId>,
    ) -> Result<String, CategoriesError> {
        let name = clean_name(raw).map_err(CategoriesError::refused)?;
        let key = name_key(&name);
        let taken = self
            .categories
            .iter()
            .any(|c| Some(&c.id) != except && name_key(&c.name) == key);
        if taken {
            return Err(CategoriesError::refused(Refusal::NameTaken));
        }
        Ok(name)
    }

    /// The kind, group and level a category gets at `place` (CAT-020, CAT-030, CAT-120).
    fn destination(
        &self,
        place: &Place,
    ) -> Result<(Kind, Option<CategoryId>, u32), CategoriesError> {
        match place {
            Place::Top { kind } => Ok((*kind, None, 1)),
            Place::Under { category_id } => {
                let group = self.find(category_id)?;
                Ok((
                    group.kind,
                    Some(group.id.clone()),
                    self.level(category_id) + 1,
                ))
            }
        }
    }

    /// CAT-040.
    pub fn create(&mut self, raw: &str, place: &Place) -> Outcome<CategoryId> {
        let (kind, group, level) = self.destination(place)?;
        if level > DEEPEST {
            return Err(CategoriesError::TooDeep);
        }
        let name = self.admitted_name(raw, None)?;
        let id = CategoryId::new();
        let position = self.beside(kind, group.as_ref()) as u32 + 1;
        self.categories.push(Category {
            id: id.clone(),
            name,
            kind,
            group,
            position,
        });
        Ok((id, vec![Fact::CategoryCreated]))
    }

    /// CAT-050, CAT-110.
    pub fn rename(&mut self, id: &CategoryId, raw: &str) -> Outcome<()> {
        let current = self.find(id)?.name.clone();
        let name = self.admitted_name(raw, Some(id))?;
        if name == current {
            return Ok(((), vec![]));
        }
        if let Some(category) = self.categories.iter_mut().find(|c| &c.id == id) {
            category.name = name;
        }
        Ok(((), vec![Fact::CategoryRenamed]))
    }

    /// CAT-070, CAT-110.
    pub fn reorder(&mut self, id: &CategoryId, position: u32) -> Outcome<()> {
        let category = self.find(id)?.clone();
        let count = self.beside(category.kind, category.group.as_ref()) as u32;
        if position == 0 || position > count {
            return Err(CategoriesError::PositionOutOfRange);
        }
        if position == category.position {
            return Ok(((), vec![]));
        }
        for other in self.categories.iter_mut() {
            if other.kind != category.kind || other.group != category.group {
                continue;
            }
            if other.id == category.id {
                other.position = position;
            } else if position < category.position
                && other.position >= position
                && other.position < category.position
            {
                other.position += 1;
            } else if position > category.position
                && other.position > category.position
                && other.position <= position
            {
                other.position -= 1;
            }
        }
        Ok(((), vec![Fact::CategoriesReordered]))
    }

    /// The categories beside `category` after it close the gap it leaves (CAT-060).
    fn close_gap(&mut self, category: &Category) {
        for other in self.categories.iter_mut() {
            if other.id != category.id
                && other.kind == category.kind
                && other.group == category.group
                && other.position > category.position
            {
                other.position -= 1;
            }
        }
    }

    /// CAT-080, CAT-110.
    pub fn move_to(&mut self, id: &CategoryId, place: &Place) -> Outcome<()> {
        let category = self.find(id)?.clone();
        let (kind, group, level) = self.destination(place)?;
        if kind != category.kind {
            return Err(CategoriesError::OtherKind);
        }
        if let Some(group) = &group
            && self.within(group, id)
        {
            return Err(CategoriesError::InsideItself);
        }
        if group == category.group {
            return Ok(((), vec![]));
        }
        if level + self.height(id) > DEEPEST {
            return Err(CategoriesError::TooDeep);
        }
        let position = self.beside(kind, group.as_ref()) as u32 + 1;
        self.close_gap(&category);
        if let Some(moved) = self.categories.iter_mut().find(|c| &c.id == id) {
            moved.group = group;
            moved.position = position;
        }
        Ok(((), vec![Fact::CategoryMoved]))
    }

    /// CAT-090, given the number of transactions filed under the category. The payees whose
    /// default category it was are the use case `payee_categories`'s.
    pub fn delete(&mut self, id: &CategoryId, transaction_count: u32) -> Outcome<()> {
        let category = self.find(id)?.clone();
        let held = self.count(id);
        if held > 0 {
            return Err(CategoriesError::HoldsCategories {
                category_count: held,
            });
        }
        if transaction_count > 0 {
            return Err(CategoriesError::HasTransactions { transaction_count });
        }
        self.close_gap(&category);
        self.categories.retain(|c| &c.id != id);
        Ok(((), vec![Fact::CategoryDeleted]))
    }

    /// CAT-100: the categories directly under `id`.
    fn count(&self, id: &CategoryId) -> u32 {
        self.categories
            .iter()
            .filter(|c| c.group.as_ref() == Some(id))
            .count() as u32
    }

    /// The tree as the window reads it, in its order: the kind income, then expense; each
    /// category before those it holds, by position (CAT-140).
    pub fn nodes(&self) -> Vec<CategoryNode> {
        let mut nodes = Vec::with_capacity(self.categories.len());
        for kind in [Kind::Income, Kind::Expense] {
            self.push_nodes(kind, None, &[], &mut nodes);
        }
        nodes
    }

    /// Pushes the categories under `group` (the top of `kind` for none), each followed by
    /// those it holds; `above` is the path of `group`.
    fn push_nodes(
        &self,
        kind: Kind,
        group: Option<&CategoryId>,
        above: &[String],
        nodes: &mut Vec<CategoryNode>,
    ) {
        let mut children: Vec<&Category> = self
            .categories
            .iter()
            .filter(|c| c.kind == kind && c.group.as_ref() == group)
            .collect();
        children.sort_by_key(|c| c.position);
        for c in children {
            let mut path = above.to_vec();
            path.push(c.name.clone());
            nodes.push(CategoryNode {
                category_id: c.id.clone(),
                name: c.name.clone(),
                kind: c.kind,
                category_group_id: c.group.clone(),
                position: c.position,
                level: self.level(&c.id),
                category_count: self.count(&c.id),
                path: path.clone(),
            });
            self.push_nodes(kind, Some(&c.id), &path, nodes);
        }
    }
}

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;
