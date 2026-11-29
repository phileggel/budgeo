import { useMutation, useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import type { CategoriesError, CategoryId, CategoryNode, Place } from "../../bindings";
import { queryKeys } from "../shared/queries";
import { categoriesGateway } from "./gateway";
import { categoryFailure } from "./presenter";

export type CategoriesState =
  | { status: "loading" }
  | { status: "failed" }
  | { status: "ready"; nodes: CategoryNode[] };

/** The category tree, from the window's cache; the core's changes mark it stale (ADR-002). */
export function useCategories(): { state: CategoriesState; reload: () => Promise<void> } {
  const query = useQuery({
    queryKey: queryKeys.categories.all,
    queryFn: categoriesGateway.getCategories,
  });
  const state: CategoriesState = query.data
    ? { status: "ready", nodes: query.data }
    : query.isError
      ? { status: "failed" }
      : { status: "loading" };
  return {
    state,
    reload: async () => {
      await query.refetch();
    },
  };
}

/** A change refused: its message key and values; null when it was made. */
export type CategoryFailure = { key: string; values?: Record<string, string | number> } | null;

/**
 * The view's changes to categories (CTV-070 to CTV-210), each a mutation resolving to null when
 * made (or the new category's identity), or to its message.
 */
export function useCategoryWrites() {
  const create = useMutation({
    mutationFn: (args: { name: string; place: Place }) =>
      categoriesGateway.createCategory(args.name, args.place),
  }).mutateAsync;
  const rename = useMutation({
    mutationFn: (args: { id: CategoryId; name: string }) =>
      categoriesGateway.renameCategory(args.id, args.name),
  }).mutateAsync;
  const reorder = useMutation({
    mutationFn: (args: { id: CategoryId; position: number }) =>
      categoriesGateway.reorderCategory(args.id, args.position),
  }).mutateAsync;
  const move = useMutation({
    mutationFn: (args: { id: CategoryId; place: Place }) =>
      categoriesGateway.moveCategory(args.id, args.place),
  }).mutateAsync;
  const remove = useMutation({
    mutationFn: (id: CategoryId) => categoriesGateway.deleteCategory(id),
  }).mutateAsync;
  return useMemo(() => {
    const made = (run: Promise<unknown>, name: string): Promise<CategoryFailure> =>
      run.then(
        () => null,
        (error) => categoryFailure(error as CategoriesError, name),
      );
    return {
      create: (
        name: string,
        place: Place,
      ): Promise<{ made: true; id: CategoryId } | { made: false; failure: CategoryFailure }> =>
        create({ name, place }).then(
          (id) => ({ made: true as const, id }),
          (error) => ({
            made: false as const,
            failure: categoryFailure(error as CategoriesError, name),
          }),
        ),
      rename: (id: CategoryId, name: string) => made(rename({ id, name }), name),
      reorder: (id: CategoryId, position: number, name: string) =>
        made(reorder({ id, position }), name),
      move: (id: CategoryId, place: Place, name: string) => made(move({ id, place }), name),
      remove: (id: CategoryId, name: string) => made(remove(id), name),
    };
  }, [create, rename, reorder, move, remove]);
}
