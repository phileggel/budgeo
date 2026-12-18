//! Flow tests: the import of the former software's account groups and accounts (IMP), from a
//! folder of invented exports to the stored accounts, on SQLite in memory.

use std::path::Path;

use budgeo_lib::changes::{Change, ChangeBus};
use budgeo_lib::context::accounts::domain::{
    AccountBook, AccountState, AccountType, Amount, Fact, Language,
};
use budgeo_lib::context::accounts::error::AccountsError;
use budgeo_lib::context::accounts::repository::AccountsRepository;
use budgeo_lib::context::accounts::repository::SqliteAccountsRepository;
use budgeo_lib::context::accounts::service::AccountsService;
use budgeo_lib::context::categories::domain::{Fact as CategoriesFact, Kind, Place};
use budgeo_lib::context::categories::repository::SqliteCategoriesRepository;
use budgeo_lib::context::categories::service::CategoriesService;
use budgeo_lib::context::payees::domain::Fact as PayeesFact;
use budgeo_lib::context::payees::repository::SqlitePayeesRepository;
use budgeo_lib::context::payees::service::PayeesService;
use budgeo_lib::context::transactions::domain::{self as trx, Fact as TransactionsFact};
use budgeo_lib::context::transactions::repository::SqliteTransactionsRepository;
use budgeo_lib::context::transactions::service::TransactionsService;
use budgeo_lib::unit_of_work::{Storage, UnitOfWork};
use budgeo_lib::use_cases::first_start;
use budgeo_lib::use_cases::import::{
    Domains, ImportError, ImportLine, ImportProgress, ImportRefusalReason, ImportResult,
    NotLinkedTransaction, ReplaceOffer, import_former_software, replace_offers,
};
use jiff::civil::Date;
use sqlx::SqlitePool;
use sqlx::sqlite::SqlitePoolOptions;
use tempfile::TempDir;

/// The services the import uses, on one database, as the application starts them.
struct Core<A = SqliteAccountsRepository> {
    accounts: AccountsService<A>,
    categories: CategoriesService<SqliteCategoriesRepository>,
    payees: PayeesService<SqlitePayeesRepository>,
    transactions: TransactionsService<SqliteTransactionsRepository>,
    storage: Storage,
}

async fn database() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    pool
}

impl<A: AccountsRepository> Core<A> {
    /// The services on `pool`, Budgeo started (ACC-030, TRX-010) in French.
    async fn started(accounts: A, pool: &SqlitePool, bus: &ChangeBus) -> Self {
        let core = Self {
            accounts: AccountsService::new(accounts, bus.clone()),
            categories: CategoriesService::new(
                SqliteCategoriesRepository::new(pool.clone()),
                bus.clone(),
            ),
            payees: PayeesService::new(SqlitePayeesRepository::new(pool.clone()), bus.clone()),
            transactions: TransactionsService::new(
                SqliteTransactionsRepository::new(pool.clone()),
                bus.clone(),
            ),
            storage: Storage::new(pool.clone()),
        };
        first_start::prepare_first_start(
            &core.storage,
            &core.accounts,
            &core.transactions,
            Language::Fr,
        )
        .await
        .unwrap();
        core
    }

    fn domains(
        &self,
    ) -> Domains<
        '_,
        A,
        SqliteCategoriesRepository,
        SqlitePayeesRepository,
        SqliteTransactionsRepository,
    > {
        Domains {
            storage: &self.storage,
            accounts: &self.accounts,
            categories: &self.categories,
            payees: &self.payees,
            transactions: &self.transactions,
        }
    }

    /// The transactions context's identity of the account of this name.
    async fn transactions_account(&self, name: &str) -> trx::AccountId {
        let overview = self.accounts.accounts(&Default::default()).await.unwrap();
        let id = overview
            .account_groups
            .iter()
            .flat_map(|g| &g.accounts)
            .find(|a| a.name == name)
            .unwrap()
            .account_id
            .0
            .clone();
        trx::AccountId(id)
    }

    async fn run(&self, folder: &Path) -> Result<ImportResult, ImportError> {
        self.run_with(folder, |_| {}).await
    }

    async fn run_with(
        &self,
        folder: &Path,
        progress: impl FnMut(ImportProgress),
    ) -> Result<ImportResult, ImportError> {
        import_former_software(self.domains(), folder, Language::Fr, today(), &[], progress).await
    }

    /// The import, replacing the transactions of the accounts of these names (IMP-226).
    async fn run_replacing(
        &self,
        folder: &Path,
        names: &[&str],
    ) -> Result<ImportResult, ImportError> {
        let overview = self.accounts.accounts(&Default::default()).await.unwrap();
        let replaced: Vec<_> = overview
            .account_groups
            .iter()
            .flat_map(|g| &g.accounts)
            .filter(|a| names.contains(&a.name.as_str()))
            .map(|a| a.account_id.clone())
            .collect();
        assert_eq!(replaced.len(), names.len());
        import_former_software(
            self.domains(),
            folder,
            Language::Fr,
            today(),
            &replaced,
            |_| {},
        )
        .await
    }

    /// The accounts the import asks about (IMP-225): each name, its count, its export's.
    async fn offers(&self, folder: &Path) -> Vec<(String, u32, u32)> {
        replace_offers(self.domains(), folder, Language::Fr, today(), |_| {})
            .await
            .unwrap()
            .into_iter()
            .map(|offer: ReplaceOffer| {
                (
                    offer.account_name,
                    offer.transaction_count,
                    offer.export_transaction_count,
                )
            })
            .collect()
    }

    /// Every category's name, in the tree's order of the view (CAT-100).
    async fn category_names(&self) -> Vec<String> {
        self.categories
            .categories()
            .await
            .unwrap()
            .into_iter()
            .map(|c| c.name)
            .collect()
    }
}

async fn started_on(bus: &ChangeBus) -> Core {
    let pool = database().await;
    Core::started(SqliteAccountsRepository::new(pool.clone()), &pool, bus).await
}

async fn started() -> Core {
    started_on(&ChangeBus::default()).await
}

fn today() -> Date {
    Date::new(2026, 11, 30).unwrap()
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

/// The category report: a tree under the two kinds, each category with its level from 1 and
/// its kind's word (`Dépense`, `Recette`).
fn category_report(categories: &[(u32, &str, &str)]) -> String {
    let mut text = String::from(
        "  Dossier : Exemple                     Edition du 04/12/2026\r\n                 Liste des rubriques\r\n  Libellé                          Abrév.   Catégorie  Affect.\r\n",
    );
    let mut kind = "";
    for (level, name, of) in categories {
        if *level == 1 && *of != kind {
            kind = of;
            let root = if *of == "Dépense" {
                "DÉPENSES"
            } else {
                "REVENUS"
            };
            text.push_str(&format!("  {root:<40}  {of}    Oui\r\n"));
        }
        let indent = " ".repeat(2 + 5 * *level as usize);
        text.push_str(&format!("{indent}{name:<40}  {of}    Oui\r\n"));
    }
    text.push_str("                                         Page 1\r\n");
    text
}

/// A name of 101 characters, which ACC-020 refuses.
const LONG_NAME: &str = "Voyages et déplacements de toute la famille pendant les vacances scolaires de printemps et d'automne !";

/// The payee export, its columns only.
const PAYEE_EXPORT: &str = "Code;Lib;Abrev;Rub;Rmq\r\n";

/// An account export whose transactions each have a payee and their categories' names: one
/// category is a transaction filed under it, several are split lines.
fn filed_export(account: &str, transactions: &[(&str, &[&str])]) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"iso-8859-1\"?>\n<EXTRAIT>\n");
    for (i, (payee, categories)) in transactions.iter().enumerate() {
        let lines: String = categories
            .iter()
            .map(|c| format!("<LIGNEVENTILATION><RUBRIQUE>{c}</RUBRIQUE><SENS>D</SENS><MONTANTS><DEVISEDOSSIER>10,00</DEVISEDOSSIER></MONTANTS></LIGNEVENTILATION>"))
            .collect();
        xml.push_str(&format!(
            "<OPERATIONS><CODE>{i}</CODE><COMPTE><LIBELLE>{account}</LIBELLE></COMPTE><DATES><OPERATION>01/02/2020</OPERATION></DATES><SENS>D</SENS><MONTANTS><DEVISEDOSSIER>10,00</DEVISEDOSSIER></MONTANTS><TIERS>{payee}</TIERS><VENTILATION>{lines}</VENTILATION></OPERATIONS>\n"
        ));
    }
    xml.push_str("</EXTRAIT>\n");
    xml
}

/// The payee export: each payee's name, category code and note, quoted as the former
/// software writes them.
fn payee_export(payees: &[(&str, &str, &str)]) -> String {
    let mut text = String::from(PAYEE_EXPORT);
    for (i, (name, code, note)) in payees.iter().enumerate() {
        text.push_str(&format!(
            "\"{i}\";\"{name}\";\"\";\"{code}\";\"{note}\"\r\n"
        ));
    }
    text
}

/// A folder that holds a category report with no category and a payee export: the files every
/// import needs besides the account exports and the account group report (IMP-010).
fn folder() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Liste des rubriques.txt", &category_report(&[]));
    write(dir.path(), "tiers.csv", PAYEE_EXPORT);
    dir
}

#[tokio::test]
async fn test_imp070_listed_accounts_are_created_open_in_their_group_with_no_holder() {
    let core = started().await;
    let accounts = &core.accounts;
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
    let result = core.run(dir.path()).await.unwrap();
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
    assert_eq!(joint.opening_date, Date::new(2015, 1, 2).unwrap());
    // IMP-050: "Epargne court terme" is the first start's "Épargne court terme".
    assert_eq!(group("Épargne court terme").accounts[0].name, "Livret");
    assert_eq!(result.account_groups_created, 1);
}

#[tokio::test]
async fn test_imp080_unlisted_accounts_are_closed_in_to_sort_by_name() {
    let core = started().await;
    let accounts = &core.accounts;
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
    let result = core.run(dir.path()).await.unwrap();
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
    let core = started().await;
    let accounts = &core.accounts;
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
    core.run(dir.path()).await.unwrap();
    let before = accounts.accounts(&Default::default()).await.unwrap();
    let again = core.run(dir.path()).await.unwrap();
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
async fn test_imp055_a_renamed_account_group_is_not_created_again() {
    let core = started().await;
    let accounts = &core.accounts;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Non classé", &["Courant"])]),
    );
    core.run(dir.path()).await.unwrap();
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let group = overview
        .account_groups
        .iter()
        .find(|g| g.name == "Non classé")
        .unwrap()
        .account_group_id
        .clone();
    accounts
        .rename_account_group(&group, "Comptes courants")
        .await
        .unwrap();
    let again = core.run(dir.path()).await.unwrap();
    assert_eq!(again.account_groups_created, 0);
    assert_eq!((again.created_open, again.already_there), (0, 1));
    assert!(again.refused.is_empty());
    let names: Vec<String> = accounts
        .accounts(&Default::default())
        .await
        .unwrap()
        .account_groups
        .into_iter()
        .map(|g| g.name)
        .collect();
    assert!(!names.iter().any(|n| n == "Non classé"));
    // The accounts it lists stay where they are.
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let renamed = overview
        .account_groups
        .iter()
        .find(|g| g.name == "Comptes courants")
        .unwrap();
    assert_eq!(renamed.accounts.len(), 1);
    assert_eq!(renamed.accounts[0].name, "Courant");
}

