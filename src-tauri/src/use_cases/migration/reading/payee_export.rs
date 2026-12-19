//! Reading the payee export, a CSV file.

/// One payee of the payee export, in its order (IMP-170).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExportPayee {
    pub name: String,
    /// None when its note is blank.
    pub note: Option<String>,
    /// The category code of its default category; none when it has none.
    pub code: Option<String>,
    /// The line where its row starts, from 1 (IMP-135).
    pub line: u32,
}

/// The payee export's payees, in its order; none when its text cannot be read (IMP-020): a
/// quote left open, or a row whose fields are not as many as the first line's columns. Its
/// fields are separated by `;`; a field in double quotes holds `;`, line breaks and `""`
/// for a quote. A payee's name is the column `Lib`, its note `Rmq` (none without the column),
/// its category code `Rub`.
pub(crate) fn read_payee_export(text: &str) -> Option<Vec<ExportPayee>> {
    let mut rows = csv_rows(text)?.into_iter();
    let (_, columns) = rows.next()?;
    let at = |name: &str| columns.iter().position(|c| c.trim() == name);
    let (name, note, code) = (at("Lib")?, at("Rmq"), at("Rub")?);
    let filled = |field: &str| Some(field.trim().to_owned()).filter(|f| !f.is_empty());
    rows.filter(|(_, row)| !(row.len() == 1 && row[0].trim().is_empty()))
        .map(|(line, mut row)| {
            (row.len() == columns.len()).then(|| ExportPayee {
                note: note
                    .map(|at| std::mem::take(&mut row[at]))
                    .filter(|n| !n.trim().is_empty()),
                code: filled(&row[code]),
                name: std::mem::take(&mut row[name]),
                line,
            })
        })
        .collect()
}

/// The rows of a CSV text, each the line it starts on (from 1) and its fields; none when a
/// quote is left open.
fn csv_rows(text: &str) -> Option<Vec<(u32, Vec<String>)>> {
    let mut rows = Vec::new();
    // The line being read, and the one the row being read starts on.
    let (mut line, mut row_line): (u32, u32) = (1, 1);
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    // Whether the row being read has begun: a row of one quoted empty field still counts.
    let mut started = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        started = c != '\n';
        if c == '\n' {
            line = line.saturating_add(1);
        }
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') if field.is_empty() => quoted = true,
            (false, ';') => row.push(std::mem::take(&mut field)),
            (false, '\r') if chars.peek() == Some(&'\n') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push((row_line, std::mem::take(&mut row)));
                row_line = line;
            }
            (false, c) => field.push(c),
        }
    }
    if quoted {
        return None;
    }
    if started || !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push((row_line, row));
    }
    Some(rows)
}

/// Whether a text is the payee export: its first line names the columns `Code`, `Lib` and
/// `Rub`, separated by `;`, each in double quotes or not.
pub(crate) fn is_payee_export(text: &str) -> bool {
    let columns: Vec<&str> = text
        .lines()
        .next()
        .unwrap_or_default()
        .split(';')
        .map(|column| column.trim().trim_matches('"'))
        .collect();
    ["Code", "Lib", "Rub"]
        .iter()
        .all(|column| columns.contains(column))
}

#[cfg(test)]
#[path = "payee_export_tests.rs"]
mod tests;
