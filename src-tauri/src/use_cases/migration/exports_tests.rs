use super::*;

#[test]
fn test_imp040_export_gives_its_account_name_and_earliest_date() {
    let text = "<EXTRAIT><OPERATIONS><COMPTE><LIBELLE>Joint & co</LIBELLE></COMPTE>\
        <DATES><OPERATION>14/03/2019</OPERATION></DATES></OPERATIONS>\
        <OPERATIONS><COMPTE><LIBELLE>Joint & co</LIBELLE></COMPTE>\
        <DATES><OPERATION>02/01/2015</OPERATION></DATES></OPERATIONS></EXTRAIT>";
    assert_eq!(
        read_account_export("fichier", text),
        Ok(AccountExport {
            name: "Joint & co".to_owned(),
            earliest: Date::new(2015, 1, 2).ok(),
            transactions: vec![
                ExportTransaction {
                    line: 1,
                    date: Date::new(2019, 3, 14).ok(),
                    ..ExportTransaction::default()
                },
                ExportTransaction {
                    line: 1,
                    date: Date::new(2015, 1, 2).ok(),
                    ..ExportTransaction::default()
                },
            ],
        })
    );
}

#[test]
fn test_imp040_empty_export_is_named_by_its_file() {
    assert_eq!(
        read_account_export("Compte titres", " \n"),
        Ok(AccountExport {
            name: "Compte titres".to_owned(),
            ..AccountExport::default()
        })
    );
}

#[test]
fn test_imp030_broken_export_gives_its_line() {
    let refused = read_account_export("x", "<EXTRAIT>\n<A>\n</B></EXTRAIT>");
    assert_eq!(refused, Err(ExportRefusal::Unreadable { line: 3 }));
}

#[test]
fn test_imp030_other_xml_is_not_an_account_export() {
    for text in [
        "<CARNET/>",
        "\0\0\0",
        "relevé",
        "<?xml version=\"1.0\"?><!-- x -->",
    ] {
        let refused = read_account_export("x", text);
        assert_eq!(refused, Err(ExportRefusal::NotAnAccountExport), "{text}");
    }
}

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

#[test]
fn test_imp020_payee_export_is_known_by_its_columns() {
    assert!(is_payee_export(
        "Code;Lib;Abrev;Rub;Rmq\r\n1;Boulangerie;;12;\r\n"
    ));
    assert!(!is_payee_export("Nom;Adresse\r\n"));
    assert!(!is_payee_export(""));
}

#[test]
fn test_imp190_export_keeps_the_transactions_with_a_payee_and_one_category() {
    let operation = |payee: &str, categories: &[&str]| {
        let lines: String = categories
            .iter()
            .map(|c| {
                format!(
                    "<LIGNEVENTILATION><RUBRIQUE>{c}</RUBRIQUE>\
                     <MONTANTS><DEVISEDOSSIER>1</DEVISEDOSSIER></MONTANTS></LIGNEVENTILATION>"
                )
            })
            .collect();
        format!(
            "<OPERATIONS><COMPTE><LIBELLE>Courant</LIBELLE></COMPTE><TIERS>{payee}</TIERS>\
             <MONTANTS><DEVISEDOSSIER>1</DEVISEDOSSIER></MONTANTS>\
             <VENTILATION>{lines}</VENTILATION></OPERATIONS>"
        )
    };
    let text = format!(
        "<EXTRAIT>{}{}{}{}</EXTRAIT>",
        operation("Durand & Fils", &["Loyer"]),
        operation("Boulangerie", &["Courses", "Loisirs"]),
        operation("", &["Courses"]),
        operation("Boulangerie", &[]),
    );
    let export = read_account_export("x", &text).unwrap();
    assert_eq!(
        export.filed().collect::<Vec<_>>(),
        [FiledTransaction {
            payee: "Durand & Fils".to_owned(),
            category: "Loyer".to_owned(),
        }]
    );
}

/// One transaction of an account export, as the former software writes it (invented).
const OPERATION: &str = "<EXTRAIT>\n<OPERATIONS>\n<COMPTE><LIBELLE>Courant</LIBELLE></COMPTE>\n\
    <DATES><OPERATION>07/03/2026</OPERATION><VALEUR>09/03/2026</VALEUR></DATES>\n\
    <RAPPROCHEMENT><POINTAGE>1</POINTAGE><RAPPROCHEMENT>0</RAPPROCHEMENT></RAPPROCHEMENT>\n\
    <TYPE>N</TYPE><ETAT>E</ETAT><DEVISE>FRF</DEVISE><SENS>D</SENS>\n\
    <MONTANTS><DEVISEOPERATION>100</DEVISEOPERATION><DEVISEDOSSIER>15,2449</DEVISEDOSSIER></MONTANTS>\n\
    <MODEPAIEMENT>Chèque</MODEPAIEMENT><NUMEROCHEQUE>0004512</NUMEROCHEQUE>\n\
    <TIERS>Pharmacie du Saule</TIERS><NATURE>Loyer de mars</NATURE>\n\
    <VENTILATION><LIGNEVENTILATION><RUBRIQUE>Médicaments</RUBRIQUE><SENS>D</SENS>\n\
    <MONTANTS><DEVISEOPERATION>100</DEVISEOPERATION><DEVISEDOSSIER>15,2449</DEVISEDOSSIER></MONTANTS>\n\
    <NATURE>Reçu 04</NATURE></LIGNEVENTILATION></VENTILATION>\n\
    </OPERATIONS>\n</EXTRAIT>";