#[tokio::test]
async fn test_imp055_an_account_group_of_existing_accounts_is_neither_created_nor_refused() {
    let core = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant"])]),
    );
    core.run(dir.path()).await.unwrap();
    // IMP-055 holds before IMP-090: a name too long refuses nothing here.
    let long = "G".repeat(101);
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[(long.as_str(), &["Courant"])]),
    );
    let again = core.run(dir.path()).await.unwrap();
    assert_eq!(again.account_groups_created, 0);
    assert_eq!(again.already_there, 1);
    assert!(again.refused.is_empty());
}

#[tokio::test]
async fn test_imp055_an_account_group_listing_only_an_account_the_run_created_is_not_created() {
    let core = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    // The report lists Courant twice: the second group lists only an account that exists by
    // then (IMP-060), so no empty group is created.
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant"]), ("Doublon", &["Courant"])]),
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.account_groups_created, 1);
    assert_eq!((result.created_open, result.already_there), (1, 0));
}

#[tokio::test]
async fn test_imp055_an_existing_account_whose_export_is_refused_is_not_counted() {
    let core = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant"])]),
    );
    core.run(dir.path()).await.unwrap();
    write(dir.path(), "Courant.xml", "<EXTRAIT><OPERATIONS>");
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Renommé", &["Courant"])]),
    );
    let again = core.run(dir.path()).await.unwrap();
    assert_eq!(again.account_groups_created, 0);
    assert_eq!(again.already_there, 0);
    assert_eq!(again.refused.len(), 1);
}

#[tokio::test]
async fn test_imp055_an_account_group_listing_no_account_is_still_created() {
    let core = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant"]), ("Vide", &[])]),
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.account_groups_created, 2);
}

#[tokio::test]
async fn test_imp055_an_account_group_with_a_new_account_is_still_created() {
    let core = started().await;
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &export("Courant", &["01/01/2003"]),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant"])]),
    );
    core.run(dir.path()).await.unwrap();
    write(dir.path(), "Livret.xml", &export("Livret", &["01/01/2004"]));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Épargne", &["Courant", "Livret"])]),
    );
    let again = core.run(dir.path()).await.unwrap();
    assert_eq!(again.account_groups_created, 1);
    assert_eq!((again.created_open, again.already_there), (1, 1));
}

#[tokio::test]
async fn test_imp075_a_new_account_of_a_savings_group_is_savings() {
    let core = started().await;
    let accounts = &core.accounts;
    let dir = folder();
    for name in ["Courant", "Livret A", "ISA", "Codevi", "Vieux"] {
        write(
            dir.path(),
            &format!("{name}.xml"),
            &export(name, &["01/01/2003"]),
        );
    }
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[
            ("Non classé", &["Courant"]),
            ("Epargne court terme", &["Livret A"]),
            ("My SAVINGS", &["ISA"]),
            ("Préépargne", &["Codevi"]),
        ]),
    );
    core.run(dir.path()).await.unwrap();
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let type_of = |name: &str| {
        overview
            .account_groups
            .iter()
            .flat_map(|g| g.accounts.iter())
            .find(|a| a.name == name)
            .map(|a| a.account_type)
            .unwrap()
    };
    assert_eq!(type_of("Courant"), AccountType::Current, "no word");
    assert_eq!(type_of("Livret A"), AccountType::Savings, "accent aside");
    assert_eq!(type_of("ISA"), AccountType::Savings, "case aside");
    assert_eq!(
        type_of("Codevi"),
        AccountType::Savings,
        "inside a longer word"
    );
    assert_eq!(
        type_of("Vieux"),
        AccountType::Current,
        "To sort: ACC-150's default"
    );
}

#[tokio::test]
async fn test_imp060_an_existing_account_keeps_its_type_under_a_savings_group() {
    let core = started().await;
    let accounts = &core.accounts;
    let dir = folder();
    for name in ["Courant", "Livret"] {
        write(
            dir.path(),
            &format!("{name}.xml"),
            &export(name, &["01/01/2003"]),
        );
    }
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant"]), ("Épargne", &["Livret"])]),
    );
    core.run(dir.path()).await.unwrap();
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Épargne", &["Courant", "Livret"])]),
    );
    let again = core.run(dir.path()).await.unwrap();
    assert_eq!(again.already_there, 2);
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let courant = overview
        .account_groups
        .iter()
        .flat_map(|g| g.accounts.iter())
        .find(|a| a.name == "Courant")
        .unwrap();
    assert_eq!(courant.account_type, AccountType::Current);
}

#[tokio::test]
async fn test_imp040_an_export_with_no_transaction_is_named_by_its_file_and_opens_today() {
    let core = started().await;
    let accounts = &core.accounts;
    let dir = folder();
    write(dir.path(), "Compte titres.xml", "");
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Compte titres"])]),
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.created_open, 1);
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let account = &overview.account_groups[0].accounts[0];
    assert_eq!(
        (account.name.as_str(), account.opening_date),
        ("Compte titres", today())
    );
}

#[tokio::test]
async fn test_imp030_imp135_an_unreadable_export_is_refused_by_its_own_name() {
    let core = started().await;
    let accounts = &core.accounts;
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
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.created_open, 1);
    let reasons: Vec<_> = result
        .refused
        .iter()
        .map(|r| (r.what.as_str(), r.reason.clone()))
        .collect();
    assert_eq!(
        reasons,
        [
            ("Abîmé", ImportRefusalReason::Unreadable { line: 3 }),
            ("Autre", ImportRefusalReason::NotAnAccountExport),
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
async fn test_imp060_imp135_the_second_export_with_the_same_name_is_refused_by_its_own_name() {
    let core = started().await;
    let dir = folder();
    write(dir.path(), "a.xml", &export("Courant", &["01/01/2003"]));
    write(dir.path(), "b.xml", &export("COURANT", &["01/01/2004"]));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Courant"])]),
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.created_open, 1);
    assert_eq!(result.refused.len(), 1);
    assert_eq!(result.refused[0].what, "b");
    assert_eq!(result.refused[0].reason, ImportRefusalReason::NameRepeated);
}

#[tokio::test]
async fn test_imp090_a_name_too_long_is_refused() {
    let core = started().await;
    let dir = folder();
    let long = "L".repeat(101);
    write(dir.path(), "long.xml", &export(&long, &["01/01/2003"]));
    write(dir.path(), "classeurs.txt", &report(&[("Courant", &[])]));
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.created_to_sort, 0);
    assert_eq!(result.refused[0].reason, ImportRefusalReason::NameTooLong);
}

#[tokio::test]
async fn test_imp020_a_folder_it_cannot_use_is_refused_and_nothing_changes() {
    let core = started().await;
    let accounts = &core.accounts;
    let before = accounts.accounts(&Default::default()).await.unwrap();
    let missing = folder().path().join("absent");
    assert_eq!(core.run(&missing).await, Err(ImportError::FolderUnreadable));

    let no_export = folder();
    write(
        no_export.path(),
        "classeurs.txt",
        &report(&[("Courant", &[])]),
    );
    assert_eq!(
        core.run(no_export.path()).await,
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
        core.run(no_report.path()).await,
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
        core.run(two.path()).await,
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
    let core = started_on(&bus).await;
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
    core.run(dir.path()).await.unwrap();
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
    let core = started().await;
    let dir = folder();
    write(dir.path(), "a.xml", &export("A", &["01/01/2003"]));
    write(dir.path(), "b.xml", &export("B", &["01/01/2003"]));
    write(dir.path(), "classeurs.txt", &report(&[("Courant", &["A"])]));
    let mut seen = Vec::new();
    core.run_with(dir.path(), |p: ImportProgress| seen.push((p.done, p.count)))
        .await
        .unwrap();
    assert_eq!(seen.last(), Some(&(2, 2)));
    assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0));
}

#[tokio::test]
async fn test_imp020_xml_files_none_of_which_is_an_account_export_are_refused() {
    let core = started().await;
    let accounts = &core.accounts;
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
        core.run(dir.path()).await,
        Err(ImportError::NoAccountExport)
    );
    assert_eq!(
        accounts.accounts(&Default::default()).await.unwrap(),
        before
    );
}

#[tokio::test]
async fn test_imp080_to_sort_follows_the_alphabet_an_accented_letter_beside_its_letter() {
    let core = started().await;
    let accounts = &core.accounts;
    let dir = folder();
    for name in ["Zèbre", "Épargne", "Ancien", "Fonds"] {
        write(
            dir.path(),
            &format!("{name}.xml"),
            &export(name, &["01/01/2001"]),
        );
    }
    write(dir.path(), "classeurs.txt", &report(&[("Courant", &[])]));
    core.run(dir.path()).await.unwrap();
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
    let core = started().await;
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
    let result = core.run(dir.path()).await.unwrap();
    let reasons: Vec<_> = result
        .refused
        .iter()
        .map(|r| (r.what.as_str(), r.reason.clone()))
        .collect();
    assert_eq!(
        reasons,
        [
            (long.as_str(), ImportRefusalReason::NameTooLong),
            ("Courant", ImportRefusalReason::AccountGroupRefused),
        ]
    );
    assert_eq!((result.created_open, result.created_to_sort), (0, 0));
}

#[tokio::test]
async fn test_imp040_a_listed_account_with_no_export_is_created_with_no_transaction() {
    let core = started().await;
    let accounts = &core.accounts;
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
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.created_open, 2);
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    let created: Vec<_> = overview.account_groups[0]
        .accounts
        .iter()
        .map(|a| (a.name.as_str(), a.opening_date))
        .collect();
    let earliest = Date::new(2003, 1, 1).unwrap();
    assert_eq!(created, [("Courant", earliest), ("Sans export", today())]);
}

#[cfg(unix)]
#[tokio::test]
async fn test_imp030_imp135_an_export_that_cannot_be_read_at_all_is_refused_by_its_own_name() {
    use std::os::unix::fs::PermissionsExt;
    let core = started().await;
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
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.created_open, 1);
    assert_eq!(result.refused[0].what, "Fermé");
    assert_eq!(
        result.refused[0].reason,
        ImportRefusalReason::FileUnreadable
    );
}

/// A repository whose writes fail once they hold an account of that name: a creation that
/// fails (IMP-200).
struct Failing {
    inner: SqliteAccountsRepository,
    name: &'static str,
}

impl Failing {
    fn holds(&self, book: &AccountBook) -> bool {
        book.overview(&Default::default())
            .account_groups
            .iter()
            .any(|g| g.accounts.iter().any(|a| a.name == self.name))
    }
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
        if self.holds(after) {
            return Err(AccountsError::StorageFailure);
        }
        self.inner.save(before, after, first_start).await
    }

    async fn save_in(
        &self,
        work: &mut UnitOfWork,
        before: &AccountBook,
        after: &AccountBook,
        first_start: bool,
    ) -> Result<(), AccountsError> {
        if self.holds(after) {
            return Err(AccountsError::StorageFailure);
        }
        self.inner.save_in(work, before, after, first_start).await
    }

    async fn first_start_done(&self) -> Result<bool, AccountsError> {
        self.inner.first_start_done().await
    }
}

