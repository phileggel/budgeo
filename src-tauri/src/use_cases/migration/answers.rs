//! The owner's answers about the moves the migration cannot settle (IMP-330 to IMP-390), applied
//! to the exports before anything is planned: what each transaction becomes, and the investment
//! accounts the answers create.

use std::collections::HashMap;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::accounts::{group_key, tried};
use super::reading::account_export::{AccountExport, Becomes, ExportTransaction};
use super::reading::folder::Folder;
use super::transactions::export_lines;
use super::transfers::{Move, link_moves};
use super::wordings::{PreviewWording, wording_of, wordings_of};
use super::{MigrationError, failed};
use crate::context::accounts::domain::{AccountBook, AccountId, Language, NewAccount, name_key_of};
use crate::context::accounts::error::{AccountsError, EntityKind, Refusal};
use crate::use_cases::migration::preview::{PreviewChoice, PreviewMove};

/// The owner's answers so far; none of them is needed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct MigrationAnswers {
    /// About the moves that could have several other sides (IMP-390).
    pub matches: Vec<MatchAnswer>,
    /// About the wordings (IMP-360, IMP-370); one about a wording that no one-sided move has is
    /// left out.
    pub wordings: Vec<WordingAnswer>,
    /// The new accounts the owner gave (IMP-360), each created when a wording is attached to it.
    pub new_accounts: Vec<NewInvestment>,
}

/// The other side the owner chose for a move, each by its position; none of its candidates when
/// `other_side` is none (IMP-390).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct MatchAnswer {
    pub position: u32,
    pub other_side: Option<u32>,
}

/// What the owner says of a wording.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct WordingAnswer {
    pub wording: String,
    pub becomes: WordingBecomes,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum WordingBecomes {
    /// Transfers with an account the account group report lists (IMP-360).
    ListedAccount { account_name: String },
    /// Transfers with a new account: its place in `new_accounts` (IMP-360).
    NewAccount { new_account: u32 },
    /// Expenses and income, under these categories; IMP-285's for none (IMP-370).
    Plain {
        outgoing_category: Option<String>,
        incoming_category: Option<String>,
    },
}

/// A new investment account the owner gives: its name and its account group's (IMP-360).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct NewInvestment {
    pub name: String,
    pub account_group: String,
}

/// A new account whose name ACC-020 refuses (IMP-365): its place in `new_accounts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub struct NewAccountRefusal {
    pub new_account: u32,
    pub refusal: Refusal,
}

/// An answer names something the preview does not offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct UnknownAnswer;

impl From<UnknownAnswer> for MigrationError {
    fn from(_: UnknownAnswer) -> Self {
        Self::UnknownAnswer
    }
}

/// An account the owner attached a wording to, with the other side of each of its transfers
/// (IMP-360).
pub(super) struct Investment {
    pub export: AccountExport,
    /// A new account's account group; none for an account the report lists.
    pub account_group: Option<String>,
}

/// The folder once the answers are applied, and what the owner is asked.
pub(super) struct Settled {
    pub folder: Folder,
    pub investments: Vec<Investment>,
    pub choices: Vec<PreviewChoice>,
    pub wordings: Vec<PreviewWording>,
    /// The accounts the report lists that a wording can be attached to (IMP-360).
    pub listed_accounts: Vec<String>,
    /// The transfers between two accounts of the folder.
    pub linked_count: usize,
}

/// Where a move is: its account export in the folder, and its place in it.
type At = (usize, usize);

