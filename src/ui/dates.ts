/** Formats a `YYYY-MM-DD` date in the interface's language, day, month and year in figures. */
export function dateFormatter(language: string): (date: string) => string {
  const format = new Intl.DateTimeFormat(language, {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    timeZone: "UTC",
  });
  return (date) => {
    const [year, month, day] = date.split("-").map(Number);
    return format.format(new Date(Date.UTC(year, month - 1, day)));
  };
}
