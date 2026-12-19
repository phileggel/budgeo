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
            becomes: Becomes::default(),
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