#[tokio::test]
async fn test_imp200_a_creation_that_fails_undoes_the_whole_import() {
    let pool = database().await;
    let failing = Failing {
        inner: SqliteAccountsRepository::new(pool.clone()),
        name: "Défaillant",
    };
    let bus = ChangeBus::default();
    let core = Core::started(failing, &pool, &bus).await;
    let accounts_before = core.accounts.accounts(&Default::default()).await.unwrap();
    let mut changes = bus.subscribe();
    let dir = folder();
    write(dir.path(), "a.xml", &export("Défaillant", &["01/01/2003"]));
    write(dir.path(), "b.xml", &export("Courant", &["01/01/2003"]));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Nouveau classeur", &["Défaillant", "Courant"])]),
    );
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[(1, "Maison", "Dépense")]),
    );
    assert_eq!(core.run(dir.path()).await, Err(ImportError::StorageFailure));
    assert_eq!(
        core.accounts.accounts(&Default::default()).await.unwrap(),
        accounts_before
    );
    assert!(core.category_names().await.is_empty());
    assert!(changes.try_recv().is_err());
}

#[tokio::test]
async fn test_imp150_categories_are_created_at_their_place_in_the_report_order() {
    let core = started().await;
    let dir = folder();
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
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[
            (1, "Maison", "Dépense"),
            (2, "Loyer", "Dépense"),
            (3, "Charges", "Dépense"),
            (2, "Énergie", "Recette"),
            (1, "Salaire", "Recette"),
        ]),
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(
        (result.categories_created, result.categories_already_there),
        (5, 0)
    );
    let tree = core.categories.categories().await.unwrap();
    let node = |name: &str| tree.iter().find(|c| c.name == name).unwrap().clone();
    let id = |name: &str| Some(node(name).category_id);
    assert_eq!(
        (node("Maison").level, node("Maison").kind),
        (1, Kind::Expense)
    );
    assert_eq!(node("Loyer").category_group_id, id("Maison"));
    assert_eq!(
        (node("Charges").level, node("Charges").category_group_id),
        (3, id("Loyer"))
    );
    // Under an expense, "Énergie" is an expense, whatever the report says (CAT-020).
    assert_eq!(node("Énergie").kind, Kind::Expense);
    assert_eq!((node("Énergie").position, node("Loyer").position), (2, 1));
    assert_eq!(
        (node("Salaire").level, node("Salaire").kind),
        (1, Kind::Income)
    );
}

#[tokio::test]
async fn test_imp110_existing_categories_are_kept_and_counted_already_there() {
    let core = started().await;
    let (house, _) = core
        .categories
        .create_category(
            "maison",
            &Place::Top {
                kind: Kind::Expense,
            },
        )
        .await
        .unwrap();
    let dir = folder();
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
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[(1, "Maison", "Dépense"), (2, "Loyer", "Dépense")]),
    );
    let first = core.run(dir.path()).await.unwrap();
    assert_eq!(
        (first.categories_created, first.categories_already_there),
        (1, 1)
    );
    let tree = core.categories.categories().await.unwrap();
    let rent = tree.iter().find(|c| c.name == "Loyer").unwrap();
    assert_eq!(rent.category_group_id, Some(house));
    let again = core.run(dir.path()).await.unwrap();
    assert_eq!(
        (again.categories_created, again.categories_already_there),
        (0, 2)
    );
    assert_eq!(core.category_names().await.len(), 2);
}

#[tokio::test]
async fn test_imp160_invalid_categories_are_refused_with_those_under_them() {
    let core = started().await;
    let dir = folder();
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
    let long = "L".repeat(101);
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[
            (1, "Maison", "Dépense"),
            (2, "Un", "Dépense"),
            (3, "Deux", "Dépense"),
            (4, "Trois", "Dépense"),
            (5, "Quatre", "Dépense"),
            (6, "Cinq", "Dépense"),
            (1, "maison", "Recette"),
            (2, "Sous maison", "Recette"),
            (1, &long, "Recette"),
            (2, "Prime", "Recette"),
            (1, "Salaire", "Recette"),
            (1, "Prime", "Recette"),
        ]),
    );
    let result = core.run(dir.path()).await.unwrap();
    let refused: Vec<(String, ImportRefusalReason)> = result
        .refused
        .into_iter()
        .map(|r| (r.what, r.reason))
        .collect();
    assert_eq!(
        refused,
        vec![
            ("Quatre".to_owned(), ImportRefusalReason::TooDeep),
            ("Cinq".to_owned(), ImportRefusalReason::CategoryGroupRefused),
            (
                "maison".to_owned(),
                ImportRefusalReason::CategoryNameRepeated
            ),
            (
                "Sous maison".to_owned(),
                ImportRefusalReason::CategoryGroupRefused
            ),
            (long, ImportRefusalReason::NameTooLong),
            (
                "Prime".to_owned(),
                ImportRefusalReason::CategoryGroupRefused
            ),
            (
                "Prime".to_owned(),
                ImportRefusalReason::CategoryNameRepeated
            ),
        ]
    );
    assert_eq!(
        (result.categories_created, result.categories_already_there),
        (5, 0)
    );
}

#[tokio::test]
async fn test_imp020_a_folder_without_its_category_report_or_payee_export_is_refused() {
    let core = started().await;
    let with = |name: &str, text: &str| {
        let dir = folder();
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
        write(dir.path(), name, text);
        dir
    };
    let no_report = with("autre.txt", "rien");
    std::fs::remove_file(no_report.path().join("Liste des rubriques.txt")).unwrap();
    assert_eq!(
        core.run(no_report.path()).await,
        Err(ImportError::NoCategoryReport)
    );
    let two_reports = with("copie.txt", &category_report(&[]));
    assert_eq!(
        core.run(two_reports.path()).await,
        Err(ImportError::SeveralCategoryReports)
    );
    let unreadable = with(
        "Liste des rubriques.txt",
        "  Liste des rubriques\r\n  Libellé\r\n  DÉPENSES\r\n",
    );
    assert_eq!(
        core.run(unreadable.path()).await,
        Err(ImportError::CategoryReportUnreadable)
    );
    let no_payees = with("autre.txt", "rien");
    std::fs::remove_file(no_payees.path().join("tiers.csv")).unwrap();
    assert_eq!(
        core.run(no_payees.path()).await,
        Err(ImportError::NoPayeeExport)
    );
    let two_payees = with("copie.csv", PAYEE_EXPORT);
    assert_eq!(
        core.run(two_payees.path()).await,
        Err(ImportError::SeveralPayeeExports)
    );
    let other_csv = with("tiers.csv", "Nom;Adresse\r\n");
    assert_eq!(
        core.run(other_csv.path()).await,
        Err(ImportError::NotAPayeeExport)
    );
    assert!(core.category_names().await.is_empty());
    assert_eq!(
        core.accounts
            .accounts(&Default::default())
            .await
            .unwrap()
            .account_groups[0]
            .accounts
            .len(),
        0
    );
}

/// A category table that refuses every insertion: the import's last write fails (IMP-200).
const CATEGORIES_UNWRITABLE: &str = "\
    CREATE TRIGGER category_insert_fails BEFORE INSERT ON category \
      BEGIN SELECT RAISE(ABORT, 'unwritable'); END;";

#[tokio::test]
async fn test_imp200_categories_that_cannot_be_written_undo_the_accounts_too() {
    let pool = database().await;
    let bus = ChangeBus::default();
    let core = Core::started(SqliteAccountsRepository::new(pool.clone()), &pool, &bus).await;
    let accounts_before = core.accounts.accounts(&Default::default()).await.unwrap();
    sqlx::raw_sql(CATEGORIES_UNWRITABLE)
        .execute(&pool)
        .await
        .unwrap();
    let mut changes = bus.subscribe();
    let dir = folder();
    write(dir.path(), "a.xml", &export("Courant", &["01/01/2003"]));
    write(dir.path(), "b.xml", &export("Ancien", &["01/01/2001"]));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Nouveau classeur", &["Courant"])]),
    );
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[(1, "Maison", "Dépense")]),
    );
    assert_eq!(core.run(dir.path()).await, Err(ImportError::StorageFailure));
    assert_eq!(
        core.accounts.accounts(&Default::default()).await.unwrap(),
        accounts_before
    );
    assert!(changes.try_recv().is_err());
    // IMP-200: running it again brings everything.
    sqlx::raw_sql("DROP TRIGGER category_insert_fails")
        .execute(&pool)
        .await
        .unwrap();
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(
        (
            result.created_open,
            result.created_to_sort,
            result.categories_created
        ),
        (1, 1, 1)
    );
}

#[tokio::test]
async fn test_imp020_an_unusable_report_or_payee_export_refuses_the_folder() {
    let core = started().await;
    let with = |name: &str, text: &str| {
        let dir = folder();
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
        write(dir.path(), name, text);
        dir
    };
    let no_headings = with(
        "classeurs.txt",
        "  Dossier : Exemple\r\n      Détail des soldes par classeur\r\n  En Euros\r\n",
    );
    assert_eq!(
        core.run(no_headings.path()).await,
        Err(ImportError::AccountGroupReportUnreadable)
    );
    // Another CSV file beside the payee export is not a second payee export.
    let other_csv = with("autre.csv", "Nom;Adresse\r\n");
    assert!(core.run(other_csv.path()).await.is_ok());
    let open_quote = with("tiers.csv", "Code;Lib;Rub;Rmq\r\n1;\"Boulangerie;;\r\n");
    let before = core.accounts.accounts(&Default::default()).await.unwrap();
    assert_eq!(
        core.run(open_quote.path()).await,
        Err(ImportError::PayeeExportUnreadable)
    );
    assert_eq!(
        core.accounts.accounts(&Default::default()).await.unwrap(),
        before
    );
    let unopened = with("tiers.csv", PAYEE_EXPORT);
    let payees = unopened.path().join("tiers.csv");
    std::fs::set_permissions(&payees, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
    if std::fs::read(&payees).is_err() {
        assert_eq!(
            core.run(unopened.path()).await,
            Err(ImportError::PayeeExportUnreadable)
        );
    }
}

#[tokio::test]
async fn test_imp120_the_import_records_category_created_and_no_other_category_fact() {
    let bus = ChangeBus::default();
    let core = started_on(&bus).await;
    let mut changes = bus.subscribe();
    let dir = folder();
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
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[(1, "Maison", "Dépense"), (2, "Loyer", "Dépense")]),
    );
    core.run(dir.path()).await.unwrap();
    let mut facts = Vec::new();
    while let Ok(change) = changes.try_recv() {
        if let Change::Categories { facts: more } = change {
            facts.extend(more);
        }
    }
    assert_eq!(
        facts,
        [
            CategoriesFact::CategoryCreated,
            CategoriesFact::CategoryCreated
        ]
    );
}

/// A folder with one account, a category tree under expenses, and `payees`.
fn payee_folder(transactions: &[(&str, &[&str])], payees: &[(&str, &str, &str)]) -> TempDir {
    let dir = folder();
    write(
        dir.path(),
        "Courant.xml",
        &filed_export("Courant", transactions),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Courant", &["Courant"])]),
    );
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[
            (1, "Maison", "Dépense"),
            (2, "Loyer", "Dépense"),
            (1, "Courses", "Dépense"),
        ]),
    );
    write(dir.path(), "tiers.csv", &payee_export(payees));
    dir
}