#[test]
fn test_imp210_export_gives_every_value_of_a_transaction() {
    let export = read_account_export("x", OPERATION).unwrap();
    assert_eq!(
        export.transactions,
        [ExportTransaction {
            line: 2,
            date: Date::new(2026, 3, 7).ok(),
            value_date: Date::new(2026, 3, 9).ok(),
            payee: Some("Pharmacie du Saule".to_owned()),
            payment_method: Some("Chèque".to_owned()),
            // IMP-230: the euro value, not the 100 francs; negative, the money went out.
            amount: Some(-1_524_490),
            checked: true,
            reconciled: false,
            cheque_number: Some("0004512".to_owned()),
            note: Some("Loyer de mars".to_owned()),
            parts: vec![ExportPart {
                category: Some("Médicaments".to_owned()),
                amount: Some(-1_524_490),
                note: Some("Reçu 04".to_owned()),
            }],
            between_accounts: false,
        }]
    );
    let moved =
        read_account_export("x", &OPERATION.replace("<TYPE>N</TYPE>", "<TYPE>V</TYPE>")).unwrap();
    assert!(moved.transactions[0].between_accounts);
}

#[test]
fn test_trx100_trx245_export_keeps_a_note_as_given_and_a_blank_one_as_none() {
    let spaced = OPERATION
        .replace(
            "<NATURE>Loyer de mars</NATURE>",
            "<NATURE>  Loyer de mars </NATURE>",
        )
        .replace("<NATURE>Reçu 04</NATURE>", "<NATURE>   </NATURE>");
    let export = read_account_export("x", &spaced).unwrap();
    let transaction = &export.transactions[0];
    assert_eq!(transaction.note.as_deref(), Some("  Loyer de mars "));
    assert_eq!(transaction.parts[0].note, None);
    // The other values are read without their blanks.
    assert_eq!(transaction.payee.as_deref(), Some("Pharmacie du Saule"));
}

#[test]
fn test_imp230_amount_is_the_euro_value_as_given_with_up_to_five_decimals() {
    assert_eq!(units_of("15,24490"), Some(1_524_490));
    assert_eq!(units_of("15,2449"), Some(1_524_490));
    assert_eq!(units_of("500"), Some(50_000_000));
    assert_eq!(units_of("0,00001"), Some(1));
    assert_eq!(units_of("-3,5"), Some(-350_000));
    // IMP-300: more than five decimals, or no number.
    assert_eq!(units_of("15,244902"), None);
    assert_eq!(units_of(""), None);
    assert_eq!(units_of("douze"), None);
    assert_eq!(units_of("99999999999999999999"), None);
    // IMP-300: past the largest size of an amount.
    assert_eq!(units_of("90071992547,40991"), Some((1 << 53) - 1));
    assert_eq!(units_of("90071992547,40992"), None);
}

#[test]
fn test_imp230_amount_is_positive_when_the_money_came_in() {
    let came_in = OPERATION.replacen("<SENS>D</SENS>", "<SENS>C</SENS>", 1);
    let export = read_account_export("x", &came_in).unwrap();
    assert_eq!(export.transactions[0].amount, Some(1_524_490));
    // Its part keeps its own direction.
    assert_eq!(export.transactions[0].parts[0].amount, Some(-1_524_490));
}

#[test]
fn test_imp300_transaction_with_no_date_or_no_readable_amount_gives_none() {
    let undated = OPERATION.replace("<OPERATION>07/03/2026</OPERATION>", "");
    assert_eq!(
        read_account_export("x", &undated).unwrap().transactions[0].date,
        None
    );
    let six = OPERATION.replacen("15,2449<", "15,244902<", 1);
    assert_eq!(
        read_account_export("x", &six).unwrap().transactions[0].amount,
        None
    );
}

#[test]
fn test_imp170_payee_export_gives_name_note_and_code_in_its_order() {
    let text = "\"Code\";\"Lib\";\"Rub\";\"Rmq\"\r\n\"1\";\"Durand; Fils\";\"12\";\"Livre le \"\"mardi\"\"\r\nà midi\"\r\n\"2\";\"Boulangerie\";\"\";\"\"\r\n";
    assert!(is_payee_export(text));
    assert_eq!(
        read_payee_export(text),
        Some(vec![
            ExportPayee {
                name: "Durand; Fils".to_owned(),
                note: Some("Livre le \"mardi\"\r\nà midi".to_owned()),
                code: Some("12".to_owned()),
                line: 2,
            },
            // IMP-135: the line where its row starts, after a note of two lines.
            ExportPayee {
                name: "Boulangerie".to_owned(),
                note: None,
                code: None,
                line: 4,
            },
        ])
    );
}

#[test]
fn test_imp170_payee_export_without_notes_and_a_last_row_without_its_line_break() {
    assert_eq!(
        read_payee_export("Code;Lib;Rub\r\n1;Boulangerie;\"\""),
        Some(vec![ExportPayee {
            name: "Boulangerie".to_owned(),
            note: None,
            code: None,
            line: 2,
        }])
    );
    assert_eq!(csv_rows("\"\""), Some(vec![(1, vec![String::new()])]));
    // IMP-135: a blank row still counts as a line.
    assert_eq!(
        read_payee_export("Code;Lib;Rub\r\n\r\n1;Boulangerie;\r\n").map(|p| p[0].line),
        Some(3)
    );
}

#[test]
fn test_imp020_payee_export_with_a_row_it_cannot_read_is_refused() {
    assert_eq!(read_payee_export("Code;Lib;Rub;Rmq\r\n1;A;2\r\n"), None);
    assert_eq!(read_payee_export("Code;Lib;Rub;Rmq\r\n1;\"A;2;\r\n"), None);
}

#[test]
fn test_decode_reads_windows_1252() {
    assert_eq!(decode(&[0x80, b' ', 0xe9]), "€ é");
}