/// IMP-310 to IMP-390 on the folder: the accounts are first tried on a book of their own, for a
/// move of a refused account is in no transfer (IMP-090, IMP-310).
pub(super) fn settle(
    mut folder: Folder,
    answers: &MigrationAnswers,
    language: Language,
    today: Date,
) -> Result<Settled, MigrationError> {
    let (mut book, placed) = tried(&folder, language, today)
        .map_err(|error| failed("the accounts cannot be tried", &error))?;
    let places: HashMap<String, usize> = folder
        .exports
        .iter()
        .enumerate()
        .map(|(at, export)| (name_key_of(&export.name), at))
        .collect();
    let mut listed_accounts = Vec::new();
    let mut brought: Vec<(AccountId, usize)> = Vec::new();
    for (id, name) in placed {
        match places.get(&name_key_of(&name)) {
            Some(&at) => brought.push((id, at)),
            None => listed_accounts.push(name),
        }
    }
    let (moves, at) = moves_of(&folder, &brought);
    let mut links = link_moves(&moves);
    let choices = links
        .choices
        .iter()
        .map(|choice| PreviewChoice {
            transaction: PreviewMove::of(&moves, choice.at),
            candidates: choice
                .candidates
                .iter()
                .map(|&one| PreviewMove::of(&moves, one))
                .collect(),
            suggestion: choice.suggestion.map(place),
        })
        .collect();
    links.answer(&moves, &answers.matches)?;
    let wordings = wordings_of(
        links.one_sided.iter().map(|&one| &moves[one]),
        &listed_accounts,
    );
    let mut accounts = Attached::new(answers, &listed_accounts);
    let mut becomes: Vec<(At, Becomes)> = Vec::new();
    for (transfer, &(outgoing, incoming)) in links.linked.iter().enumerate() {
        for side in [outgoing, incoming] {
            becomes.push((at[side], Becomes::Transfer(transfer)));
        }
    }
    for &one in &links.one_sided {
        let transfer = links.linked.len() + one;
        let method = transaction(&folder, at[one]).payment_method.clone();
        becomes.push((at[one], accounts.settle(&moves[one], transfer, method)?));
    }
    let investments = accounts.investments(&mut book, today)?;
    let linked_count = links.linked.len();
    drop(moves);
    for ((export, place), made) in becomes {
        folder.exports[export].transactions[place].becomes = made;
    }
    Ok(Settled {
        folder,
        investments,
        choices,
        wordings,
        listed_accounts,
        linked_count,
    })
}

/// A move's position, as the preview gives it.
pub(super) fn place(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

fn transaction(folder: &Folder, (export, place): At) -> &ExportTransaction {
    &folder.exports[export].transactions[place]
}

/// IMP-310: the transactions the migration brings that are marked as a move between two accounts,
/// in the order it brings them, and where each is.
fn moves_of<'a>(folder: &'a Folder, brought: &'a [(AccountId, usize)]) -> (Vec<Move<'a>>, Vec<At>) {
    let mut moves = Vec::new();
    let mut at = Vec::new();
    for (account, export_at) in brought {
        let export = &folder.exports[*export_at];
        for (place, transaction) in export.transactions.iter().enumerate() {
            // IMP-300 refused the export of a transaction with no date or no amount.
            let (true, Some(date), Some(amount)) = (
                transaction.between_accounts,
                transaction.date,
                transaction.amount,
            ) else {
                continue;
            };
            moves.push(Move {
                account,
                account_name: &export.name,
                date,
                amount,
                plain_line: matches!(
                    export_lines(transaction).as_slice(),
                    [line] if line.category.is_none()
                ),
                payee: transaction.payee.as_deref(),
                note: transaction.note.as_deref(),
            });
            at.push((*export_at, place));
        }
    }
    (moves, at)
}

/// The account of an answer: one the report lists, or a new one, each by its place.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Listed(usize),
    New(usize),
}

/// The wordings answered, and the accounts they are attached to so far.
struct Attached<'a> {
    answers: &'a MigrationAnswers,
    by_wording: HashMap<String, &'a WordingBecomes>,
    listed: &'a [String],
    /// Each account attached, with the other sides created, in the moves' order.
    targets: Vec<(Target, Vec<ExportTransaction>)>,
}

impl<'a> Attached<'a> {
    fn new(answers: &'a MigrationAnswers, listed: &'a [String]) -> Self {
        Self {
            answers,
            by_wording: answers
                .wordings
                .iter()
                .map(|answer| (group_key(&answer.wording), &answer.becomes))
                .collect(),
            listed,
            targets: Vec::new(),
        }
    }