impl Core {
    /// Each payee by name: its default category's name and its note.
    async fn payees_read(&self) -> Vec<(String, Option<String>, Option<String>)> {
        let tree = self.categories.categories().await.unwrap();
        let category = |id: &str| {
            tree.iter()
                .find(|c| c.category_id.0 == id)
                .map(|c| c.name.clone())
        };
        let mut payees: Vec<_> = self
            .payees
            .payees(&Default::default())
            .await
            .unwrap()
            .into_iter()
            .map(|p| {
                let default = p.default_category_id.and_then(|id| category(&id.0));
                (p.name, default, p.note)
            })
            .collect();
        payees.sort();
        payees
    }
}

#[tokio::test]
async fn test_imp170_payees_are_created_with_their_note_and_default_category() {
    let core = started().await;
    let dir = payee_folder(
        &[
            ("Agence", &["Loyer"]),
            ("Agence", &["Loyer"]),
            ("agence", &["Courses"]),
            ("Boulangerie", &["Courses"]),
            ("Marché", &["courses"]),
        ],
        &[
            ("Agence", "7", "Bail signé"),
            ("Boulangerie", "9", ""),
            ("Marché", "9", ""),
            ("Sans code", "", ""),
        ],
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(
        (
            result.payees_created,
            result.payees_created_with_default_category,
            result.payees_already_there
        ),
        (4, 3, 0)
    );
    let some = |text: &str| Some(text.to_owned());
    assert_eq!(
        core.payees_read().await,
        [
            ("Agence".to_owned(), some("Loyer"), some("Bail signé")),
            ("Boulangerie".to_owned(), some("Courses"), None),
            ("Marché".to_owned(), some("Courses"), None),
            ("Sans code".to_owned(), None, None),
        ]
    );
}

#[tokio::test]
async fn test_imp190_a_code_designates_no_category_without_a_single_most_counted_name() {
    let core = started().await;
    let dir = payee_folder(
        &[
            ("Égalité", &["Loyer"]),
            ("Égalité", &["Courses"]),
            // IMP-280 creates no category of a name CAT-010 refuses.
            ("Inconnu", &[LONG_NAME]),
            ("Ventilé", &["Loyer", "Courses"]),
        ],
        &[
            ("Égalité", "1", ""),
            ("Sans opération", "2", ""),
            ("Inconnu", "3", ""),
            ("Ventilé", "4", ""),
            ("Refusé", "5", ""),
        ],
    );
    // IMP-060: the second export of "Courant" is refused, and its transactions not counted.
    write(
        dir.path(),
        "Courant_copie.xml",
        &filed_export("Courant", &[("Refusé", &["Loyer"])]),
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(
        (
            result.payees_created,
            result.payees_created_with_default_category
        ),
        (5, 0)
    );
    assert!(
        core.payees_read()
            .await
            .iter()
            .all(|(_, default, _)| default.is_none())
    );
}

#[tokio::test]
async fn test_imp180_invalid_payees_are_refused_and_existing_ones_kept() {
    let core = started().await;
    core.payees
        .create_payee(
            budgeo_lib::context::payees::domain::PayeeValues {
                name: "déjà là".to_owned(),
                ..Default::default()
            },
            &Default::default(),
        )
        .await
        .unwrap();
    let long = "P".repeat(101);
    let note = "n".repeat(2001);
    let dir = payee_folder(
        &[],
        &[
            ("Déjà là", "", ""),
            ("Boulangerie", "", ""),
            ("BOULANGERIE", "", ""),
            ("DÉJÀ LÀ", "", ""),
            ("   ", "", ""),
            (&long, "", ""),
            ("Bavard", "", &note),
        ],
    );
    let first = core.run(dir.path()).await.unwrap();
    let refused: Vec<(String, ImportRefusalReason)> = first
        .refused
        .into_iter()
        .map(|r| (r.what, r.reason))
        .collect();
    assert_eq!(
        refused,
        [
            (
                "BOULANGERIE".to_owned(),
                ImportRefusalReason::PayeeNameRepeated
            ),
            // Repeated even though it exists: not counted as already there (IMP-170).
            ("DÉJÀ LÀ".to_owned(), ImportRefusalReason::PayeeNameRepeated),
            ("   ".to_owned(), ImportRefusalReason::NameEmpty),
            (long, ImportRefusalReason::NameTooLong),
            ("Bavard".to_owned(), ImportRefusalReason::NoteTooLong),
        ]
    );
    assert_eq!((first.payees_created, first.payees_already_there), (1, 1));
    // IMP-110: running it again creates no payee.
    let again = core.run(dir.path()).await.unwrap();
    assert_eq!((again.payees_created, again.payees_already_there), (0, 2));
    assert_eq!(core.payees_read().await.len(), 2);
}

#[tokio::test]
async fn test_imp135_a_payee_with_an_empty_name_is_named_by_its_line() {
    let core = started().await;
    // The export's first line names its columns: the payees start on line 2.
    let dir = payee_folder(
        &[],
        &[("Boulangerie", "", ""), ("   ", "", ""), (" ", "", "")],
    );
    let result = core.run(dir.path()).await.unwrap();
    let refused: Vec<(String, Option<ImportLine>, ImportRefusalReason)> = result
        .refused
        .into_iter()
        .map(|r| (r.what, r.at, r.reason))
        .collect();
    assert_eq!(
        refused,
        [
            (
                "   ".to_owned(),
                Some(ImportLine::PayeeExport { line: 3 }),
                ImportRefusalReason::NameEmpty
            ),
            // Whatever the reason it is refused (IMP-135).
            (
                " ".to_owned(),
                Some(ImportLine::PayeeExport { line: 4 }),
                ImportRefusalReason::PayeeNameRepeated
            ),
        ]
    );
}

#[tokio::test]
async fn test_imp135_a_refused_item_with_a_name_is_named_by_its_name_alone() {
    let core = started().await;
    let dir = payee_folder(&[], &[("Boulangerie", "", ""), ("BOULANGERIE", "", "")]);
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.refused.len(), 1);
    assert_eq!(result.refused[0].what, "BOULANGERIE");
    assert_eq!(result.refused[0].at, None);
}

#[tokio::test]
async fn test_imp120_the_import_records_payee_created_and_no_other_payee_fact() {
    let bus = ChangeBus::default();
    let core = started_on(&bus).await;
    let mut changes = bus.subscribe();
    let dir = payee_folder(&[], &[("Agence", "", ""), ("Boulangerie", "", "")]);
    core.run(dir.path()).await.unwrap();
    let mut facts = Vec::new();
    while let Ok(change) = changes.try_recv() {
        if let Change::Payees { facts: more } = change {
            facts.extend(more);
        }
    }
    assert_eq!(facts, [PayeesFact::PayeeCreated, PayeesFact::PayeeCreated]);
}

/// A payee table that refuses every insertion: the import's last write fails (IMP-200).
const PAYEES_UNWRITABLE: &str = "\
    CREATE TRIGGER payee_insert_fails BEFORE INSERT ON payee \
      BEGIN SELECT RAISE(ABORT, 'unwritable'); END;";

#[tokio::test]
async fn test_imp200_payees_that_cannot_be_written_undo_the_accounts_and_categories() {
    let pool = database().await;
    let bus = ChangeBus::default();
    let core = Core::started(SqliteAccountsRepository::new(pool.clone()), &pool, &bus).await;
    let accounts_before = core.accounts.accounts(&Default::default()).await.unwrap();
    sqlx::raw_sql(PAYEES_UNWRITABLE)
        .execute(&pool)
        .await
        .unwrap();
    let mut changes = bus.subscribe();
    let dir = payee_folder(&[("Agence", &["Loyer"])], &[("Agence", "1", "")]);
    assert_eq!(core.run(dir.path()).await, Err(ImportError::StorageFailure));
    assert_eq!(
        core.accounts.accounts(&Default::default()).await.unwrap(),
        accounts_before
    );
    assert!(core.category_names().await.is_empty());
    assert!(changes.try_recv().is_err());
}

// ---- The transactions (IMP-210 to IMP-300). Invented data only.

/// One transaction of an account export. An empty text is a value the export does not give.
#[derive(Clone, Default)]
struct Op<'a> {
    date: &'a str,
    value_date: &'a str,
    payee: &'a str,
    method: &'a str,
    /// `C` when the money came in, `D` when it went out.
    direction: &'a str,
    /// The euro value, as the export writes it.
    euros: &'a str,
    checked: bool,
    reconciled: bool,
    cheque: &'a str,
    note: &'a str,
    /// Each part: its category, its direction, its euro value, its note.
    parts: Vec<(&'a str, &'a str, &'a str, &'a str)>,
    /// Its `TYPE`: `V` for a move between two accounts (IMP-310).
    kind: &'a str,
}

/// A payment of `euros` on 05/01/2026.
fn paid(euros: &str) -> Op<'_> {
    Op {
        date: "05/01/2026",
        direction: "D",
        euros,
        ..Op::default()
    }
}

/// An account export of these transactions, as the former software writes it: the amount in
/// the transaction's currency first, then its euro value.
fn ops_export(account: &str, ops: &[Op]) -> String {
    let tag = |name: &str, value: &str| {
        if value.is_empty() {
            String::new()
        } else {
            format!("<{name}>{value}</{name}>")
        }
    };
    let money = |euros: &str| {
        if euros.is_empty() {
            String::new()
        } else {
            format!(
                "<MONTANTS><DEVISEOPERATION>100</DEVISEOPERATION><DEVISEDOSSIER>{euros}</DEVISEDOSSIER></MONTANTS>"
            )
        }
    };
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"iso-8859-1\"?>\n<EXTRAIT>\n");
    for op in ops {
        let parts: String = op
            .parts
            .iter()
            .map(|(category, direction, euros, note)| {
                format!(
                    "<LIGNEVENTILATION>{}{}{}{}</LIGNEVENTILATION>\n",
                    tag("RUBRIQUE", category),
                    tag("SENS", direction),
                    money(euros),
                    tag("NATURE", note)
                )
            })
            .collect();
        xml.push_str(&format!(
            "<OPERATIONS>\n<COMPTE><LIBELLE>{account}</LIBELLE></COMPTE>\n<DATES>{}{}</DATES>\n<RAPPROCHEMENT><POINTAGE>{}</POINTAGE><RAPPROCHEMENT>{}</RAPPROCHEMENT></RAPPROCHEMENT>\n{}{}{}\n{}{}{}{}\n<VENTILATION>\n{parts}</VENTILATION>\n</OPERATIONS>\n",
            tag("OPERATION", op.date),
            tag("VALEUR", op.value_date),
            u8::from(op.checked),
            u8::from(op.reconciled),
            tag("TYPE", op.kind),
            tag("SENS", op.direction),
            money(op.euros),
            tag("MODEPAIEMENT", op.method),
            tag("NUMEROCHEQUE", op.cheque),
            tag("TIERS", op.payee),
            tag("NATURE", op.note),
        ));
    }
    xml.push_str("</EXTRAIT>\n");
    xml
}

