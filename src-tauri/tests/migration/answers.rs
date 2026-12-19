//! The owner's answers (IMP-285, IMP-315 to IMP-395; the scenarios IMV-S8 to IMV-S24), from the
//! preview to the stored result. Invented data only.

use budgeo_lib::context::accounts::domain::{AccountOverview, Amount};
use budgeo_lib::context::accounts::error::Refusal;
use budgeo_lib::use_cases::account_balances::set_valuation;
use budgeo_lib::use_cases::migration::answers::{
    MatchAnswer, MigrationAnswers, NewAccountRefusal, NewInvestment, WordingAnswer, WordingBecomes,
};
use budgeo_lib::use_cases::migration::preview::preview_answers;

use super::*;

const EURO: i64 = 100_000;

fn listed(wording: &str, account: &str) -> WordingAnswer {
    WordingAnswer {
        wording: wording.to_owned(),
        becomes: WordingBecomes::ListedAccount {
            account_name: account.to_owned(),
        },
    }
}

fn new(wording: &str, new_account: u32) -> WordingAnswer {
    WordingAnswer {
        wording: wording.to_owned(),
        becomes: WordingBecomes::NewAccount { new_account },
    }
}

fn plain(wording: &str, outgoing: Option<&str>, incoming: Option<&str>) -> WordingAnswer {
    WordingAnswer {
        wording: wording.to_owned(),
        becomes: WordingBecomes::Plain {
            outgoing_category: outgoing.map(str::to_owned),
            incoming_category: incoming.map(str::to_owned),
        },
    }
}

fn investment(name: &str, group: &str) -> NewInvestment {
    NewInvestment {
        name: name.to_owned(),
        account_group: group.to_owned(),
    }
}

/// A move on another day than `moved`'s.
fn on<'a>(date: &'a str, op: Op<'a>) -> Op<'a> {
    Op { date, ..op }
}

/// The report lists these accounts too, under "Placements", with no export in the folder.
fn listing(dir: &TempDir, accounts: &[&str], with_no_export: &[&str]) {
    let report = report(&[("Banques", accounts), ("Placements", with_no_export)]);
    write(dir.path(), "classeurs.txt", &report);
}

impl Core {
    /// The preview of the folder with these answers.
    async fn asked(
        &self,
        dir: &TempDir,
        answers: &MigrationAnswers,
    ) -> Result<MigrationPreview, MigrationError> {
        let (_, read) =
            preview_migration(self.domains(), dir.path(), Language::Fr, today(), |_| {}).await?;
        preview_answers(self.domains(), &read, answers, Language::Fr, today()).await
    }

