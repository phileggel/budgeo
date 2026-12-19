use super::*;

#[test]
fn test_imp010_report_gives_groups_and_accounts_across_pages() {
    let text = "  Dossier : X   Edition du 30/11/2026\r\n      Détail des soldes par classeur\r\n  En Euros\r\n     Non classé\r\n  Libellé     Solde réel\r\n  Compte  joint        1\u{a0}234,56\r\n  Total   1\u{a0}234,56\r\n\u{c}  Dossier : X  Edition du 30/11/2026\r\n     Epargne\r\n  Libellé   Solde réel\r\n  Livret A        -3,00\r\n  Total   -3,00\r\n";
    assert!(is_account_group_report(text));
    assert_eq!(
        read_account_group_report(text),
        Some(vec![
            ReportGroup {
                name: "Non classé".to_owned(),
                accounts: vec!["Compte  joint".to_owned()],
            },
            ReportGroup {
                name: "Epargne".to_owned(),
                accounts: vec!["Livret A".to_owned()],
            },
        ])
    );
}

/// A category report as the former software prints it, on two pages (invented names).
const CATEGORY_REPORT: &str = "  Dossier : X   Edition du 04/12/2026\r\n             Liste des rubriques\r\n  Libellé        Abrév.      Catégorie  Affect.\r\n  DÉPENSES                    Dépense    Oui\r\n       Maison                 Dépense    Oui\r\n            Loyer  du mois    Dépense    Oui\r\n                 Charges      Dépense    Oui\r\n            Énergie           Dépense    Oui\r\n                         Page 1\r\n\u{c}  Dossier : X   Edition du 04/12/2026\r\n  Libellé     Abrév.   Catégorie  Affect.\r\n  REVENUS                Recette    Oui\r\n       Salaire           Recette    Oui\r\n                         Page 2\r\n";

fn category(level: u32, name: &str, kind: Kind) -> ReportCategory {
    ReportCategory {
        level,
        name: name.to_owned(),
        kind,
    }
}

#[test]
fn test_imp150_category_report_gives_the_tree_in_its_order_across_pages() {
    assert!(is_category_report(CATEGORY_REPORT));
    assert!(!is_account_group_report(CATEGORY_REPORT));
    assert_eq!(
        read_category_report(CATEGORY_REPORT),
        Some(vec![
            category(1, "Maison", Kind::Expense),
            category(2, "Loyer", Kind::Expense),
            category(3, "Charges", Kind::Expense),
            category(2, "Énergie", Kind::Expense),
            category(1, "Salaire", Kind::Income),
        ])
    );
}

#[test]
fn test_imp020_category_report_with_a_line_it_cannot_read_is_refused() {
    let no_kind = CATEGORY_REPORT.replace("Énergie           Dépense", "Énergie           ???????");
    assert_eq!(read_category_report(&no_kind), None);
    let no_heading = "             Liste des rubriques\r\n  DÉPENSES   Dépense\r\n";
    assert_eq!(read_category_report(no_heading), None);
    let skips_a_level = "  Libellé   Catégorie\r\n  DÉPENSES   Dépense\r\n            Loyer   Dépense\r\n       Maison   Dépense\r\n                 Charges   Dépense\r\n";
    assert_eq!(read_category_report(skips_a_level), None);
}

#[test]
fn test_imp020_account_group_report_with_no_column_headings_is_refused() {
    let text = "  Dossier : X\r\n      Détail des soldes par classeur\r\n  En Euros\r\n";
    assert!(is_account_group_report(text));
    assert_eq!(read_account_group_report(text), None);
}

/// The levels and the names of a report whose expenses are `lines`, each indented by its level.
fn read_expenses(lines: &[(usize, &str)]) -> Option<Vec<(u32, String)>> {
    let mut text = String::from("  Libellé        Catégorie\r\n  DÉPENSES       Dépense\r\n");
    for (level, name) in lines {
        let indent = " ".repeat(2 + 5 * level);
        text.push_str(&format!("{indent}{name:<30}  Dépense    Oui\r\n"));
    }
    let categories = read_category_report(&text)?.into_iter();
    Some(categories.map(|c| (c.level, c.name)).collect())
}