/// A folder whose account group report lists "Courant" under "Banques", with this export.
fn ops_folder(ops: &[Op]) -> TempDir {
    let dir = folder();
    write(dir.path(), "Courant.xml", &ops_export("Courant", ops));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant"])]),
    );
    dir
}

/// A transaction as the tests read it, its payee, payment method and categories by name.
#[derive(Debug, Default, PartialEq, Eq)]
struct Read {
    date: String,
    value_date: Option<String>,
    payee: Option<String>,
    method: Option<String>,
    amount: i64,
    status: trx::TransactionStatus,
    cheque: Option<String>,
    note: Option<String>,
    /// Each transaction line: its category, its amount, its note.
    lines: Vec<(Option<String>, i64, Option<String>)>,
}

impl Core {
    /// The transactions of the account of this name, in transaction order; none when no
    /// account has it.
    async fn transactions_of(&self, account: &str) -> Vec<Read> {
        let overview = self.accounts.accounts(&Default::default()).await.unwrap();
        let Some(id) = overview
            .account_groups
            .iter()
            .flat_map(|g| &g.accounts)
            .find(|a| a.name == account)
            .map(|a| a.account_id.0.clone())
        else {
            return Vec::new();
        };
        let (listed, _) = self
            .transactions
            .account_transactions(&trx::AccountId(id), trx::Amount(0))
            .await
            .unwrap();
        let payees = self.payees.payees(&Default::default()).await.unwrap();
        let methods = self.transactions.payment_methods().await.unwrap();
        let categories = self.categories.categories().await.unwrap();
        listed
            .into_iter()
            .map(|one| {
                let t = one.transaction;
                Read {
                    date: t.transaction_date.strftime("%d/%m/%Y").to_string(),
                    value_date: t.value_date.map(|d| d.strftime("%d/%m/%Y").to_string()),
                    payee: t.payee_id.map(|id| {
                        let payee = payees.iter().find(|p| p.payee_id.0 == id.0);
                        payee.unwrap().name.clone()
                    }),
                    method: t.payment_method_id.map(|id| {
                        let method = methods.iter().find(|m| m.payment_method_id == id);
                        method.unwrap().name.clone()
                    }),
                    amount: t.amount.0,
                    status: t.transaction_status,
                    cheque: t.cheque_number,
                    note: t.note,
                    lines: t
                        .lines
                        .into_iter()
                        .map(|line| {
                            let category = line.category_id.map(|id| {
                                let node = categories.iter().find(|c| c.category_id.0 == id.0);
                                node.unwrap().name.clone()
                            });
                            (category, line.amount.0, line.note)
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// The names of the accounts, of the payees and of the payment methods.
    async fn account_names(&self) -> Vec<String> {
        let overview = self.accounts.accounts(&Default::default()).await.unwrap();
        let accounts = overview.account_groups.iter().flat_map(|g| &g.accounts);
        accounts.map(|a| a.name.clone()).collect()
    }

    async fn payee_names(&self) -> Vec<String> {
        let payees = self.payees.payees(&Default::default()).await.unwrap();
        payees.into_iter().map(|p| p.name).collect()
    }

    async fn payment_method_names(&self) -> Vec<String> {
        let methods = self.transactions.payment_methods().await.unwrap();
        methods.into_iter().map(|m| m.name).collect()
    }
}

fn some(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[tokio::test]
async fn test_imp210_e1_e4_new_account_receives_every_transaction_and_an_empty_one_none() {
    let bus = ChangeBus::default();
    let core = started_on(&bus).await;
    let ops: Vec<Op> = (0..250).map(|_| paid("1,00")).collect();
    let dir = ops_folder(&ops);
    write(dir.path(), "Livret.xml", &ops_export("Livret", &[]));
    let mut changes = bus.subscribe();
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(core.transactions_of("Courant").await.len(), 250);
    assert_eq!(core.account_names().await, ["Courant", "Livret"]);
    assert!(core.transactions_of("Livret").await.is_empty());
    // IMP-130: the transactions imported, and the accounts they were imported in.
    assert_eq!(
        (
            result.transactions_imported,
            result.accounts_with_imported_transactions,
            result.accounts_with_transactions_already_there
        ),
        (250, 1, 0)
    );
    // IMP-210, IMP-120: *transactions imported* once, for the account that received them.
    let mut imported = Vec::new();
    while let Ok(change) = changes.try_recv() {
        if let Change::Transactions { account_id, facts } = change {
            assert_eq!(facts, [TransactionsFact::TransactionsImported]);
            imported.push(account_id);
        }
    }
    assert_eq!(imported.len(), 1);
    assert!(imported[0].is_some());
}

#[tokio::test]
async fn test_imp210_e2_imp230_e1_imp290_e1_e2_transaction_keeps_every_value_of_its_export() {
    let core = started().await;
    let dir = ops_folder(&[Op {
        date: "07/03/2026",
        value_date: "09/03/2026",
        payee: "Pharmacie du Saule",
        method: "Chèque",
        direction: "D",
        // IMP-230-E1: 100 francs, which the export gives in euros with five decimals.
        euros: "15,24490",
        cheque: "0004512",
        note: "Loyer de mars",
        parts: vec![("Médicaments", "D", "15,24490", "Reçu 04")],
        ..Op::default()
    }]);
    core.run(dir.path()).await.unwrap();
    assert_eq!(
        core.transactions_of("Courant").await,
        [Read {
            date: "07/03/2026".to_owned(),
            value_date: some("09/03/2026"),
            payee: some("Pharmacie du Saule"),
            method: some("Chèque"),
            amount: -1_524_490,
            status: trx::TransactionStatus::Entered,
            cheque: some("0004512"),
            note: some("Loyer de mars"),
            lines: vec![(some("Médicaments"), -1_524_490, some("Reçu 04"))],
        }]
    );
}

#[tokio::test]
async fn test_imp215_e1_transactions_of_the_same_day_keep_the_order_of_the_export() {
    let core = started().await;
    let named = |payee| Op {
        payee,
        ..paid("3,00")
    };
    let earlier = Op {
        date: "04/01/2026",
        ..named("Marché")
    };
    let dir = ops_folder(&[named("Boulangerie"), named("Pharmacie"), earlier]);
    core.run(dir.path()).await.unwrap();
    let payees: Vec<_> = core.transactions_of("Courant").await;
    let payees: Vec<_> = payees.iter().map(|t| t.payee.as_deref()).collect();
    assert_eq!(
        payees,
        [Some("Marché"), Some("Boulangerie"), Some("Pharmacie")]
    );
}

#[tokio::test]
async fn test_imp210_e3_e5_a_move_between_accounts_is_a_transaction_of_each_export_that_holds_it() {
    let core = started().await;
    let out = paid("500,00");
    let came_in = Op {
        direction: "C",
        ..paid("500,00")
    };
    let dir = ops_folder(std::slice::from_ref(&out));
    write(dir.path(), "Livret.xml", &ops_export("Livret", &[came_in]));
    core.run(dir.path()).await.unwrap();
    let amounts = |read: Vec<Read>| read.iter().map(|t| t.amount).collect::<Vec<_>>();
    assert_eq!(
        amounts(core.transactions_of("Courant").await),
        [-50_000_000]
    );
    assert_eq!(amounts(core.transactions_of("Livret").await), [50_000_000]);
    // IMP-210-E5: with no export of the other account, that account is not created.
    let core = started().await;
    core.run(ops_folder(&[out]).path()).await.unwrap();
    assert_eq!(core.account_names().await, ["Courant"]);
    assert_eq!(
        amounts(core.transactions_of("Courant").await),
        [-50_000_000]
    );
}

#[tokio::test]
async fn test_imp220_e1_an_account_that_has_transactions_keeps_them_and_is_counted() {
    let bus = ChangeBus::default();
    let core = started_on(&bus).await;
    let dir = ops_folder(&[paid("1,00"), paid("2,00")]);
    core.run(dir.path()).await.unwrap();
    let before = core.transactions_of("Courant").await;
    // The export now holds another transaction, of a payee and a category not there yet.
    let more = Op {
        payee: "Fleuriste",
        method: "Troc",
        parts: vec![("Fleurs", "D", "9,00", "")],
        ..paid("9,00")
    };
    write(
        dir.path(),
        "Courant.xml",
        &ops_export("Courant", &[paid("1,00"), paid("2,00"), more]),
    );
    let mut changes = bus.subscribe();
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(core.transactions_of("Courant").await, before);
    assert_eq!(
        (
            result.transactions_imported,
            result.accounts_with_imported_transactions,
            result.accounts_with_transactions_already_there
        ),
        (0, 0, 1)
    );
    // IMP-255: nothing is created from an export left aside.
    assert!(core.payee_names().await.is_empty());
    assert!(core.category_names().await.is_empty());
    assert!(!core.payment_method_names().await.contains(&"Troc".into()));
    assert!(changes.try_recv().is_err());

    // IMP-300 refuses the export: its account is not counted as keeping its transactions.
    let undated = Op {
        date: "",
        ..paid("1,00")
    };
    write(
        dir.path(),
        "Courant.xml",
        &ops_export("Courant", &[paid("1,00"), undated]),
    );
    let refused = core.run(dir.path()).await.unwrap();
    assert_eq!(refused.accounts_with_transactions_already_there, 0);
    assert_eq!(core.transactions_of("Courant").await, before);
}

#[tokio::test]
async fn test_imp220_e2_an_existing_account_with_no_transaction_receives_its_export_s() {
    let core = started().await;
    let dir = ops_folder(&[]);
    core.run(dir.path()).await.unwrap();
    assert!(core.transactions_of("Courant").await.is_empty());
    write(
        dir.path(),
        "Courant.xml",
        &ops_export("Courant", &[paid("1,00")]),
    );
    let result = core.run(dir.path()).await.unwrap();
    // IMP-210: the transaction is dated before the account's opening date, today, and is
    // brought as any other.
    let read = core.transactions_of("Courant").await;
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].date, "05/01/2026");
    let overview = core.accounts.accounts(&Default::default()).await.unwrap();
    let opening = overview
        .account_groups
        .iter()
        .flat_map(|g| &g.accounts)
        .find(|a| a.name == "Courant")
        .unwrap()
        .opening_date;
    assert!(Date::new(2026, 1, 5).unwrap() < opening);
    assert_eq!(
        (
            result.already_there,
            result.transactions_imported,
            result.accounts_with_imported_transactions,
            result.accounts_with_transactions_already_there
        ),
        (1, 1, 1, 0)
    );
}

#[tokio::test]
async fn test_imp240_e1_imp130_e1_a_payee_a_transaction_names_is_created_and_counted() {
    let core = started().await;
    let named = |payee| Op {
        payee,
        ..paid("3,00")
    };
    // "agence" is the payee export's "Agence" (PAY-010); a blank payee is none.
    let dir = ops_folder(&[named("Boulangerie"), named("agence"), named(" ")]);
    write(
        dir.path(),
        "tiers.csv",
        &payee_export(&[("Agence", "", "Bail signé")]),
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.payees_created, 2);
    let payees: Vec<_> = core.transactions_of("Courant").await;
    let payees: Vec<_> = payees.iter().map(|t| t.payee.as_deref()).collect();
    assert_eq!(payees, [Some("Boulangerie"), Some("Agence"), None]);
    // The payee is created with its name alone.
    let created = core.payees_read().await;
    assert_eq!(created[1], ("Boulangerie".to_owned(), None, None));
}

#[tokio::test]
async fn test_imp250_e1_a_payment_method_a_transaction_names_is_matched_or_created() {
    let bus = ChangeBus::default();
    let core = started_on(&bus).await;
    let by = |method| Op {
        method,
        ..paid("3,00")
    };
    let before = core.payment_method_names().await;
    assert!(before.contains(&"Carte".to_owned()));
    let mut changes = bus.subscribe();
    let dir = ops_folder(&[
        by("Carte bancaire"),
        by("carte"),
        by("CARTE BANCAIRE"),
        by(""),
    ]);
    core.run(dir.path()).await.unwrap();
    let methods: Vec<_> = core.transactions_of("Courant").await;
    let methods: Vec<_> = methods.iter().map(|t| t.method.as_deref()).collect();
    assert_eq!(
        methods,
        [
            Some("Carte bancaire"),
            Some("Carte"),
            Some("Carte bancaire"),
            None
        ]
    );
    let mut after = before;
    after.push("Carte bancaire".to_owned());
    assert_eq!(core.payment_method_names().await, after);
    // IMP-120: *payment method created*, once.
    let mut created = 0;
    while let Ok(change) = changes.try_recv() {
        if let Change::Transactions { facts, .. } = change {
            created += facts
                .iter()
                .filter(|f| **f == TransactionsFact::PaymentMethodCreated)
                .count();
        }
    }
    assert_eq!(created, 1);
}

#[tokio::test]
async fn test_imp260_e1_e2_the_former_software_s_marks_give_the_transaction_status() {
    let core = started().await;
    let marked = |checked, reconciled| Op {
        checked,
        reconciled,
        ..paid("3,00")
    };
    let dir = ops_folder(&[
        marked(true, true),
        marked(false, true),
        marked(true, false),
        marked(false, false),
    ]);
    core.run(dir.path()).await.unwrap();
    let statuses: Vec<_> = core.transactions_of("Courant").await;
    let statuses: Vec<_> = statuses.iter().map(|t| t.status).collect();
    use trx::TransactionStatus::{Cleared, Entered, Reconciled};
    assert_eq!(statuses, [Reconciled, Reconciled, Cleared, Entered]);
}

#[tokio::test]
async fn test_imp290_e4_a_transaction_with_no_category_has_one_line_of_its_amount() {
    let core = started().await;
    let dir = ops_folder(&[paid("500,00")]);
    core.run(dir.path()).await.unwrap();
    let read = core.transactions_of("Courant").await;
    assert_eq!(read[0].lines, [(None, -50_000_000, None)]);
    assert!(core.category_names().await.is_empty());
}

#[tokio::test]
async fn test_imp290_e3_imp280_a_transaction_has_one_line_for_each_part_in_their_order() {
    let core = started().await;
    let split = Op {
        parts: vec![
            ("Courses", "D", "87,30", ""),
            ("Ménage", "D", "21,40", "Cadeau"),
            ("Livres", "D", "15,90", ""),
        ],
        ..paid("124,60")
    };
    let dir = ops_folder(&[split]);
    core.run(dir.path()).await.unwrap();
    let read = core.transactions_of("Courant").await;
    assert_eq!(
        read[0].lines,
        [
            (some("Courses"), -8_730_000, None),
            (some("Ménage"), -2_140_000, some("Cadeau")),
            (some("Livres"), -1_590_000, None),
        ]
    );
    // IMP-280: each line's category is created, in the order the lines name them.
    assert_eq!(core.category_names().await, ["Courses", "Ménage", "Livres"]);
}

#[tokio::test]
async fn test_imp295_e1_the_last_line_takes_a_difference_under_a_cent() {
    let core = started().await;
    let split = Op {
        parts: vec![
            ("Courses", "D", "87,30", ""),
            ("Ménage", "D", "37,29999", ""),
        ],
        ..paid("124,60")
    };
    let dir = ops_folder(&[split]);
    core.run(dir.path()).await.unwrap();
    let read = core.transactions_of("Courant").await;
    assert_eq!(
        read[0].lines,
        [
            (some("Courses"), -8_730_000, None),
            (some("Ménage"), -3_730_000, None),
        ]
    );
}

#[tokio::test]
async fn test_imp295_e2_a_line_with_no_category_is_added_for_a_cent_or_more() {
    let core = started().await;
    let shares = Op {
        parts: vec![("Frais bancaires", "D", "12,00", "")],
        ..paid("1000,00")
    };
    // One cent exactly is added too, with the sign of the difference.
    let cent = Op {
        parts: vec![("Courses", "D", "10,00", "")],
        ..paid("9,99")
    };
    let dir = ops_folder(&[shares, cent]);
    core.run(dir.path()).await.unwrap();
    let read = core.transactions_of("Courant").await;
    assert_eq!(
        read[0].lines,
        [
            (some("Frais bancaires"), -1_200_000, None),
            (None, -98_800_000, None),
        ]
    );
    assert_eq!(
        read[1].lines,
        [(some("Courses"), -1_000_000, None), (None, 1_000, None)]
    );
}

#[tokio::test]
async fn test_imp280_e1_e2_e3_a_line_s_category_is_matched_or_created_at_the_top_of_its_kind() {
    let core = started().await;
    let filed = |category, direction, euros| Op {
        direction,
        parts: vec![(category, direction, euros, "")],
        ..paid(euros)
    };
    let dir = ops_folder(&[
        filed("Parking", "D", "4,50"),
        filed("Prime", "C", "300,00"),
        filed("courses", "D", "12,00"),
        // The first line that names it decided: "Parking" stays an expense.
        filed("parking", "C", "4,50"),
        // CAT-010 refuses the name: no category.
        filed(LONG_NAME, "D", "1,00"),
        filed("Néant", "D", "0"),
    ]);
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[(1, "Alimentation", "Dépense"), (2, "Courses", "Dépense")]),
    );
    let result = core.run(dir.path()).await.unwrap();
    let categories: Vec<_> = core.transactions_of("Courant").await;
    let categories: Vec<_> = categories.iter().map(|t| t.lines[0].0.as_deref()).collect();
    assert_eq!(
        categories,
        [
            Some("Parking"),
            Some("Prime"),
            Some("Courses"),
            Some("Parking"),
            None,
            Some("Néant")
        ]
    );
    let tree = core.categories.categories().await.unwrap();
    let placed = |name: &str| {
        let node = tree.iter().find(|c| c.name == name).unwrap();
        (node.kind, node.level, node.position)
    };
    // After the categories already there, in the order the lines name them.
    assert_eq!(placed("Alimentation"), (Kind::Expense, 1, 1));
    assert_eq!(placed("Parking"), (Kind::Expense, 1, 2));
    assert_eq!(placed("Néant"), (Kind::Expense, 1, 3));
    assert_eq!(placed("Prime"), (Kind::Income, 1, 1));
    assert_eq!(placed("Courses").1, 2);
    // IMP-130: the report's two and the three the lines name.
    assert_eq!(result.categories_created, 5);
}

#[tokio::test]
async fn test_imp190_counts_the_exports_imp090_refuses_or_imp220_leaves_and_not_those_imp300_refuses()
 {
    let core = started().await;
    let dir = folder();
    let filed = |payee, category, euros| Op {
        payee,
        parts: vec![(category, "D", euros, "")],
        ..paid("12,00")
    };
    // One part a cent or more from the transaction's amount: two lines (IMP-295), not counted;
    // one less than a cent from it: one line, counted.
    write(
        dir.path(),
        "Courant.xml",
        &ops_export(
            "Courant",
            &[
                filed("Courtier", "Loyer", "2,00"),
                filed("Primeur", "Courses", "11,99999"),
            ],
        ),
    );
    // IMP-300 refuses this export: its transactions are not counted.
    let undated = Op {
        date: "",
        ..paid("1,00")
    };
    write(
        dir.path(),
        "Livret.xml",
        &ops_export("Livret", &[filed("Agence", "Loyer", "12,00"), undated]),
    );
    // IMP-090 refuses this export's account: its transactions are still counted.
    write(
        dir.path(),
        "long.xml",
        &ops_export(LONG_NAME, &[filed("Club", "Courses", "12,00")]),
    );
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Banques", &["Courant", "Livret"])]),
    );
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[(1, "Loyer", "Dépense"), (1, "Courses", "Dépense")]),
    );
    write(
        dir.path(),
        "tiers.csv",
        &payee_export(&[
            ("Courtier", "7", ""),
            ("Agence", "8", ""),
            ("Club", "9", ""),
            ("Primeur", "5", ""),
        ]),
    );
    core.run(dir.path()).await.unwrap();
    let default_of = |payees: &[(String, Option<String>, Option<String>)], name: &str| {
        payees.iter().find(|p| p.0 == name).unwrap().1.clone()
    };
    let payees = core.payees_read().await;
    assert_eq!(default_of(&payees, "Courtier"), None);
    assert_eq!(default_of(&payees, "Agence"), None);
    assert_eq!(default_of(&payees, "Club"), some("Courses"));
    assert_eq!(default_of(&payees, "Primeur"), some("Courses"));

