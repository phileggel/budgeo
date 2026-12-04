//! Flow tests: the import of the former software's account groups and accounts (IMP), from a
//! folder of invented exports to the stored accounts, on SQLite in memory.

use std::path::Path;

use budgeo_lib::changes::{Change, ChangeBus};
use budgeo_lib::context::accounts::domain::{AccountBook, AccountState, Fact, Language};
use budgeo_lib::context::accounts::error::AccountsError;
use budgeo_lib::context::accounts::repository::AccountsRepository;
use budgeo_lib::context::accounts::repository::SqliteAccountsRepository;
use budgeo_lib::context::accounts::service::AccountsService;
use budgeo_lib::context::transactions::repository::SqliteTransactionsRepository;
use budgeo_lib::context::transactions::service::TransactionsService;
use budgeo_lib::unit_of_work::{Storage, UnitOfWork};
use budgeo_lib::use_cases::first_start;
use budgeo_lib::use_cases::import::{
    ImportError, ImportProgress, ImportRefusalReason, import_former_software,
};
use chrono::NaiveDate;
use sqlx::SqlitePool;
use sqlx::sqlite::SqlitePoolOptions;
use tempfile::TempDir;

async fn service_on(bus: &ChangeBus) -> (AccountsService<SqliteAccountsRepository>, FirstStart) {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    (
        AccountsService::new(SqliteAccountsRepository::new(pool.clone()), bus.clone()),
        FirstStart::on(&pool, bus),
    )
}

/// What the use case `first_start` needs besides the accounts: the transactions and the storage
/// on the same database.
struct FirstStart {
    transactions: TransactionsService<SqliteTransactionsRepository>,
    storage: Storage,
}

impl FirstStart {
    fn on(pool: &SqlitePool, bus: &ChangeBus) -> Self {
        Self {
            transactions: TransactionsService::new(
                SqliteTransactionsRepository::new(pool.clone()),
                bus.clone(),
            ),
            storage: Storage::new(pool.clone()),
        }
    }

    /// ACC-030 and TRX-010, as the window runs them when Budgeo starts.
    async fn run<A: AccountsRepository>(&self, accounts: &AccountsService<A>, language: Language) {
        first_start::prepare_first_start(&self.storage, accounts, &self.transactions, language)
            .await
            .unwrap();
    }
}

async fn started() -> AccountsService<SqliteAccountsRepository> {
    let (accounts, start) = service_on(&ChangeBus::default()).await;
    start.run(&accounts, Language::Fr).await;
    accounts
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
}

/// A file written in the former software's encoding (Windows-1252).
fn write(folder: &Path, name: &str, text: &str) {
    let (bytes, _, _) = encoding_rs::WINDOWS_1252.encode(text);
    std::fs::write(folder.join(name), bytes).unwrap();
}

/// An account export holding one transaction per date, as the former software writes it:
/// an `&` left unescaped in a label.
fn export(account: &str, dates: &[&str]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"iso-8859-1\"?>\n<EXTRAIT>\n   <VERSION>11</VERSION>\n",
    );
    for (i, date) in dates.iter().enumerate() {
        xml.push_str(&format!(
            "   <OPERATIONS>\n       <CODE>{i}</CODE>\n       <COMPTE>\n          <CODE>7</CODE>\n          <LIBELLE>{account}</LIBELLE>\n       </COMPTE>\n       <DATES>\n          <OPERATION>{date}</OPERATION>\n          <VALEUR>{date}</VALEUR>\n       </DATES>\n       <TIERS>Durand & Fils</TIERS>\n       <MONTANTS>\n          <DEVISEDOSSIER>-12,50</DEVISEDOSSIER>\n       </MONTANTS>\n   </OPERATIONS>\n"
        ));
    }
    xml.push_str("</EXTRAIT>\n");
    xml
}

