use super::*;

#[test]
fn test_imp020_payee_export_is_known_by_its_columns() {
    assert!(is_payee_export(
        "Code;Lib;Abrev;Rub;Rmq\r\n1;Boulangerie;;12;\r\n"
    ));
    assert!(!is_payee_export("Nom;Adresse\r\n"));
    assert!(!is_payee_export(""));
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