    // IMP-220 leaves "Courant" as it is: its transactions are still counted.
    write(
        dir.path(),
        "Courant.xml",
        &ops_export("Courant", &[filed("Garage", "Courses", "12,00")]),
    );
    write(
        dir.path(),
        "tiers.csv",
        &payee_export(&[("Garage", "6", "")]),
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.accounts_with_transactions_already_there, 1);
    assert_eq!(
        default_of(&core.payees_read().await, "Garage"),
        some("Courses")
    );
}

#[tokio::test]
async fn test_imp240_imp280_a_payee_or_category_refused_and_named_by_a_line_is_created_and_stays_listed()
 {
    let core = started().await;
    let note = "n".repeat(2001);
    let named = Op {
        payee: "Bavard",
        parts: vec![("Sous maison", "D", "3,00", "")],
        ..paid("3,00")
    };
    let dir = ops_folder(&[named]);
    // IMP-180 refuses the payee for its note.
    write(
        dir.path(),
        "tiers.csv",
        &payee_export(&[("Bavard", "", &note)]),
    );
    // IMP-160 refuses the second "Maison" and the category under it.
    write(
        dir.path(),
        "Liste des rubriques.txt",
        &category_report(&[
            (1, "Maison", "Dépense"),
            (1, "maison", "Recette"),
            (2, "Sous maison", "Recette"),
        ]),
    );
    let result = core.run(dir.path()).await.unwrap();
    let refused: Vec<&str> = result.refused.iter().map(|r| r.what.as_str()).collect();
    assert!(refused.contains(&"Bavard"));
    assert!(refused.contains(&"Sous maison"));
    let read = core.transactions_of("Courant").await;
    assert_eq!(read[0].payee.as_deref(), Some("Bavard"));
    assert_eq!(read[0].lines[0].0.as_deref(), Some("Sous maison"));
    // Created at the top of the expenses, the kind of the line that names it.
    let tree = core.categories.categories().await.unwrap();
    let created = tree.iter().find(|c| c.name == "Sous maison").unwrap();
    assert_eq!((created.kind, created.level), (Kind::Expense, 1));
    assert_eq!(
        core.payees_read().await[0],
        ("Bavard".to_owned(), None, None)
    );
}

