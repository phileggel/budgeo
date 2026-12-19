//! What the migration says: how far it has gone, what it brought and what it refused (IMP-130 to
//! IMP-140).

use serde::Serialize;
use specta::Type;

/// A count or a position as the window reads it, the greatest one it can past that.
pub(super) fn count_of(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Why an account export, an account, an account group, a category or a payee was refused
/// (IMP-030, IMP-060, IMP-090, IMP-160, IMP-180, IMP-300).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum MigrationRefusalReason {
    Unreadable {
        line: u32,
    },
    /// The file could not be read at all.
    FileUnreadable,
    NotAnAccountExport,
    NameRepeated,
    /// An account export one of whose transactions cannot be brought: the line where the first
    /// such transaction starts (IMP-300).
    InvalidTransaction {
        line: u32,
    },
    NameEmpty,
    NameTooLong,
    /// An account of a refused account group (IMP-090).
    AccountGroupRefused,
    /// A category of the report whose name an earlier one has (IMP-160).
    CategoryNameRepeated,
    /// A category below level 4 (IMP-160).
    TooDeep,
    /// A category under a refused one (IMP-160).
    CategoryGroupRefused,
    /// A payee of the export whose name an earlier one has (IMP-180).
    PayeeNameRepeated,
    /// A payee's note past 2,000 characters (IMP-180).
    NoteTooLong,
}

/// One thing the migration refused: an account export by its own name (IMP-040), or an account, an
/// account group, a category or a payee by its name, as read; a payee whose name is empty also
/// by its line (IMP-135).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct MigrationRefusal {
    pub what: String,
    pub at: Option<MigrationLine>,
    pub reason: MigrationRefusalReason,
}

/// Where a refused payee is: its line in its file, from 1 (IMP-135).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "file", rename_all = "snake_case")]
pub enum MigrationLine {
    PayeeExport { line: u32 },
}

impl MigrationRefusal {
    /// An account export, an account, an account group or a category refused: named by its name
    /// alone.
    pub(super) fn named(what: String, reason: MigrationRefusalReason) -> Self {
        Self {
            what,
            at: None,
            reason,
        }
    }

    /// A payee refused: by its line too when its name is empty (IMP-135).
    pub(super) fn placed(
        what: String,
        line: MigrationLine,
        reason: MigrationRefusalReason,
    ) -> Self {
        let at = what.trim().is_empty().then_some(line);
        Self { what, at, reason }
    }
}

/// The migration result (IMP-130).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
pub struct MigrationResult {
    /// The accounts created, open or closed.
    pub accounts_created: u32,
    /// The names of those that are investment accounts (IMP-360).
    pub investments: Vec<String>,
    /// Those of them in To sort, closed (IMP-080).
    pub accounts_to_sort: u32,
    /// The account groups that hold an account created.
    pub account_groups: u32,
    pub categories_created: u32,
    pub payees_created: u32,
    pub transactions_created: u32,
    /// IMP-310, IMP-320, IMP-360, IMP-390.
    pub transfers_created: u32,
    /// The transactions marked as a move between two accounts that became an expense or
    /// an income (IMP-370).
    pub moves_left_plain: u32,
    pub refused: Vec<MigrationRefusal>,
}

/// How far the preview or the migration has gone: account exports gone through, of how many
/// (IMP-140).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub struct MigrationProgress {
    pub done: u32,
    pub count: u32,
}