    /// The migration of the folder with these answers, as its preview says it (IMP-018).
    async fn answered(&self, dir: &TempDir, answers: &MigrationAnswers) -> MigrationResult {
        let preview = self.asked(dir, answers).await.unwrap();
        let (_, read) =
            preview_migration(self.domains(), dir.path(), Language::Fr, today(), |_| {})
                .await
                .unwrap();
        let result = migrate_former_software(
            self.domains(),
            MigrationRequest {
                folder: dir.path(),
                previewed: Some(&read),
                answers,
                erase: false,
            },
            Language::Fr,
            today(),
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(result, preview.result);
        result
    }

    pub(super) async fn account(&self, name: &str) -> (String, AccountOverview) {
        let overview = self.accounts.accounts(&Default::default()).await.unwrap();
        overview
            .account_groups
            .into_iter()
            .flat_map(|g| g.accounts.into_iter().map(move |a| (g.name.clone(), a)))
            .find(|(_, a)| a.name == name)
            .unwrap()
    }

    /// Each transaction of an account: its amount in euros, and its lines' categories.
    async fn filed(&self, account: &str) -> Vec<(i64, Vec<Option<String>>)> {
        let read = self.transactions_of(account).await.into_iter();
        read.map(|t| {
            let categories = t.lines.into_iter().map(|(category, _, _)| category);
            (t.amount / EURO, categories.collect())
        })
        .collect()
    }
}

#[tokio::test]
async fn test_imv_s8_imp350_imp360_a_suggestion_accepted_makes_an_investment() {
    let core = started().await;
    let paid_in = |date, method| Op {
        date,
        method,
        ..moved("D", "200,00", "TRANSFER PEA")
    };
    let dir = moves_folder(&[(
        "Courant",
        &[
            paid_in("05/02/2026", "Virement"),
            paid_in("05/01/2026", "Troc"),
            on("06/02/2026", moved("C", "50,00", "transfer pea")),
        ],
    )]);
    listing(&dir, &["Courant"], &["PEA", "Retraite"]);
    let asked = core
        .asked(&dir, &MigrationAnswers::default())
        .await
        .unwrap();
    assert_eq!(asked.listed_accounts, ["PEA", "Retraite"]);
    let [wording] = asked.wordings.as_slice() else {
        panic!("one wording: {:?}", asked.wordings);
    };
    assert_eq!(wording.suggestion.as_deref(), Some("PEA"));
    assert_eq!(
        (wording.outgoing.0, wording.incoming.0),
        (-400 * EURO, 50 * EURO)
    );
    // Not accepted, it changes nothing: PEA is an account like any other.
    assert!(asked.result.investments.is_empty());

    let answers = MigrationAnswers {
        wordings: vec![listed("TRANSFER PEA", "PEA")],
        ..MigrationAnswers::default()
    };
    let result = core.answered(&dir, &answers).await;
    assert_eq!(result.investments, ["PEA"]);
    assert_eq!((result.transfers_created, result.moves_left_plain), (3, 0));
    assert_eq!(result.transactions_created, 6);
    // No category of IMP-285: every line is in a transfer.
    assert_eq!(result.categories_created, 0);
    let (group, pea) = core.account("PEA").await;
    assert_eq!(group, "Placements");
    assert_eq!(pea.account_type, AccountType::Investment);
    assert_eq!(pea.account_state, AccountState::Open);
    assert_eq!(pea.opening_date, Date::constant(2026, 1, 5));
    assert_eq!(pea.valuation, None);
    // ACC-165: it holds transfers alone.
    let transfers = core.transfers_of("PEA").await;
    assert!(transfers.iter().all(Option::is_some));
    let mut other_sides = core.transactions_of("PEA").await;
    other_sides.sort_by_key(|t| t.date[3..].to_owned());
    assert_eq!(
        other_sides[0],
        Read {
            date: "05/01/2026".to_owned(),
            method: some("Troc"),
            amount: 200 * EURO,
            lines: vec![(None, 200 * EURO, None)],
            ..Read::default()
        }
    );
    let (_, other) = core.account("Retraite").await;
    assert_ne!(other.account_type, AccountType::Investment);
}

#[tokio::test]
async fn test_imv_s9_imp360_two_wordings_share_one_new_account() {
    let core = started().await;
    let dir = moves_folder(&[(
        "Courant",
        &[
            moved("D", "100,00", "PENSION PLAN"),
            on("01/02/2026", moved("D", "30,00", "PENSION BONUS")),
        ],
    )]);
    let answers = MigrationAnswers {
        wordings: vec![new("PENSION PLAN", 1), new("pension bonus", 1)],
        // The first is attached to no wording: it is not created, whatever its name.
        new_accounts: vec![
            investment("", "Nowhere"),
            investment("Pension", "Épargne long terme"),
        ],
        ..MigrationAnswers::default()
    };
    let result = core.answered(&dir, &answers).await;
    assert_eq!(result.investments, ["Pension"]);
    assert_eq!(result.accounts_created, 2);
    assert_eq!(result.account_groups, 2);
    let (group, pension) = core.account("Pension").await;
    assert_eq!(group, "Épargne long terme");
    assert_eq!(pension.opening_date, Date::constant(2026, 2, 1));
    assert_eq!(core.transfers_of("Pension").await.len(), 2);
}

#[tokio::test]
async fn test_imv_s10_imp370_a_wording_is_filed_by_direction() {
    let core = started().await;
    let dir = moves_folder(&[(
        "Courant",
        &[
            moved("D", "20,00", "FRIENDS"),
            moved("C", "15,00", "FRIENDS"),
        ],
    )]);
    let categories = category_report(&[(1, "Loisirs", "Dépense"), (2, "Sorties", "Dépense")]);
    write(dir.path(), "Liste des rubriques.txt", &categories);
    let answers = MigrationAnswers {
        wordings: vec![plain("FRIENDS", Some("Sorties"), None)],
        ..MigrationAnswers::default()
    };
    let result = core.answered(&dir, &answers).await;
    assert_eq!((result.transfers_created, result.moves_left_plain), (0, 2));
    assert_eq!(
        core.filed("Courant").await,
        [
            (-20, vec![some("Sorties")]),
            (15, vec![some("Autres revenus")])
        ]
    );
    let preview = core
        .asked(&dir, &answers)
        .await
        .expect("planned as if Budgeo were emptied");
    let paths: Vec<_> = preview.categories.into_iter().map(|c| c.path).collect();
    assert!(paths.contains(&vec!["Loisirs".to_owned(), "Sorties".to_owned()]));
    assert_eq!(
        (preview.other_expenses, preview.other_income),
        ("Autres dépenses".to_owned(), "Autres revenus".to_owned())
    );
}

#[tokio::test]
async fn test_imv_s11_imp285_a_move_without_an_answer_is_filed_under_the_default() {
    let core = started().await;
    let dir = moves_folder(&[(
        "Courant",
        &[moved("D", "100,00", "A"), moved("C", "40,00", "B")],
    )]);
    let result = core.answered(&dir, &MigrationAnswers::default()).await;
    assert_eq!((result.moves_left_plain, result.categories_created), (2, 2));
    assert_eq!(
        core.filed("Courant").await,
        [
            (-100, vec![some("Autres dépenses")]),
            (40, vec![some("Autres revenus")])
        ]
    );
}

#[tokio::test]
async fn test_imv_s6_imp350_imp360_an_account_whose_export_is_damaged_is_not_offered() {
    let core = started().await;
    let dir = moves_folder(&[("Courant", &[moved("D", "100,00", "Savings")])]);
    write(dir.path(), "Savings.xml", "<OPERATIONS><");
    listing(&dir, &["Courant"], &["Savings"]);
    let asked = core
        .asked(&dir, &MigrationAnswers::default())
        .await
        .unwrap();
    assert!(asked.listed_accounts.is_empty());
    assert_eq!(asked.wordings[0].suggestion, None);
    let result = core.answered(&dir, &MigrationAnswers::default()).await;
    assert_eq!(result.refused.len(), 1);
    assert_eq!(core.account_names().await, ["Courant"]);
    assert_eq!(
        core.filed("Courant").await,
        [(-100, vec![some("Autres dépenses")])]
    );
}

#[tokio::test]
async fn test_imv_s14_imp320_two_identical_transfers_on_one_day_are_linked_unasked() {
    let core = started().await;
    let (out, back) = (moved("D", "50,00", ""), moved("C", "50,00", ""));
    let dir = moves_folder(&[
        ("Courant", &[out.clone(), out]),
        ("Savings", &[back.clone(), back]),
    ]);
    let asked = core
        .asked(&dir, &MigrationAnswers::default())
        .await
        .unwrap();
    assert!(asked.choices.is_empty() && asked.wordings.is_empty());
    let result = core.answered(&dir, &MigrationAnswers::default()).await;
    assert_eq!((result.transfers_created, result.moves_left_plain), (2, 0));
}

#[tokio::test]
async fn test_imv_s20_imp390_the_first_of_two_is_chosen_and_the_second_is_an_income() {
    let core = started().await;
    let back = moved("C", "50,00", "");
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "50,00", "")]),
        ("Savings", &[back.clone(), back]),
    ]);
    let asked = core
        .asked(&dir, &MigrationAnswers::default())
        .await
        .unwrap();
    let choice = &asked.choices[0];
    let answers = MigrationAnswers {
        matches: vec![MatchAnswer {
            position: choice.transaction.position,
            other_side: Some(choice.candidates[0].position),
        }],
        ..MigrationAnswers::default()
    };
    let result = core.answered(&dir, &answers).await;
    assert_eq!((result.transfers_created, result.moves_left_plain), (1, 1));
    assert_eq!(
        core.filed("Savings").await,
        [(50, vec![None]), (50, vec![some("Autres revenus")])]
    );
}

