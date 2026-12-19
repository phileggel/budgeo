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

#[test]
fn test_imp150_category_report_gives_the_tree_in_its_order_across_pages() {
    assert!(is_category_report(CATEGORY_REPORT));
    assert!(!is_account_group_report(CATEGORY_REPORT));
    // IMP-135: each category's line in the report, counted from 1 across its pages.
    let category = |level, name: &str, kind, line| ReportCategory {
        level,
        name: name.to_owned(),
        kind,
        line,
    };
    assert_eq!(
        read_category_report(CATEGORY_REPORT),
        Some(vec![
            category(1, "Maison", Kind::Expense, 5),
            category(2, "Loyer", Kind::Expense, 6),
            category(3, "Charges", Kind::Expense, 7),
            category(2, "Énergie", Kind::Expense, 8),
            category(1, "Salaire", Kind::Income, 13),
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