fn expected_levels(expected: &[(u32, &str)]) -> Option<Vec<(u32, String)>> {
    let expected = expected.iter();
    Some(
        expected
            .map(|(level, name)| (*level, (*name).to_owned()))
            .collect(),
    )
}

#[test]
fn test_imp155_a_category_with_no_name_takes_the_one_above_and_the_first_number_free() {
    let read = read_expenses(&[(1, "Maison"), (1, ""), (1, ""), (1, "MAISON_01")]);
    let expected = [
        (1, "Maison"),
        (2, "Maison_02"),
        (2, "Maison_03"),
        (1, "MAISON_01"),
    ];
    assert_eq!(read, expected_levels(&expected));
}

#[test]
fn test_imp155_a_generated_name_is_cut_to_the_longest_a_category_takes() {
    let long = "é".repeat(100);
    let read = read_expenses(&[(1, &long), (1, "")]);
    let cut = format!("{}_01", "é".repeat(97));
    assert_eq!(read, expected_levels(&[(1, &long), (2, &cut)]));
}

#[test]
fn test_imp157_a_category_with_no_name_goes_under_the_kind_or_beside_the_deepest() {
    let read = read_expenses(&[
        (1, ""),
        (1, "Un"),
        (2, "Deux"),
        (3, "Trois"),
        (4, "Quatre"),
        (1, ""),
    ]);
    let expected = [
        (1, "DÉPENSES_01"),
        (1, "Un"),
        (2, "Deux"),
        (3, "Trois"),
        (4, "Quatre"),
        (4, "Quatre_01"),
    ];
    assert_eq!(read, expected_levels(&expected));
}

#[test]
fn test_imp157_a_category_one_level_past_the_one_with_no_name_is_under_it() {
    // Elsewhere, a category of level 2 gives the report its indentation.
    let read = read_expenses(&[
        (1, "Loisirs"),
        (2, "Sorties"),
        (1, "Maison"),
        (1, ""),
        (3, "Charges"),
    ]);
    let expected = [
        (1, "Loisirs"),
        (2, "Sorties"),
        (1, "Maison"),
        (2, "Maison_01"),
        (3, "Charges"),
    ];
    assert_eq!(read, expected_levels(&expected));
}

#[test]
fn test_imp020_a_report_that_starts_with_no_name_is_refused() {
    let text = "  Libellé   Catégorie\r\n            Dépense   Oui\r\n";
    assert_eq!(read_category_report(text), None);
}

#[test]
fn test_imp157_a_category_with_no_name_below_level_4_stays_under_the_one_above() {
    // IMP-160 then refuses both, and the one after them, for their level.
    let deep = [
        (1, "Un"),
        (2, "Deux"),
        (3, "Trois"),
        (4, "Quatre"),
        (5, "Cinq"),
    ];
    let read = read_expenses(&[&deep[..], &[(1, ""), (6, "Six")]].concat());
    let levels: Option<Vec<u32>> = read.map(|read| read.iter().map(|(level, _)| *level).collect());
    assert_eq!(levels, Some(vec![1, 2, 3, 4, 5, 6, 6]));
}

#[test]
fn test_imp157_a_category_with_no_name_is_of_the_kind_above_whatever_its_own_word() {
    let text = "  Libellé   Catégorie\r\n  DÉPENSES   Dépense\r\n             Recette\r\n     Maison   Dépense\r\n";
    let expected = [
        category(1, "DÉPENSES_01", Kind::Expense),
        category(1, "Maison", Kind::Expense),
    ];
    assert_eq!(read_category_report(text), Some(expected.to_vec()));
}