#[tokio::test]
async fn test_imv_s12_s13_imp390_the_move_chosen_is_linked_and_the_other_is_one_sided() {
    let core = started().await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "50,00", "to Savings")]),
        ("Savings", &[moved("C", "50,00", "")]),
        ("Joint", &[moved("C", "50,00", "")]),
    ]);
    let asked = core
        .asked(&dir, &MigrationAnswers::default())
        .await
        .unwrap();
    let [choice] = asked.choices.as_slice() else {
        panic!("one choice: {:?}", asked.choices);
    };
    let savings = choice.suggestion.unwrap();
    assert_eq!(choice.candidates[0].position, savings);
    assert_eq!(choice.candidates[0].account_name, "Savings");
    let answers = MigrationAnswers {
        matches: vec![MatchAnswer {
            position: choice.transaction.position,
            other_side: Some(savings),
        }],
        ..MigrationAnswers::default()
    };
    // The move left is asked about next, by its wording, which has no text here.
    let asked = core.asked(&dir, &answers).await.unwrap();
    assert_eq!(asked.transfers_linked, 1);
    let [wording] = asked.wordings.as_slice() else {
        panic!("one wording: {:?}", asked.wordings);
    };
    assert_eq!(
        (wording.wording.as_str(), wording.incoming.0),
        ("", 50 * EURO)
    );
    let result = core.answered(&dir, &answers).await;
    assert_eq!((result.transfers_created, result.moves_left_plain), (1, 1));
    assert_eq!(
        core.transfers_of("Courant").await,
        [Some((trx::TransferSide::Outgoing, "Savings".to_owned()))]
    );
    assert_eq!(
        core.filed("Joint").await,
        [(50, vec![some("Autres revenus")])]
    );
}