/// The account group report: one page per account group, its open accounts and balances.
fn report(groups: &[(&str, &[&str])]) -> String {
    let mut text = String::new();
    for (page, (group, accounts)) in groups.iter().enumerate() {
        if page > 0 {
            text.push('\u{c}');
        }
        text.push_str(
            "  Dossier : Exemple                                  Edition du 30/11/2026\r\n",
        );
        if page == 0 {
            text.push_str(
                "                            Détail des soldes par classeur\r\n  En Euros\r\n",
            );
        }
        text.push_str(&format!(
            "     {group}\r\n  Libellé                                  Solde réel\r\n"
        ));
        for account in *accounts {
            text.push_str(&format!("  {account:<40}       1\u{a0}234,56\r\n"));
        }
        text.push_str("  Total                                    1\u{a0}234,56\r\n");
        text.push_str(&format!(
            "                                                  Page {}\r\n",
            page + 1
        ));
    }
    text
}

fn folder() -> TempDir {
    tempfile::tempdir().unwrap()
}

async fn run(
    accounts: &AccountsService<SqliteAccountsRepository>,
    folder: &Path,
) -> Result<budgeo_lib::use_cases::import::ImportResult, ImportError> {
    import_former_software(accounts, folder, Language::Fr, today(), |_| {}).await
}

#[tokio::test]
async fn test_imp070_listed_accounts_are_created_open_in_their_group_with_no_holder() {
    let accounts = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Compte joint.xml",
        &export("Compte joint", &["14/03/2019", "02/01/2015"]),
    );
    write(dir.path(), "Livret.xml", &export("Livret", &["01/06/2020"]));
    write(
        dir.path(),
        "Détail des soldes par classeur.txt",
        &report(&[
            ("Non classé", &["Compte joint"]),
            ("Epargne court terme", &["Livret"]),
        ]),
    );
    let result = run(&accounts, dir.path()).await.unwrap();
    assert_eq!(
        (
            result.created_open,
            result.created_to_sort,
            result.already_there
        ),
        (2, 0, 0)
    );
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let group = |name: &str| {
        overview
            .account_groups
            .iter()
            .find(|g| g.name == name)
            .unwrap_or_else(|| panic!("no account group {name}"))
    };
    let joint = &group("Non classé").accounts[0];
    assert_eq!(joint.name, "Compte joint");
    assert_eq!(joint.account_state, AccountState::Open);
    assert!(joint.holder_ids.is_empty());
    assert_eq!(
        joint.opening_date,
        NaiveDate::from_ymd_opt(2015, 1, 2).unwrap()
    );
    // IMP-050: "Epargne court terme" is the first start's "Épargne court terme".
    assert_eq!(group("Épargne court terme").accounts[0].name, "Livret");
    assert_eq!(result.account_groups_created, 1);
}

#[tokio::test]
async fn test_imp080_unlisted_accounts_are_closed_in_to_sort_by_name() {
    let accounts = started().await;
    let dir = folder();
    write(dir.path(), "Zèbre.xml", &export("Zèbre", &["01/01/2001"]));
    write(dir.path(), "Ancien.xml", &export("Ancien", &["01/01/2002"]));
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Courant"])]),
    );
    let result = run(&accounts, dir.path()).await.unwrap();
    assert_eq!((result.created_open, result.created_to_sort), (1, 2));
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let to_sort = overview
        .account_groups
        .iter()
        .find(|g| g.name == "À classer")
        .unwrap();
    let names: Vec<_> = to_sort.accounts.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Ancien", "Zèbre"]);
    assert!(
        to_sort
            .accounts
            .iter()
            .all(|a| a.account_state == AccountState::Closed)
    );
}

#[tokio::test]
async fn test_imp110_running_again_creates_nothing() {
    let accounts = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(dir.path(), "Vieux.xml", &export("Vieux", &["01/01/2001"]));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant"])]),
    );
    run(&accounts, dir.path()).await.unwrap();
    let before = accounts.accounts(&Default::default()).await.unwrap();
    let again = run(&accounts, dir.path()).await.unwrap();
    assert_eq!(
        (
            again.created_open,
            again.created_to_sort,
            again.already_there
        ),
        (0, 0, 2)
    );
    assert_eq!(again.account_groups_created, 0);
    assert_eq!(
        accounts.accounts(&Default::default()).await.unwrap(),
        before
    );
}