#[tokio::test]
async fn test_imp255_an_export_imp060_or_imp090_refuses_creates_nothing() {
    let core = started().await;
    let named = Op {
        payee: "Fleuriste",
        method: "Troc",
        parts: vec![("Fleurs", "D", "9,00", "")],
        ..paid("9,00")
    };
    let dir = ops_folder(&[]);
    // IMP-060: the second export of "Courant" is refused.
    write(
        dir.path(),
        "Courant_copie.xml",
        &ops_export("Courant", std::slice::from_ref(&named)),
    );
    // IMP-090: this export's account is refused.
    write(dir.path(), "long.xml", &ops_export(LONG_NAME, &[named]));
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.refused.len(), 2);
    assert!(core.payee_names().await.is_empty());
    assert!(core.category_names().await.is_empty());
    assert!(!core.payment_method_names().await.contains(&"Troc".into()));
    assert_eq!(result.transactions_imported, 0);
}

#[tokio::test]
async fn test_imp300_e1_e2_an_export_with_a_transaction_it_cannot_bring_is_refused() {
    let long = "9".repeat(21);
    let name = "n".repeat(101);
    let note = "x".repeat(2001);
    let with_part = |part| Op {
        parts: vec![part],
        ..paid("1,00")
    };
    let invalid = [
        Op {
            date: "",
            ..paid("1,00")
        },
        paid("15,244902"),
        with_part(("Courses", "D", "1,000001", "")),
        Op {
            cheque: &long,
            ..paid("1,00")
        },
        Op {
            note: &note,
            ..paid("1,00")
        },
        with_part(("Courses", "D", "1,00", &note)),
        Op {
            payee: &name,
            ..paid("1,00")
        },
        Op {
            method: &name,
            ..paid("1,00")
        },
    ];
    for op in invalid {
        let core = started().await;
        let good = Op {
            payee: "Boulangerie",
            method: "Troc",
            parts: vec![("Pain", "D", "1,00", "")],
            ..paid("1,00")
        };
        let dir = ops_folder(&[good, op]);
        write(
            dir.path(),
            "Livret.xml",
            &ops_export("Livret", &[paid("2,00")]),
        );
        let result = core.run(dir.path()).await.unwrap();
        // The second transaction starts at line 13 of the export.
        assert_eq!(result.refused.len(), 1);
        assert_eq!(result.refused[0].what, "Courant");
        assert_eq!(
            result.refused[0].reason,
            ImportRefusalReason::InvalidTransaction { line: 13 }
        );
        // Its account is not created and none of its transactions is imported; the other
        // export is.
        assert_eq!(core.account_names().await, ["Livret"]);
        assert_eq!(result.transactions_imported, 1);
        // IMP-255: nothing is created from the refused export.
        assert!(core.payee_names().await.is_empty());
        assert!(core.category_names().await.is_empty());
        assert!(!core.payment_method_names().await.contains(&"Troc".into()));
    }
}

#[tokio::test]
async fn test_imp300_an_existing_account_whose_export_is_refused_stays_as_it_is() {
    let core = started().await;
    let dir = ops_folder(&[]);
    core.run(dir.path()).await.unwrap();
    let undated = Op {
        date: "",
        ..paid("1,00")
    };
    write(
        dir.path(),
        "Courant.xml",
        &ops_export("Courant", &[paid("1,00"), undated]),
    );
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.refused.len(), 1);
    assert!(core.transactions_of("Courant").await.is_empty());
    assert_eq!(
        (
            result.already_there,
            result.transactions_imported,
            result.accounts_with_transactions_already_there
        ),
        (0, 0, 0)
    );
}

/// A transaction table that refuses every insertion: the import's last write fails (IMP-200).
const TRANSACTIONS_UNWRITABLE: &str = "\
    CREATE TRIGGER transaction_insert_fails BEFORE INSERT ON \"transaction\" \
      BEGIN SELECT RAISE(ABORT, 'unwritable'); END;";

#[tokio::test]
async fn test_imp200_transactions_that_cannot_be_written_undo_the_whole_import() {
    let pool = database().await;
    let bus = ChangeBus::default();
    let core = Core::started(SqliteAccountsRepository::new(pool.clone()), &pool, &bus).await;
    let methods_before = core.payment_method_names().await;
    sqlx::raw_sql(TRANSACTIONS_UNWRITABLE)
        .execute(&pool)
        .await
        .unwrap();
    let mut changes = bus.subscribe();
    let dir = ops_folder(&[Op {
        payee: "Boulangerie",
        method: "Troc",
        parts: vec![("Pain", "D", "1,00", "")],
        ..paid("1,00")
    }]);
    assert_eq!(core.run(dir.path()).await, Err(ImportError::StorageFailure));
    assert!(core.account_names().await.is_empty());
    assert!(core.payee_names().await.is_empty());
    assert!(core.category_names().await.is_empty());
    assert_eq!(core.payment_method_names().await, methods_before);
    assert!(changes.try_recv().is_err());
}

// ---- The transfers (IMP-310 to IMP-330). Invented data only.

/// A move between two accounts of `euros` on 05/03/2026, `D` out or `C` in, with this note.
fn moved<'a>(direction: &'a str, euros: &'a str, note: &'a str) -> Op<'a> {
    Op {
        date: "05/03/2026",
        direction,
        euros,
        note,
        kind: "V",
        ..Op::default()
    }
}

/// A folder whose account group report lists these accounts under "Banques", each with the
/// export of its moves.
fn moves_folder(accounts: &[(&str, &[Op])]) -> TempDir {
    let dir = folder();
    for (account, ops) in accounts {
        write(
            dir.path(),
            &format!("{account}.xml"),
            &ops_export(account, ops),
        );
    }
    let names: Vec<&str> = accounts.iter().map(|(account, _)| *account).collect();
    write(dir.path(), "classeurs.txt", &report(&[("Banques", &names)]));
    dir
}

impl Core {
    /// The transfer each transaction of the account of this name is in, in transaction order:
    /// its side and the name of the other transaction's account (TRX-280); none for a plain one.
    async fn transfers_of(&self, account: &str) -> Vec<Option<(trx::TransferSide, String)>> {
        let overview = self.accounts.accounts(&Default::default()).await.unwrap();
        let accounts: Vec<_> = overview
            .account_groups
            .iter()
            .flat_map(|g| &g.accounts)
            .collect();
        let id = accounts
            .iter()
            .find(|a| a.name == account)
            .unwrap()
            .account_id
            .0
            .clone();
        let (listed, _) = self
            .transactions
            .account_transactions(&trx::AccountId(id), trx::Amount(0))
            .await
            .unwrap();
        listed
            .into_iter()
            .map(|one| {
                one.transfer.map(|transfer| {
                    let other = accounts
                        .iter()
                        .find(|a| a.account_id.0 == transfer.other_account_id.0)
                        .unwrap();
                    (transfer.side, other.name.clone())
                })
            })
            .collect()
    }
}

#[tokio::test]
async fn test_imp310_e1_trx280_move_out_and_move_in_form_one_transfer() {
    let bus = ChangeBus::default();
    let core = started_on(&bus).await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "500,00", "")]),
        ("Livret", &[moved("C", "500,00", "")]),
    ]);
    let mut changes = bus.subscribe();
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.transfers_linked, 1);
    assert_eq!(result.transactions_with_no_other_side, 0);
    assert_eq!(result.not_linked, []);
    assert_eq!(
        core.transfers_of("Courant").await,
        [Some((trx::TransferSide::Outgoing, "Livret".to_owned()))]
    );
    assert_eq!(
        core.transfers_of("Livret").await,
        [Some((trx::TransferSide::Incoming, "Courant".to_owned()))]
    );
    // IMP-120, IMP-310: *transfers linked* once, touching no one account.
    let mut linked = Vec::new();
    while let Ok(change) = changes.try_recv() {
        if let Change::Transactions { account_id, facts } = change
            && facts.contains(&TransactionsFact::TransfersLinked)
        {
            linked.push((account_id, facts));
        }
    }
    assert_eq!(linked, [(None, vec![TransactionsFact::TransfersLinked])]);
}

#[tokio::test]
async fn test_imp310_e3_running_again_and_leaving_both_accounts_links_nothing_twice() {
    let core = started().await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "500,00", "")]),
        ("Livret", &[moved("C", "500,00", "")]),
    ]);
    core.run(dir.path()).await.unwrap();
    let again = core.run(dir.path()).await.unwrap();
    assert_eq!(
        (
            again.transfers_linked,
            again.transactions_with_no_other_side
        ),
        (0, 0)
    );
    assert_eq!(core.transfers_of("Courant").await.len(), 1);
    assert!(core.transfers_of("Courant").await[0].is_some());
}

#[tokio::test]
async fn test_imp310_e4_move_with_a_category_is_not_linked_and_has_no_other_side() {
    let core = started().await;
    let filed = Op {
        parts: vec![("Courses", "D", "500,00", "")],
        ..moved("D", "500,00", "")
    };
    let dir = moves_folder(&[
        ("Courant", &[filed]),
        ("Livret", &[moved("C", "500,00", "")]),
    ]);
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.transfers_linked, 0);
    assert_eq!(result.transactions_with_no_other_side, 2);
    assert_eq!(core.transfers_of("Courant").await, [None]);
}

#[tokio::test]
async fn test_imp330_e1_imp210_e5_move_to_an_account_not_in_the_folder_stays_plain() {
    let core = started().await;
    let dir = moves_folder(&[("Courant", &[moved("D", "500,00", "Vers Livret")])]);
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.transactions_with_no_other_side, 1);
    assert_eq!(result.transfers_linked, 0);
    assert_eq!(core.transfers_of("Courant").await, [None]);
    assert_eq!(core.account_names().await, ["Courant"]);
}

#[tokio::test]
async fn test_imp320_e2_imp330_note_decides_and_the_one_left_is_listed() {
    let core = started().await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "50,00", "Vers Livret")]),
        ("Joint", &[moved("C", "50,00", "")]),
        ("Livret", &[moved("C", "50,00", "")]),
    ]);
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.transfers_linked, 1);
    assert_eq!(
        core.transfers_of("Livret").await,
        [Some((trx::TransferSide::Incoming, "Courant".to_owned()))]
    );
    assert_eq!(core.transfers_of("Joint").await, [None]);
    assert_eq!(
        result.not_linked,
        [NotLinkedTransaction {
            account_name: "Joint".to_owned(),
            transaction_date: Date::new(2026, 3, 5).unwrap(),
            amount: Amount(5_000_000),
            candidates: 1,
        }]
    );
}

#[tokio::test]
async fn test_imp320_e3_group_with_no_note_is_listed_with_its_candidates() {
    let core = started().await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "50,00", "")]),
        ("Joint", &[moved("C", "50,00", "")]),
        ("Livret", &[moved("C", "50,00", "")]),
    ]);
    let result = core.run(dir.path()).await.unwrap();
    assert_eq!(result.transfers_linked, 0);
    let listed: Vec<(&str, u32)> = result
        .not_linked
        .iter()
        .map(|t| (t.account_name.as_str(), t.candidates))
        .collect();
    assert_eq!(listed, [("Courant", 2), ("Joint", 1), ("Livret", 1)]);
}