#[tokio::test]
async fn test_imv_s15_imp315_a_late_candidate_accepted_keeps_each_date() {
    let core = started().await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "300,00", "")]),
        ("Savings", &[on("06/03/2026", moved("C", "300,00", ""))]),
    ]);
    let asked = core
        .asked(&dir, &MigrationAnswers::default())
        .await
        .unwrap();
    assert_eq!(asked.result.transfers_created, 0);
    let choice = &asked.choices[0];
    assert_eq!(choice.suggestion, Some(choice.candidates[0].position));
    let answers = MigrationAnswers {
        matches: vec![MatchAnswer {
            position: choice.transaction.position,
            other_side: choice.suggestion,
        }],
        ..MigrationAnswers::default()
    };
    assert_eq!(core.answered(&dir, &answers).await.transfers_created, 1);
    assert_eq!(core.transactions_of("Courant").await[0].date, "05/03/2026");
    assert_eq!(core.transactions_of("Savings").await[0].date, "06/03/2026");
}

#[tokio::test]
async fn test_imv_s24_imp390_none_of_the_candidates_leaves_both_to_their_wordings() {
    let core = started().await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "200,00", "VIR PEA")]),
        (
            "Savings",
            &[on("08/03/2026", moved("C", "200,00", "SISTER"))],
        ),
    ]);
    listing(&dir, &["Courant", "Savings"], &["PEA"]);
    let asked = core
        .asked(&dir, &MigrationAnswers::default())
        .await
        .unwrap();
    let answers = MigrationAnswers {
        matches: vec![MatchAnswer {
            position: asked.choices[0].transaction.position,
            other_side: None,
        }],
        wordings: vec![listed("VIR PEA", "PEA")],
        ..MigrationAnswers::default()
    };
    core.answered(&dir, &answers).await;
    assert_eq!(
        core.transfers_of("Courant").await,
        [Some((trx::TransferSide::Outgoing, "PEA".to_owned()))]
    );
    assert_eq!(
        core.filed("Savings").await,
        [(200, vec![some("Autres revenus")])]
    );
}

#[tokio::test]
async fn test_imv_s16_s19_imp285_every_line_with_no_category_gets_one_by_its_sign() {
    let core = started().await;
    let split = Op {
        parts: vec![("Food", "D", "45,00", ""), ("", "D", "15,00", "")],
        ..paid("60,00")
    };
    let refund = Op {
        direction: "C",
        ..paid("3,00")
    };
    // The category's own name, whatever its kind and its place.
    let dir = ops_folder(&[paid("4,00"), split, refund]);
    let categories = category_report(&[(1, "Divers", "Dépense"), (2, "AUTRES REVENUS", "Dépense")]);
    write(dir.path(), "Liste des rubriques.txt", &categories);
    core.answered(&dir, &MigrationAnswers::default()).await;
    assert_eq!(
        core.filed("Courant").await,
        [
            (-4, vec![some("Autres dépenses")]),
            (-60, vec![some("Food"), some("Autres dépenses")]),
            (3, vec![some("AUTRES REVENUS")]),
        ]
    );
}

#[tokio::test]
async fn test_imv_s21_imp365_a_new_account_s_name_is_refused_as_acc020_says() {
    let core = started().await;
    let dir = moves_folder(&[(
        "Pension",
        &[
            moved("D", "10,00", "A"),
            moved("D", "20,00", "B"),
            moved("D", "30,00", "C"),
        ],
    )]);
    let answers = MigrationAnswers {
        wordings: vec![new("A", 2), new("B", 0), new("C", 1)],
        new_accounts: vec![
            investment("pension", "Banques"),
            investment("PEA", "Banques"),
            investment("pea", "Banques"),
        ],
        ..MigrationAnswers::default()
    };
    let refusal = |new_account| NewAccountRefusal {
        new_account,
        refusal: Refusal::NameTaken,
    };
    assert_eq!(
        core.asked(&dir, &answers).await,
        Err(MigrationError::NewAccountRefused {
            refusals: vec![refusal(0), refusal(2)]
        })
    );
}

