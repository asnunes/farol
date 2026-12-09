import { useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "@/api";
import { said } from "@/lib/utils";
import type { AuthoringView } from "@/wire/AuthoringView";
import type { AuthoringLens } from "@/wire/AuthoringLens";
import type { AuthoringHighlight } from "@/wire/AuthoringHighlight";
import type { CatalogDraft } from "@/wire/CatalogDraft";

export function useAuthoring(enabled: boolean) {
  const client = useQueryClient();

  const query = useQuery({
    queryKey: ["authoring"],
    queryFn: api.authoring,
    enabled,
  });

  const [drafts, setDrafts] = useState<CatalogDraft[]>([]);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [notice, setNotice] = useState("");
  const [ids, setIds] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState(false);
  const sequence = useRef(0);

  const saved = query.data;

  const configuration: Configuration = {
    lenses: [...(saved?.lenses ?? [])],
    highlights: [...(saved?.highlights ?? [])],
  };

  for (const { key, change } of drafts) {
    if (change.kind === "remove-lens") {
      configuration.lenses = configuration.lenses.filter(
        (l) => l.id !== change.id,
      );
      continue;
    }
    if (change.kind === "remove-highlight") {
      configuration.highlights = configuration.highlights.filter(
        (h) => h.id !== change.id,
      );
      continue;
    }
    if (change.kind === "add-lens" || change.kind === "edit-lens") {
      const id = change.kind === "add-lens" ? key : change.id;
      const { kind: _kind, ...fields } = change;
      const lens = { ...fields, id };
      const at = configuration.lenses.findIndex((l) => l.id === lens.id);

      if (at < 0) configuration.lenses.push(lens);
      else configuration.lenses[at] = lens;
    } else {
      const id = change.kind === "add-highlight" ? key : change.id;
      const { kind: _kind, ...fields } = change;
      const highlight = { ...fields, id };

      const at = configuration.highlights.findIndex(
        (h) => h.id === highlight.id,
      );

      if (at < 0) configuration.highlights.push(highlight);
      else configuration.highlights[at] = highlight;
    }
  }

  function set(draft: CatalogDraft) {
    setDrafts((previous) => [
      ...previous.filter((d) => d.key !== draft.key),
      draft,
    ]);
    setNotice("");
    setErrors((previous) => {
      const next = { ...previous };

      delete next[draft.key];

      return next;
    });
  }

  function unset(id: string) {
    setDrafts((previous) => previous.filter((d) => d.key !== id));
    setErrors((previous) => {
      const next = { ...previous };

      delete next[id];

      return next;
    });
    setNotice("");
  }

  function lens(value: ConfiguredLens) {
    const { id, title, prompt, group, enabled, highlights } = value;
    const original = saved?.lenses.find((l) => l.id === id);

    if (
      original &&
      JSON.stringify(original) ===
        JSON.stringify({ id, title, group, prompt, enabled, highlights })
    ) {
      unset(id);

      return;
    }

    const exists = !!original;

    set({
      key: id,
      change: exists
        ? { kind: "edit-lens", id, title, prompt, group, enabled, highlights }
        : { kind: "add-lens", title, prompt, group, enabled, highlights },
    });
  }

  function highlight(value: ConfiguredHighlight) {
    const { id, title, prompt, collapsed } = value;
    const original = saved?.highlights.find((h) => h.id === id);

    if (
      original &&
      JSON.stringify(original) ===
        JSON.stringify({ id, title, prompt, collapsed })
    ) {
      unset(id);

      return;
    }

    const exists = !!original;

    set({
      key: id,
      change: exists
        ? { kind: "edit-highlight", id, title, prompt, collapsed }
        : { kind: "add-highlight", title, prompt, collapsed },
    });
  }

  function add(kind: "lens" | "highlight") {
    const id = `new-${kind}-${++sequence.current}`;

    if (kind === "lens")
      lens({
        id,
        title: "",
        prompt: "",
        group: "block",
        enabled: true,
        highlights: [],
      });
    else highlight({ id, title: "", prompt: "", collapsed: true });

    return id;
  }

  function remove(kind: "lens" | "highlight", id: string) {
    const exists =
      kind === "lens"
        ? saved?.lenses.some((l) => l.id === id)
        : saved?.highlights.some((h) => h.id === id);

    if (!exists) {
      unset(id);

      return;
    }
    set({
      key: id,
      change:
        kind === "lens"
          ? { kind: "remove-lens", id }
          : { kind: "remove-highlight", id },
    });
  }

  async function save() {
    setSaving(true);
    const submitted = drafts;

    try {
      const result = await api.saveAuthoring(submitted);

      client.setQueryData(["authoring"], result.resource);
      setErrors(result.errors);
      setIds((previous) => ({ ...previous, ...result.created }));
      setDrafts((previous) =>
        previous
          .filter((d) => !submitted.includes(d) || d.key in result.errors)
          .map((d) => {
            const change = d.change;

            if (change.kind !== "add-lens" && change.kind !== "edit-lens")
              return d;

            return {
              ...d,
              change: {
                ...change,
                highlights: change.highlights.map((h) => ({
                  ...h,
                  highlightId: result.created[h.highlightId] ?? h.highlightId,
                })),
              },
            };
          }),
      );
      setNotice(
        result.warning ??
          (Object.keys(result.errors).length
            ? "Some changes need correction."
            : "Configuration saved."),
      );

      return result.created;
    } catch (error) {
      setNotice(said(error));

      return {};
    } finally {
      setSaving(false);
    }
  }

  function discard() {
    setDrafts([]);
    setErrors({});
    setNotice("");
  }

  return {
    configuration,
    saved,
    ids,
    drafts,
    errors,
    notice,
    saving,
    error: query.error?.message,
    loading: query.isPending,
    lens,
    highlight,
    add,
    remove,
    save,
    discard,
    count: drafts.length,
  };
}

export type Configuration = Pick<AuthoringView, "lenses" | "highlights">;
export type ConfiguredLens = AuthoringLens;
export type ConfiguredHighlight = AuthoringHighlight;
export type Authoring = ReturnType<typeof useAuthoring>;

export type { LensGroup } from "@/wire/LensGroup";