#[tokio::test]
async fn test_imp225_e1_e2_the_import_asks_about_each_account_that_has_transactions_by_name() {
    let core = started().await;
    let dir = moves_folder(&[
        ("Livret", &[paid("1,00")]),
        ("Courant", &[paid("1,00"), paid("2,00")]),
        ("Joint", &[paid("1,00")]),
        ("Vide", &[]),
    ]);
    core.run(dir.path()).await.unwrap();
    // Each export now holds one more; Joint's holds a transaction with no date (IMP-300).
    let undated = Op {
        date: "",
        ..paid("1,00")
    };
    write(
        dir.path(),
        "Livret.xml",
        &ops_export("Livret", &[paid("1,00"), paid("3,00")]),
    );
    write(
        dir.path(),
        "Courant.xml",
        &ops_export("Courant", &[paid("1,00"), paid("2,00"), paid("3,00")]),
    );
    write(
        dir.path(),
        "Joint.xml",
        &ops_export("Joint", &[paid("1,00"), undated]),
    );
    write(dir.path(), "Vide.xml", &ops_export("Vide", &[paid("1,00")]));
    write(
        dir.path(),
        "Nouveau.xml",
        &ops_export("Nouveau", &[paid("1,00")]),
    );
    let before = core.transactions_of("Courant").await;
    // IMP-225-E2: by name; IMP-225-E1: none about Joint, whose export is refused; none about
    // an account with no transaction or a new one.
    assert_eq!(
        core.offers(dir.path()).await,
        [("Courant".to_owned(), 2, 3), ("Livret".to_owned(), 1, 2)]
    );
    // Asking saves nothing.
    assert_eq!(core.transactions_of("Courant").await, before);
    assert!(core.transactions_of("Nouveau").await.is_empty());
    assert!(!core.account_names().await.contains(&"Nouveau".to_owned()));
    // An account the import does not ask about is left as it is, even named to be replaced.
    let joint = core.transactions_of("Joint").await;
    core.run_replacing(dir.path(), &["Joint"]).await.unwrap();
    assert_eq!(core.transactions_of("Joint").await, joint);
}

#[tokio::test]
async fn test_imp226_e1_imp130_replacing_brings_the_export_s_transactions_in_place_of_the_account_s()
 {
    let bus = ChangeBus::default();
    let core = started_on(&bus).await;
    let dir = moves_folder(&[
        ("Courant", &[paid("1,00"), paid("2,00")]),
        ("Livret", &[paid("4,00")]),
    ]);
    core.run(dir.path()).await.unwrap();
    write(
        dir.path(),
        "Courant.xml",
        &ops_export("Courant", &[paid("1,00"), paid("2,00"), paid("3,00")]),
    );
    write(
        dir.path(),
        "Livret.xml",
        &ops_export("Livret", &[paid("5,00")]),
    );
    let mut changes = bus.subscribe();
    let result = core.run_replacing(dir.path(), &["Courant"]).await.unwrap();
    let amounts = |read: Vec<Read>| read.into_iter().map(|r| r.amount).collect::<Vec<_>>();
    assert_eq!(
        amounts(core.transactions_of("Courant").await),
        [-100_000, -200_000, -300_000]
    );
    // Livret, left as it is (IMP-220).
    assert_eq!(amounts(core.transactions_of("Livret").await), [-400_000]);
    assert_eq!(
        (
            result.transactions_imported,
            result.accounts_with_imported_transactions,
            result.accounts_with_transactions_replaced,
            result.accounts_with_transactions_already_there
        ),
        (3, 1, 1, 1)
    );
    // IMP-120, IMP-226: *transactions replaced* once, for Courant, before *transactions
    // imported*.
    let mut facts = Vec::new();
    while let Ok(change) = changes.try_recv() {
        if let Change::Transactions {
            account_id: Some(_),
            facts: these,
        } = change
        {
            facts.extend(these);
        }
    }
    assert_eq!(
        facts,
        [
            TransactionsFact::TransactionsReplaced,
            TransactionsFact::TransactionsImported
        ]
    );
}

#[tokio::test]
async fn test_imp226_e2_trx290_e1_a_replaced_account_s_transfer_is_removed_its_other_side_kept() {
    let bus = ChangeBus::default();
    let core = started_on(&bus).await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "500,00", "")]),
        ("Livret", &[moved("C", "500,00", "")]),
    ]);
    core.run(dir.path()).await.unwrap();
    write(
        dir.path(),
        "Courant.xml",
        &ops_export("Courant", &[paid("1,00")]),
    );
    let mut changes = bus.subscribe();
    let result = core.run_replacing(dir.path(), &["Courant"]).await.unwrap();
    assert_eq!(core.transfers_of("Courant").await, [None]);
    // Livret keeps its +500.00 €, as a plain transaction.
    assert_eq!(core.transfers_of("Livret").await, [None]);
    assert_eq!(core.transactions_of("Livret").await[0].amount, 50_000_000);
    assert_eq!(result.transfers_linked, 0);
    // IMP-226, TRX-290: *transfer removed* once, on Livret, whose transaction it leaves.
    let livret = core.transactions_account("Livret").await;
    let mut removed = Vec::new();
    while let Ok(change) = changes.try_recv() {
        if let Change::Transactions { account_id, facts } = change
            && facts.contains(&TransactionsFact::TransferRemoved)
        {
            removed.push((account_id, facts));
        }
    }
    assert_eq!(
        removed,
        [(Some(livret), vec![TransactionsFact::TransferRemoved])]
    );
}

#[tokio::test]
async fn test_imp226_e3_imp227_e1_replacing_both_sides_links_the_transfer_again() {
    let core = started().await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "500,00", "")]),
        ("Livret", &[moved("C", "500,00", "")]),
    ]);
    core.run(dir.path()).await.unwrap();
    let result = core
        .run_replacing(dir.path(), &["Courant", "Livret"])
        .await
        .unwrap();
    assert_eq!(
        (
            result.accounts_with_transactions_replaced,
            result.accounts_with_transactions_already_there,
            result.transfers_linked
        ),
        (2, 0, 1)
    );
    assert_eq!(
        core.transfers_of("Courant").await,
        [Some((trx::TransferSide::Outgoing, "Livret".to_owned()))]
    );
    assert_eq!(core.transactions_of("Livret").await.len(), 1);
}

#[tokio::test]
async fn test_imp120_imp226_replacing_both_sides_records_transfer_removed_once() {
    let bus = ChangeBus::default();
    let core = started_on(&bus).await;
    let dir = moves_folder(&[
        ("Courant", &[moved("D", "500,00", "")]),
        ("Livret", &[moved("C", "500,00", "")]),
    ]);
    core.run(dir.path()).await.unwrap();
    let mut changes = bus.subscribe();
    core.run_replacing(dir.path(), &["Courant", "Livret"])
        .await
        .unwrap();
    let mut facts = Vec::new();
    while let Ok(change) = changes.try_recv() {
        if let Change::Transactions { facts: these, .. } = change {
            facts.extend(these);
        }
    }
    // Courant's, the outgoing side's, names the removed transfer.
    let count = |fact| facts.iter().filter(|f| **f == fact).count();
    assert_eq!(count(TransactionsFact::TransferRemoved), 1);
    assert_eq!(count(TransactionsFact::TransactionsReplaced), 2);
    assert_eq!(count(TransactionsFact::TransactionsImported), 2);
    assert_eq!(count(TransactionsFact::TransfersLinked), 1);
    assert_eq!(facts.len(), 6);
}

#[tokio::test]
async fn test_imp226_e4_a_failing_import_undoes_the_replacing() {
    let pool = database().await;
    let bus = ChangeBus::default();
    let core = Core::started(SqliteAccountsRepository::new(pool.clone()), &pool, &bus).await;
    let dir = ops_folder(&[paid("1,00"), paid("2,00")]);
    core.run(dir.path()).await.unwrap();
    write(
        dir.path(),
        "Courant.xml",
        &ops_export("Courant", &[paid("3,00")]),
    );
    // The writing of the export's transaction fails, after the replacing removed Courant's.
    sqlx::query(
        r#"CREATE TRIGGER fails BEFORE INSERT ON "transaction" WHEN NEW.amount = -300000
           BEGIN SELECT RAISE(ABORT, 'refused by the test'); END"#,
    )
    .execute(&pool)
    .await
    .unwrap();
    let mut changes = bus.subscribe();
    let failed = core.run_replacing(dir.path(), &["Courant"]).await;
    assert_eq!(failed, Err(ImportError::StorageFailure));
    let amounts: Vec<i64> = core
        .transactions_of("Courant")
        .await
        .into_iter()
        .map(|r| r.amount)
        .collect();
    assert_eq!(amounts, [-100_000, -200_000]);
    assert!(changes.try_recv().is_err());
}

#[tokio::test]
async fn test_imp225_an_account_whose_export_cannot_be_read_is_not_asked_about() {
    let core = started().await;
    let dir = ops_folder(&[paid("1,00")]);
    core.run(dir.path()).await.unwrap();
    // IMP-030 refuses the export.
    write(
        dir.path(),
        "Courant.xml",
        "<EXTRAIT>\n<OPERATIONS>\n<COMPTE></EXTRAIT>",
    );
    assert_eq!(core.offers(dir.path()).await, []);
}

/// What Budgeo logs under its own targets while it runs, kept in memory.
#[derive(Clone, Default)]
struct Log(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Log {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

#[tokio::test]
async fn test_imp200_a_commit_that_fails_is_logged_by_its_kind_never_by_the_driver_text() {
    use sqlx::Connection;
    use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};

    let folder_of_database = tempfile::tempdir().unwrap();
    let options = SqliteConnectOptions::new()
        .filename(folder_of_database.path().join("budgeo.sqlite"))
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(std::time::Duration::from_millis(50));
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options.clone())
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    let bus = ChangeBus::default();
    let core = Core::started(SqliteAccountsRepository::new(pool.clone()), &pool, &bus).await;
    // Another reader holds the database: the import's commit cannot take it.
    let mut reader = SqliteConnection::connect_with(&options).await.unwrap();
    sqlx::query("BEGIN").execute(&mut reader).await.unwrap();
    sqlx::query("SELECT count(*) FROM account")
        .execute(&mut reader)
        .await
        .unwrap();
    let dir = folder();
    write(dir.path(), "a.xml", &export("Courant", &["01/01/2003"]));
    write(
        dir.path(),
        "classeurs.txt",
        &report(&[("Nouveau classeur", &["Courant"])]),
    );
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let result = {
        // With one scoped subscriber alone, tracing judges a log line another test thread
        // meets first by that thread's (none) and never asks again; a second makes it ask
        // every subscriber alive.
        let _second = tracing::subscriber::set_default(tracing::subscriber::NoSubscriber::new());
        let _logging = tracing::subscriber::set_default(subscriber);
        core.run(dir.path()).await
    };
    assert_eq!(result, Err(ImportError::StorageFailure));
    let text = log.text();
    let log: Vec<_> = text
        .lines()
        .filter(|line| line.contains(" import:"))
        .collect();
    let log = log.join("\n");
    assert!(log.contains("the import cannot be committed"), "{text}");
    assert!(log.contains("code 5"), "{log}");
    assert!(!log.contains("database is locked"), "{log}");
}