#[tokio::test]
async fn test_imp360_imp365_imp370_an_answer_the_preview_does_not_offer_is_refused() {
    let core = started().await;
    let dir = moves_folder(&[("Courant", &[moved("D", "10,00", "A")])]);
    let refused = async |becomes: WordingAnswer, new_accounts| {
        let answers = MigrationAnswers {
            wordings: vec![becomes],
            new_accounts,
            ..MigrationAnswers::default()
        };
        assert_eq!(
            core.asked(&dir, &answers).await,
            Err(MigrationError::UnknownAnswer)
        );
    };
    // An account that has an export, a new account not given, an account group and a category
    // that Budgeo will not hold.
    refused(listed("A", "Courant"), vec![]).await;
    refused(new("A", 0), vec![]).await;
    refused(new("A", 0), vec![investment("PEA", "Nowhere")]).await;
    refused(plain("A", Some("Nowhere"), None), vec![]).await;
}

#[tokio::test]
async fn test_imp360_an_answer_about_a_wording_that_is_not_there_is_left_out() {
    let core = started().await;
    let dir = moves_folder(&[("Courant", &[moved("D", "10,00", "A")])]);
    let answers = MigrationAnswers {
        wordings: vec![listed("B", "Nowhere")],
        ..MigrationAnswers::default()
    };
    assert!(core.asked(&dir, &answers).await.is_ok());
}

#[tokio::test]
async fn test_imp070_imp080_an_account_to_sort_stays_closed_beside_a_new_investment() {
    let core = started().await;
    let dir = moves_folder(&[("Courant", &[moved("D", "10,00", "A")])]);
    write(
        dir.path(),
        "Ancien.xml",
        &ops_export("Ancien", &[paid("1,00")]),
    );
    let answers = MigrationAnswers {
        wordings: vec![new("A", 0)],
        new_accounts: vec![investment("PEA", "a classer")],
        ..MigrationAnswers::default()
    };
    let asked = core.asked(&dir, &answers).await.unwrap();
    let last_group = asked.account_groups.last().unwrap();
    assert_eq!(last_group, "À classer");
    // IMV-S26, IMV-420: the last one but it.
    let count = asked.account_groups.len();
    assert_eq!(
        asked.proposed_account_group,
        asked.account_groups[count - 2]
    );
    let result = core.answered(&dir, &answers).await;
    assert_eq!(result.accounts_to_sort, 1);
    let (_, old) = core.account("Ancien").await;
    let (group, pea) = core.account("PEA").await;
    assert_eq!(group, "À classer");
    assert_eq!(
        (old.account_state, pea.account_state),
        (AccountState::Closed, AccountState::Open)
    );
}

#[tokio::test]
async fn test_imp365_a_new_account_s_name_is_refused_as_any_account_s() {
    let core = started().await;
    let dir = moves_folder(&[(
        "Courant",
        &[
            moved("D", "10,00", "A"),
            moved("D", "20,00", "B"),
            moved("D", "30,00", "C"),
        ],
    )]);
    listing(&dir, &["Courant"], &["PEA"]);
    let answers = MigrationAnswers {
        wordings: vec![new("A", 0), new("B", 1), new("C", 2)],
        new_accounts: vec![
            investment(" ", "Placements"),
            investment(&"L".repeat(101), "Placements"),
            investment("pea", "Placements"),
        ],
        ..MigrationAnswers::default()
    };
    let refusal = |new_account, refusal| NewAccountRefusal {
        new_account,
        refusal,
    };
    assert_eq!(
        core.asked(&dir, &answers).await,
        Err(MigrationError::NewAccountRefused {
            refusals: vec![
                refusal(0, Refusal::NameEmpty),
                refusal(1, Refusal::NameTooLong),
                refusal(2, Refusal::NameTaken),
            ]
        })
    );
}

#[tokio::test]
async fn test_imp016_a_confirmed_migration_removes_the_transfers_and_the_values() {
    let core = started().await;
    let dir = moves_folder(&[("Courant", &[moved("D", "10,00", "PEA")])]);
    listing(&dir, &["Courant"], &["PEA"]);
    let answers = MigrationAnswers {
        wordings: vec![listed("PEA", "PEA")],
        ..MigrationAnswers::default()
    };
    core.answered(&dir, &answers).await;
    let (_, pea) = core.account("PEA").await;
    let value = Amount(50 * EURO);
    set_valuation(
        &core.accounts,
        &core.transactions,
        &pea.account_id,
        value,
        today(),
    )
    .await
    .unwrap();
    core.run_with(dir.path(), true, |_| {}).await.unwrap();
    let (_, pea) = core.account("PEA").await;
    assert_eq!(pea.valuation, None);
    assert_eq!(core.transfers_of("Courant").await, [None]);
    assert!(core.transactions_of("PEA").await.is_empty());
}