    /// IMP-360, IMP-370: what a one-sided move becomes; its other side is created when its
    /// wording is attached to an account.
    fn settle(
        &mut self,
        one: &Move<'_>,
        transfer: usize,
        payment_method: Option<String>,
    ) -> Result<Becomes, UnknownAnswer> {
        let Some(answer) = self.by_wording.get(&group_key(wording_of(one))) else {
            return Ok(Becomes::default());
        };
        let target = match answer {
            WordingBecomes::Plain {
                outgoing_category,
                incoming_category,
            } => {
                let category = if one.amount < 0 {
                    outgoing_category
                } else {
                    incoming_category
                };
                return Ok(Becomes::Plain {
                    category: category.clone(),
                });
            }
            WordingBecomes::ListedAccount { account_name } => {
                let key = name_key_of(account_name);
                let at = self.listed.iter().position(|name| name_key_of(name) == key);
                Target::Listed(at.ok_or(UnknownAnswer)?)
            }
            WordingBecomes::NewAccount { new_account } => {
                let at = usize::try_from(*new_account).map_err(|_| UnknownAnswer)?;
                self.answers.new_accounts.get(at).ok_or(UnknownAnswer)?;
                Target::New(at)
            }
        };
        let other_side = ExportTransaction {
            date: Some(one.date),
            amount: Some(-one.amount),
            payment_method,
            becomes: Becomes::Transfer(transfer),
            ..ExportTransaction::default()
        };
        match self.targets.iter_mut().find(|(at, _)| *at == target) {
            Some((_, transactions)) => transactions.push(other_side),
            None => self.targets.push((target, vec![other_side])),
        }
        Ok(Becomes::Transfer(transfer))
    }

    /// IMP-360, IMP-365: the accounts attached; the new ones' names are tried in `book`, which
    /// holds those the migration brings.
    fn investments(
        mut self,
        book: &mut AccountBook,
        today: Date,
    ) -> Result<Vec<Investment>, MigrationError> {
        // Of two new accounts of the same name, the one given last is refused.
        self.targets.sort_unstable_by_key(|(target, _)| *target);
        let mut refusals = Vec::new();
        let mut investments = Vec::new();
        for (target, transactions) in self.targets {
            let (name, account_group) = match target {
                Target::Listed(at) => (self.listed[at].clone(), None),
                Target::New(at) => {
                    let new = &self.answers.new_accounts[at];
                    if let Some(refusal) = name_refused(book, &new.name, today)? {
                        refusals.push(NewAccountRefusal {
                            new_account: place(at),
                            refusal,
                        });
                    }
                    (new.name.clone(), Some(new.account_group.clone()))
                }
            };
            investments.push(Investment {
                export: AccountExport {
                    name,
                    earliest: transactions.iter().filter_map(|t| t.date).min(),
                    transactions,
                },
                account_group,
            });
        }
        if refusals.is_empty() {
            Ok(investments)
        } else {
            Err(MigrationError::NewAccountRefused { refusals })
        }
    }
}

/// IMP-365: why ACC-020 refuses a new account's name; none when the account is created in `book`.
fn name_refused(
    book: &mut AccountBook,
    name: &str,
    today: Date,
) -> Result<Option<Refusal>, MigrationError> {
    // Any account group does: the owner's is looked for when the accounts are planned.
    let Some(group) = book.lists().account_groups.into_iter().next() else {
        let none = AccountsError::not_found(EntityKind::AccountGroup);
        return Err(failed(
            "a new account has no account group to be tried in",
            &none,
        ));
    };
    let account = NewAccount {
        name: name.to_owned(),
        account_group_id: group.account_group_id,
        ..NewAccount::default()
    };
    match book.create_account(account, today) {
        Ok(_) => Ok(None),
        Err(AccountsError::Refused { refusals }) => Ok(refusals.into_iter().next()),
        Err(error) => Err(failed("a new account cannot be tried", &error)),
    }
}
