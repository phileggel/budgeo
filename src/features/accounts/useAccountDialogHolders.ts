import { useState } from "react";
import type { AccountLists } from "../../bindings";
import { byName } from "../../ui/lists";

/** The holder field's query, its highlighted choice and the holders it offers (UXC-210). */
export function useAccountDialogHolders({
  lists,
  holders,
  language,
}: {
  lists: AccountLists;
  holders: string[];
  language: string;
}) {
  const [holderQuery, setHolderQuery] = useState("");
  const [highlight, setHighlight] = useState(0);
  const holderName = (id: string) => lists.holders.find((h) => h.holder_id === id)?.name ?? id;
  const others = byName(
    lists.holders.filter((holder) => !holders.includes(holder.holder_id)),
    language,
  );
  const matching = others.filter((holder) =>
    holder.name.toLocaleLowerCase(language).includes(holderQuery.toLocaleLowerCase(language)),
  );
  return { holderQuery, setHolderQuery, highlight, setHighlight, holderName, others, matching };
}
