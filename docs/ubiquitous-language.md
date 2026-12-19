# Ubiquitous language

The glossary: the domain's terms, one term per concept, shared by the spec and the code.
The code derives its names from them: what it stores, its types, fields and facts, and the
names in its contracts (a command's name, an agent tool's name), every surface's code
included. The glossary holds no translation, and no term enters it because a surface uses
it. The words a person or an agent reads or types (the window's labels and messages, the
command line's verbs, options and messages, the agent's tool descriptions and messages) are
chosen independently of the glossary.

| Term                 | Meaning                                                                                                                                                              |
| -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| owner                | The person whose money Budgeo tracks, and its only user.                                                                                                             |
| account              | A place where the owner's money is held, with its own transactions and balances.                                                                                     |
| account group        | A named group of accounts. It is not an account.                                                                                                                     |
| account group total  | For the real balance and the bank balance each, the sum of that balance over an account group's open accounts not left out of totals. Its derivation is a core rule. |
| overall total        | For the real balance and the bank balance each, the sum of that balance over all open accounts not left out of totals. Its derivation is a core rule.                |
| opening balance      | The balance an account starts with, before its transactions.                                                                                                         |
| open                 | The account state of an account the owner uses.                                                                                                                      |
| closed               | The account state of an account the owner no longer uses: it keeps its transactions and counts in no total.                                                          |
| account state        | Whether the owner still uses an account: open or closed.                                                                                                             |
| position             | Where an account group comes among the account groups, an account among the accounts of its account group, or a category among the categories beside it.             |
| account type         | What kind of account it is: current, savings, deferred-debit card, loan, investment or cash. The list is a core rule.                                                |
| bank                 | The institution that holds an account.                                                                                                                               |
| holder               | A person an account belongs to. A joint account has several.                                                                                                         |
| account number       | The bank's identifier of an account, an IBAN for example.                                                                                                            |
| opening date         | The date at which an account's opening balance holds.                                                                                                                |
| overdraft limit      | How far below zero the bank lets an account go.                                                                                                                      |
| valuation            | What an investment account is worth at a date, as the owner typed it: an amount and that date. An account has one at most.                                           |
| paid-in amount       | What the owner has put into an investment account, less what they took out. Its derivation is a core rule.                                                           |
| left out of totals   | Said of an account the owner keeps out of the account group total and the overall total.                                                                             |
| account details      | An account's account type, bank, holders, account number, note and overdraft limit.                                                                                  |
| account count        | The number of accounts, open or closed, that an account group holds, or that refer to a bank or have a holder. Its derivation is a core rule.                        |
| amount               | A sum of money, in euros.                                                                                                                                            |
| currency             | The money a sum is counted in. Budgeo holds euros; the former software's exports also give francs.                                                                   |
| transaction          | One movement of money in one account.                                                                                                                                |
| transaction date     | The date on which a transaction happens.                                                                                                                             |
| value date           | The date on which the bank applies a transaction.                                                                                                                    |
| transaction status   | Where a transaction stands against the bank: entered, cleared or reconciled.                                                                                         |
| entered              | The transaction status of a transaction not yet checked against the bank.                                                                                            |
| cleared              | The transaction status of a transaction checked against the bank, not yet reconciled.                                                                                |
| reconciled           | The transaction status of a transaction included in a reconciliation.                                                                                                |
| bank statement       | The bank's record of an account's transactions over a period, with its closing balance.                                                                              |
| reconciliation       | Matching an account's cleared transactions with a bank statement, until the cleared balance equals the statement balance.                                            |
| statement balance    | The closing balance a bank statement shows.                                                                                                                          |
| cleared balance      | An account's balance counting its cleared and reconciled transactions. Its derivation is a core rule.                                                                |
| real balance         | An account's balance counting all its transactions. Its derivation is a core rule.                                                                                   |
| bank balance         | An account's balance counting only its reconciled transactions. Its derivation is a core rule.                                                                       |
| income               | Money coming into the owner's accounts from outside them.                                                                                                            |
| expense              | Money going out of the owner's accounts to outside them.                                                                                                             |
| category             | A heading of the category tree, which income and expenses are filed under.                                                                                           |
| category tree        | All categories, each at the top or under a category group. Every category is of one kind: income or expense.                                                         |
| category group       | A category that holds other categories. It is itself a category.                                                                                                     |
| path                 | A category's name preceded by those of the category groups it is under. Its derivation is a core rule.                                                               |
| transaction line     | A part of a transaction's amount, with its own category and note. A transaction has at least one. After "a transaction's", it is written "line".                     |
| split transaction    | A transaction that has several transaction lines.                                                                                                                    |
| payee                | Who the money of a transaction comes from or goes to.                                                                                                                |
| default category     | The category offered for a transaction entered for a payee.                                                                                                          |
| merge                | Joining one payee into another: the transactions of the payee merged then have the other, and the payee merged is deleted.                                           |
| transaction count    | The number of transactions that have a payee, or a payment method. Its derivation is a core rule.                                                                    |
| cheque number        | The number of the cheque a transaction's money moved by.                                                                                                             |
| note                 | What the owner wants to remember about an account, a payee, a transaction or a transaction line.                                                                     |
| transaction order    | The order of an account's transactions, by transaction date. Its derivation is a core rule.                                                                          |
| running balance      | An account's balance just after one of its transactions, in the order of its transactions. Its derivation is a core rule.                                            |
| payment method       | How the money of a transaction moved, for example card, cheque, bank transfer or direct debit. Budgeo creates the first ones; the owner keeps the list.              |
| bank transfer        | A payment method: money sent by the bank to or from an account.                                                                                                      |
| transfer             | A movement of money between two of the owner's accounts, recorded as a transaction in each.                                                                          |
| outgoing transaction | The transaction of a transfer in the account the money left.                                                                                                         |
| incoming transaction | The transaction of a transfer in the account the money entered.                                                                                                      |
| plain transaction    | A transaction in no transfer.                                                                                                                                        |
| former software      | The budgeting software the owner used before Budgeo, whose exports the migration reads.                                                                              |
| migration            | Bringing into an empty Budgeo, once, what the former software's exports hold.                                                                                        |
| preview              | What the migration will bring, given before it writes anything. Its content is a core rule.                                                                          |
| empty                | What Budgeo is when it holds no account and no transaction.                                                                                                          |
| folder               | The place on the owner's computer that holds the former software's exports, which the migration reads.                                                               |
| account export       | The former software's export of one account and its transactions.                                                                                                    |
| account group report | The former software's report that lists each open account under its account group.                                                                                   |
| category report      | The former software's report of the category tree. It lists each category under its kind or its category group.                                                      |
| payee export         | The former software's export of its payees. It gives each payee's note and the category code of its default category.                                                |
| category code        | The former software's number for a category. The payee export gives a payee's default category by this number.                                                       |
| migration result     | What a migration created and refused. Its derivation is a core rule.                                                                                                 |
| candidate            | Another transaction that could be the other side of a transfer. When one is, is a core rule.                                                                         |
| one-sided            | Said of a transaction that the former software marks as a move between two accounts and the migration puts in no transfer. Its derivation is a core rule.            |
| wording              | What identifies a one-sided transaction for its owner, who answers once for all those that share it. Its derivation is a core rule.                                  |
| version              | A numbered release of Budgeo. The owner runs one version; a newer one may be published.                                                                              |
