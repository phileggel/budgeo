import { useMutation, useQuery } from "@tanstack/react-query";
import { useCallback, useMemo } from "react";
import type { CategoryNode, PayeeId, PayeeSummary, PayeesError, PayeeValues } from "../../bindings";
import { queryKeys } from "../shared/queries";
import { payeesGateway } from "./gateway";
import { deleteFailure, type PayeeFailure, type PayeeField, payeeRefusals } from "./presenter";

export type PayeesState =
  | { status: "loading" }
  | { status: "failed" }
  | { status: "ready"; payees: PayeeSummary[]; nodes: CategoryNode[] };

/**
 * The payees and the category tree of the view `payees`, from the window's cache (PYV-010,
 * ADR-002): the core's changes mark them stale, and they are read again.
 */
export function usePayees(): { state: PayeesState; reload: () => Promise<void> } {
  const payees = useQuery({ queryKey: queryKeys.payees.all, queryFn: payeesGateway.getPayees });
  const nodes = useQuery({
    queryKey: queryKeys.categories.all,
    queryFn: payeesGateway.getCategories,
  });

  const reload = useCallback(async () => {
    await Promise.all([payees.refetch(), nodes.refetch()]);
  }, [payees.refetch, nodes.refetch]);

  let state: PayeesState;
  if (payees.data && nodes.data) {
    state = { status: "ready", payees: payees.data, nodes: nodes.data };
  } else if (payees.isError || nodes.isError) {
    state = { status: "failed" };
  } else {
    state = { status: "loading" };
  }
  return { state, reload };
}

/** What saving the payee dialog gave: the payee saved, or each refused field's message key. */
export type PayeeSaveResult =
  | { saved: true; id: PayeeId }
  | { saved: false; refusals: Partial<Record<PayeeField, string>> | null };

/**
 * The view's changes to payees (PYV-040, PYV-070, PYV-090), each a mutation resolving to its
 * result; the core's changes then bring the view up to date (ADR-002).
 */
export function usePayeeWrites() {
  const create = useMutation({
    mutationFn: (values: PayeeValues) => payeesGateway.createPayee(values),
  }).mutateAsync;
  const change = useMutation({
    mutationFn: (args: { id: PayeeId; values: PayeeValues }) =>
      payeesGateway.changePayee(args.id, args.values),
  }).mutateAsync;
  const merge = useMutation({
    mutationFn: (args: { id: PayeeId; keptId: PayeeId }) =>
      payeesGateway.mergePayee(args.id, args.keptId),
  }).mutateAsync;
  const remove = useMutation({
    mutationFn: (id: PayeeId) => payeesGateway.deletePayee(id),
  }).mutateAsync;
  return useMemo(
    () => ({
      /** Creates a payee (`id` absent) or changes one (PYV-040). */
      save: async (id: PayeeId | undefined, values: PayeeValues): Promise<PayeeSaveResult> => {
        try {
          if (id) {
            await change({ id, values });
            return { saved: true, id };
          }
          return { saved: true, id: await create(values) };
        } catch (error) {
          return { saved: false, refusals: payeeRefusals(error as PayeesError) };
        }
      },
      /** Merges a payee into the one kept (PYV-070); null when made, else UXC-280. */
      merge: (id: PayeeId, keptId: PayeeId): Promise<PayeeFailure | null> =>
        merge({ id, keptId }).then(
          () => null,
          () => ({ key: "conventions.changeFailed" }),
        ),
      /** Deletes a payee (PYV-090); null when made, else its message (PYV-210, UXC-280). */
      remove: (id: PayeeId, name: string): Promise<PayeeFailure | null> =>
        remove(id).then(
          () => null,
          (error) => deleteFailure(error as PayeesError, name),
        ),
    }),
    [create, change, merge, remove],
  );
}
