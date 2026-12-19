use super::*;

fn top(kind: Kind) -> Place {
    Place::Top { kind }
}

fn under(id: &CategoryId) -> Place {
    Place::Under {
        category_id: id.clone(),
    }
}

/// A tree with Alimentation (Courses, Restaurants) and Logement under expenses, Salaires
/// under income. Invented names.
fn tree() -> (CategoryTree, [CategoryId; 5]) {
    let mut tree = CategoryTree::default();
    let food = tree.create("Alimentation", &top(Kind::Expense)).unwrap().0;
    let groceries = tree.create("Courses", &under(&food)).unwrap().0;
    let restaurants = tree.create("Restaurants", &under(&food)).unwrap().0;
    let housing = tree.create("Logement", &top(Kind::Expense)).unwrap().0;
    let wages = tree.create("Salaires", &top(Kind::Income)).unwrap().0;
    (tree, [food, groceries, restaurants, housing, wages])
}

fn get<'a>(tree: &'a CategoryTree, id: &CategoryId) -> &'a Category {
    tree.categories().iter().find(|c| &c.id == id).unwrap()
}

#[test]
fn test_cat010_name_is_kept_without_its_blanks_and_refused_when_empty_too_long_or_taken() {
    let (mut tree, [food, ..]) = tree();
    let (id, _) = tree.create("  Loisirs ", &top(Kind::Expense)).unwrap();
    assert_eq!(get(&tree, &id).name, "Loisirs");
    let refused = |r| CategoriesError::refused(r);
    assert_eq!(
        tree.create("   ", &top(Kind::Expense)),
        Err(refused(Refusal::NameEmpty))
    );
    assert_eq!(
        tree.create(&"x".repeat(101), &top(Kind::Expense)),
        Err(refused(Refusal::NameTooLong))
    );
    // Of either kind, ignoring case.
    assert_eq!(
        tree.create("salaires", &under(&food)),
        Err(refused(Refusal::NameTaken))
    );
}

#[test]
fn test_cat020_category_under_a_group_takes_its_kind() {
    let (tree, [_, groceries, ..]) = tree();
    assert_eq!(get(&tree, &groceries).kind, Kind::Expense);
}

#[test]
fn test_cat030_cat040_creation_below_level_four_is_refused() {
    let (mut tree, [_, groceries, ..]) = tree();
    let third = tree.create("Bio", &under(&groceries)).unwrap().0;
    let fourth = tree.create("Marché", &under(&third)).unwrap().0;
    let nodes = tree.nodes();
    let node = nodes
        .iter()
        .find(|n| n.category_id == fourth)
        .expect("created");
    assert_eq!(node.level, 4);
    assert_eq!(
        tree.create("Trop bas", &under(&fourth)),
        Err(CategoriesError::TooDeep)
    );
}

#[test]
fn test_cat040_new_category_comes_after_those_already_there() {
    let (mut tree, [food, ..]) = tree();
    let (id, facts) = tree.create("Cantine", &under(&food)).unwrap();
    assert_eq!(get(&tree, &id).position, 3);
    assert_eq!(facts, vec![Fact::CategoryCreated]);
}

#[test]
fn test_cat050_cat110_rename_records_a_fact_unless_the_name_is_the_same() {
    let (mut tree, [food, ..]) = tree();
    let (_, same) = tree.rename(&food, "Alimentation").expect("admitted");
    assert_eq!(same, vec![]);
    let (_, renamed) = tree.rename(&food, "Nourriture").expect("admitted");
    assert_eq!(renamed, vec![Fact::CategoryRenamed]);
    assert_eq!(get(&tree, &food).name, "Nourriture");
}

#[test]
fn test_cat060_cat070_reorder_keeps_positions_without_gap() {
    let (mut tree, [food, _, _, housing, _]) = tree();
    let (_, facts) = tree.reorder(&housing, 1).unwrap();
    assert_eq!(facts, vec![Fact::CategoriesReordered]);
    assert_eq!(get(&tree, &housing).position, 1);
    assert_eq!(get(&tree, &food).position, 2);
    assert_eq!(
        tree.reorder(&housing, 3),
        Err(CategoriesError::PositionOutOfRange)
    );
    let (_, again) = tree.reorder(&housing, 1).expect("admitted");
    assert_eq!(again, vec![]);
}

#[test]
fn test_cat080_move_takes_what_it_holds_and_closes_the_gap() {
    let (mut tree, [food, groceries, restaurants, housing, _]) = tree();
    let (_, facts) = tree.move_to(&groceries, &under(&housing)).unwrap();
    assert_eq!(facts, vec![Fact::CategoryMoved]);
    assert_eq!(get(&tree, &groceries).group, Some(housing.clone()));
    assert_eq!(get(&tree, &restaurants).position, 1);
    // A category group moved takes what it holds with it.
    tree.move_to(&food, &under(&housing)).unwrap();
    assert_eq!(get(&tree, &restaurants).group, Some(food.clone()));
}