#[tokio::test]
async fn test_imp040_an_export_with_no_transaction_is_named_by_its_file_and_opens_today() {
    let accounts = started().await;
    let dir = folder();
    write(dir.path(), "Compte titres.xml", "");
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Compte titres"])]),
    );
    let result = run(&accounts, dir.path()).await.unwrap();
    assert_eq!(result.created_open, 1);
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let account = &overview.account_groups[0].accounts[0];
    assert_eq!(
        (account.name.as_str(), account.opening_date),
        ("Compte titres", today())
    );
}

#[tokio::test]
async fn test_imp030_an_unreadable_export_is_refused_and_the_others_imported() {
    let accounts = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(
        dir.path(),
        "Abîmé.xml",
        "<EXTRAIT>\n<OPERATIONS>\n<COMPTE></EXTRAIT>",
    );
    write(
        dir.path(),
        "Autre.xml",
        "<?xml version=\"1.0\"?>\n<CARNET></CARNET>",
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Courant", "Abîmé"])]),
    );
    let result = run(&accounts, dir.path()).await.unwrap();
    assert_eq!(result.created_open, 1);
    let reasons: Vec<_> = result
        .refused
        .iter()
        .map(|r| (r.what.as_str(), r.reason.clone()))
        .collect();
    assert_eq!(
        reasons,
        [
            ("Abîmé.xml", ImportRefusalReason::Unreadable { line: 3 }),
            ("Autre.xml", ImportRefusalReason::NotAnAccountExport),
        ]
    );
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let names: Vec<_> = overview
        .account_groups
        .iter()
        .flat_map(|g| g.accounts.iter().map(|a| a.name.clone()))
        .collect();
    assert_eq!(names, ["Courant"]);
}

#[tokio::test]
async fn test_imp060_the_second_export_with_the_same_name_is_refused() {
    let accounts = started().await;
    let dir = folder();
    write(dir.path(), "a.xml", &export("Courant", &["01/01/2003"]));
    write(dir.path(), "b.xml", &export("COURANT", &["01/01/2004"]));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Courant"])]),
    );
    let result = run(&accounts, dir.path()).await.unwrap();
    assert_eq!(result.created_open, 1);
    assert_eq!(result.refused.len(), 1);
    assert_eq!(result.refused[0].what, "b.xml");
    assert_eq!(result.refused[0].reason, ImportRefusalReason::NameRepeated);
}

#[tokio::test]
async fn test_imp090_a_name_too_long_is_refused() {
    let accounts = started().await;
    let dir = folder();
    let long = "L".repeat(101);
    write(dir.path(), "long.xml", &export(&long, &["01/01/2003"]));
    write(dir.path(), "classeurs.txt", &report(&[("Courant", &[])]));
    let result = run(&accounts, dir.path()).await.unwrap();
    assert_eq!(result.created_to_sort, 0);
    assert_eq!(result.refused[0].reason, ImportRefusalReason::NameTooLong);
}