#[test]
fn test_cat080_move_to_other_kind_inside_itself_or_too_deep_is_refused() {
    let (mut tree, [food, groceries, _, housing, wages]) = tree();
    assert_eq!(
        tree.move_to(&food, &under(&wages)),
        Err(CategoriesError::OtherKind)
    );
    assert_eq!(
        tree.move_to(&food, &top(Kind::Income)),
        Err(CategoriesError::OtherKind)
    );
    assert_eq!(
        tree.move_to(&food, &under(&groceries)),
        Err(CategoriesError::InsideItself)
    );
    assert_eq!(
        tree.move_to(&food, &under(&food)),
        Err(CategoriesError::InsideItself)
    );
    let a = tree.create("A", &under(&housing)).unwrap().0;
    let b = tree.create("B", &under(&a)).unwrap().0;
    tree.create("C", &under(&b)).unwrap();
    // Alimentation holds one level; under C (level 4) it would end at level 5.
    let c = tree
        .categories()
        .iter()
        .find(|x| x.name == "C")
        .unwrap()
        .id
        .clone();
    assert_eq!(
        tree.move_to(&food, &under(&c)),
        Err(CategoriesError::TooDeep)
    );
}

#[test]
fn test_cat110_move_where_it_already_is_changes_nothing() {
    let (mut tree, [food, groceries, ..]) = tree();
    let before = tree.clone();
    let (_, facts) = tree.move_to(&groceries, &under(&food)).expect("admitted");
    assert_eq!(facts, vec![]);
    assert_eq!(tree, before);
}

#[test]
fn test_cat090_cat100_delete_is_refused_while_it_holds_categories() {
    let (mut tree, [food, groceries, restaurants, ..]) = tree();
    assert_eq!(
        tree.delete(&food, 0),
        Err(CategoriesError::HoldsCategories { category_count: 2 })
    );
    let (_, deleted) = tree.delete(&groceries, 0).expect("admitted");
    assert_eq!(deleted, vec![Fact::CategoryDeleted]);
    assert_eq!(get(&tree, &restaurants).position, 1);
}

#[test]
fn test_cat090_delete_is_refused_while_transactions_are_filed_under_it() {
    let (mut tree, [_, groceries, ..]) = tree();
    let before = tree.clone();
    assert_eq!(
        tree.delete(&groceries, 2),
        Err(CategoriesError::HasTransactions {
            transaction_count: 2
        })
    );
    assert_eq!(tree, before);
}

#[test]
fn test_cat120_unknown_category_is_refused() {
    let (mut tree, _) = tree();
    let unknown = CategoryId::new();
    assert_eq!(tree.rename(&unknown, "X"), Err(CategoriesError::NotFound));
    assert_eq!(
        tree.create("X", &under(&unknown)),
        Err(CategoriesError::NotFound)
    );
    assert_eq!(tree.delete(&unknown, 0), Err(CategoriesError::NotFound));
}

#[test]
fn test_categories_stored_in_a_loop_cannot_be_restored() {
    let a = CategoryId::new();
    let b = CategoryId::new();
    let looped = vec![
        Category::restore(a.clone(), "A".into(), Kind::Expense, Some(b.clone()), 1).unwrap(),
        Category::restore(b.clone(), "B".into(), Kind::Expense, Some(a.clone()), 1).unwrap(),
    ];
    assert!(CategoryTree::restore(looped).is_err());
}

#[test]
fn test_place_with_an_unknown_field_is_rejected_by_the_boundary() {
    let read = serde_json::from_str::<Place>(r#"{"at":"top","kind":"income","colour":"vert"}"#);
    assert!(read.is_err());
    let read = serde_json::from_str::<Place>(r#"{"at":"top","kind":"income"}"#);
    assert_eq!(read.ok(), Some(top(Kind::Income)));
}

#[test]
fn test_cat130_cat140_nodes_come_in_tree_order_each_with_its_path() {
    let (mut tree, [_, groceries, restaurants, ..]) = tree();
    tree.create("Bio", &under(&groceries)).unwrap();
    tree.reorder(&restaurants, 1).unwrap();
    let nodes: Vec<(String, Vec<String>)> =
        tree.nodes().into_iter().map(|n| (n.name, n.path)).collect();
    assert_eq!(nodes.len(), tree.categories().len());
    let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(
        nodes,
        vec![
            ("Salaires".to_owned(), path(&["Salaires"])),
            ("Alimentation".to_owned(), path(&["Alimentation"])),
            (
                "Restaurants".to_owned(),
                path(&["Alimentation", "Restaurants"])
            ),
            ("Courses".to_owned(), path(&["Alimentation", "Courses"])),
            ("Bio".to_owned(), path(&["Alimentation", "Courses", "Bio"])),
            ("Logement".to_owned(), path(&["Logement"])),
        ]
    );
}

#[test]
fn test_imp016_emptying_removes_every_category() {
    let (mut tree, _) = tree();
    assert_eq!(tree.empty(), [Fact::BudgeoEmptied]);
    assert_eq!(tree, CategoryTree::default());
}