#[tokio::test]
async fn test_imp020_a_folder_it_cannot_use_is_refused_and_nothing_changes() {
    let accounts = started().await;
    let before = accounts.accounts(&Default::default()).await.unwrap();
    let missing = folder().path().join("absent");
    assert_eq!(
        run(&accounts, &missing).await,
        Err(ImportError::FolderUnreadable)
    );

    let no_export = folder();
    write(
        no_export.path(),
        "classeurs.txt",
        &report(&[("Courant", &[])]),
    );
    assert_eq!(
        run(&accounts, no_export.path()).await,
        Err(ImportError::NoAccountExport)
    );

    let no_report = folder();
    write(
        no_report.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(no_report.path(), "notes.txt", "Rien à voir.");
    assert_eq!(
        run(&accounts, no_report.path()).await,
        Err(ImportError::NoAccountGroupReport)
    );

    let two = folder();
    write(
        two.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(two.path(), "a.txt", &report(&[("Courant", &[])]));
    write(two.path(), "b.txt", &report(&[("Courant", &[])]));
    assert_eq!(
        run(&accounts, two.path()).await,
        Err(ImportError::SeveralAccountGroupReports)
    );
    assert_eq!(
        accounts.accounts(&Default::default()).await.unwrap(),
        before
    );
}

#[tokio::test]
async fn test_imp120_the_import_records_only_creations_and_closings() {
    let bus = ChangeBus::default();
    let (accounts, start) = service_on(&bus).await;
    start.run(&accounts, Language::Fr).await;
    let mut changes = bus.subscribe();
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(dir.path(), "Vieux.xml", &export("Vieux", &["01/01/2001"]));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant"])]),
    );
    run(&accounts, dir.path()).await.unwrap();
    let mut facts = Vec::new();
    while let Ok(Change::Accounts { facts: more, .. }) = changes.try_recv() {
        facts.extend(more);
    }
    let allowed = |f: &Fact| {
        matches!(
            f,
            Fact::AccountGroupCreated | Fact::AccountCreated | Fact::AccountClosed
        )
    };
    assert!(!facts.is_empty());
    assert!(facts.iter().all(allowed), "{facts:?}");
}

#[tokio::test]
async fn test_imp140_the_import_says_how_far_it_has_gone() {
    let accounts = started().await;
    let dir = folder();
    write(dir.path(), "a.xml", &export("A", &["01/01/2003"]));
    write(dir.path(), "b.xml", &export("B", &["01/01/2003"]));
    write(dir.path(), "classeurs.txt", &report(&[("Courant", &["A"])]));
    let mut seen = Vec::new();
    import_former_software(
        &accounts,
        dir.path(),
        Language::Fr,
        today(),
        |p: ImportProgress| seen.push((p.done, p.count)),
    )
    .await
    .unwrap();
    assert_eq!(seen.last(), Some(&(2, 2)));
    assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0));
}

#[tokio::test]
async fn test_imp020_xml_files_none_of_which_is_an_account_export_are_refused() {
    let accounts = started().await;
    let before = accounts.accounts(&Default::default()).await.unwrap();
    let dir = folder();
    write(
        dir.path(),
        "Autre.xml",
        "<?xml version=\"1.0\"?>\n<CARNET></CARNET>",
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Courant"])]),
    );
    assert_eq!(
        run(&accounts, dir.path()).await,
        Err(ImportError::NoAccountExport)
    );
    assert_eq!(
        accounts.accounts(&Default::default()).await.unwrap(),
        before
    );
}

#[tokio::test]
async fn test_imp080_to_sort_follows_the_alphabet_an_accented_letter_beside_its_letter() {
    let accounts = started().await;
    let dir = folder();
    for name in ["Zèbre", "Épargne", "Ancien", "Fonds"] {
        write(
            dir.path(),
            &format!("{name}.xml"),
            &export(name, &["01/01/2001"]),
        );
    }
    write(dir.path(), "classeurs.txt", &report(&[("Courant", &[])]));
    run(&accounts, dir.path()).await.unwrap();
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let to_sort = overview
        .account_groups
        .iter()
        .find(|g| g.name == "À classer")
        .unwrap();
    let names: Vec<_> = to_sort.accounts.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Ancien", "Épargne", "Fonds", "Zèbre"]);
}

#[tokio::test]
async fn test_imp090_a_refused_account_group_refuses_its_accounts() {
    let accounts = started().await;
    let dir = folder();
    let long = "G".repeat(101);
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[(long.as_str(), &["Courant"])]),
    );
    let result = run(&accounts, dir.path()).await.unwrap();
    let reasons: Vec<_> = result
        .refused
        .iter()
        .map(|r| (r.what.as_str(), r.reason.clone()))
        .collect();
    assert_eq!(
        reasons,
        [
            (long.as_str(), ImportRefusalReason::NameTooLong),
            ("Courant", ImportRefusalReason::NameTooLong),
        ]
    );
    assert_eq!((result.created_open, result.created_to_sort), (0, 0));
}

#[tokio::test]
async fn test_imp040_a_listed_account_with_no_export_is_created_with_no_transaction() {
    let accounts = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["courant", "Sans export"])]),
    );
    let result = run(&accounts, dir.path()).await.unwrap();
    assert_eq!(result.created_open, 2);
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let created: Vec<_> = overview.account_groups[0]
        .accounts
        .iter()
        .map(|a| (a.name.as_str(), a.opening_date))
        .collect();
    let earliest = NaiveDate::from_ymd_opt(2003, 1, 1).unwrap();
    assert_eq!(created, [("Courant", earliest), ("Sans export", today())]);
}

#[cfg(unix)]
#[tokio::test]
async fn test_imp030_an_export_that_cannot_be_read_at_all_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let accounts = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(dir.path(), "Fermé.xml", &export("Fermé", &["01/01/2003"]));
    let closed = dir.path().join("Fermé.xml");
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&closed).is_ok() {
        return; // A user that reads every file (root) cannot see this refusal.
    }
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Courant", "Fermé"])]),
    );
    let result = run(&accounts, dir.path()).await.unwrap();
    assert_eq!(result.created_open, 1);
    assert_eq!(result.refused[0].what, "Fermé.xml");
    assert_eq!(
        result.refused[0].reason,
        ImportRefusalReason::FileUnreadable
    );
}

/// A repository whose writes fail once they hold an account of that name: a creation that
/// fails (IMP-100).
struct Failing {
    inner: SqliteAccountsRepository,
    name: &'static str,
}

impl AccountsRepository for Failing {
    async fn load(&self) -> Result<AccountBook, AccountsError> {
        self.inner.load().await
    }

    async fn save(
        &self,
        before: &AccountBook,
        after: &AccountBook,
        first_start: bool,
    ) -> Result<(), AccountsError> {
        let holds = after
            .overview(&Default::default())
            .account_groups
            .iter()
            .any(|g| g.accounts.iter().any(|a| a.name == self.name));
        if holds {
            return Err(AccountsError::StorageFailure);
        }
        self.inner.save(before, after, first_start).await
    }

    /// The import writes through `save`: on the caller's unit of work, nothing fails.
    async fn save_in(
        &self,
        work: &mut UnitOfWork,
        before: &AccountBook,
        after: &AccountBook,
        first_start: bool,
    ) -> Result<(), AccountsError> {
        self.inner.save_in(work, before, after, first_start).await
    }

    async fn first_start_done(&self) -> Result<bool, AccountsError> {
        self.inner.first_start_done().await
    }
}

#[tokio::test]
async fn test_imp100_a_creation_that_fails_leaves_the_others() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    let repository = Failing {
        inner: SqliteAccountsRepository::new(pool.clone()),
        name: "Défaillant",
    };
    let bus = ChangeBus::default();
    let accounts = AccountsService::new(repository, bus.clone());
    FirstStart::on(&pool, &bus)
        .run(&accounts, Language::Fr)
        .await;
    let dir = folder();
    write(dir.path(), "a.xml", &export("Défaillant", &["01/01/2003"]));
    write(dir.path(), "b.xml", &export("Courant", &["01/01/2003"]));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Défaillant", "Courant"])]),
    );
    let result = import_former_software(&accounts, dir.path(), Language::Fr, today(), |_| {})
        .await
        .unwrap();
    assert_eq!(result.created_open, 1);
    assert_eq!(result.refused[0].what, "Défaillant");
    assert_eq!(
        result.refused[0].reason,
        ImportRefusalReason::CreationFailed
    );
}
