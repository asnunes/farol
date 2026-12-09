import { queryKeys } from "@/lib/queryKeys";
import { useQueryClient } from "@tanstack/react-query";
import { ReadingGeneration } from "@/ReviewQueries";
import { useCallback, useContext, useState } from "react";
import { api } from "@/api";
import type { Range } from "@/review/diff/gaps";

/** The stretches of a file the reader has opened, and the text in them.
 *
 * In memory and no further. What somebody unfolded while reading is where they
 * got to rather than something they decided, and handing it back next session
 * would be deciding on their behalf that they still want it. */
export function useOpened(path: string) {
  const client = useQueryClient();
  const generation = useContext(ReadingGeneration);
  const [opened, setOpened] = useState<Opened[]>([]);

  const open = useCallback(
    async (range: Range) => {
      const { from, to } = range;

      const lines = await client.fetchQuery({
        queryKey: queryKeys.lines(generation, path, from, to),
        queryFn: () => api.lines(path, from, to),
      });

      setOpened((was) =>
        was.some((r) => r.from === from && r.to === to)
          ? was
          : [...was, { ...range, lines }],
      );
    },
    [client, generation, path],
  );

  return { opened, open };
}

export type Opened = Range & { lines: string[] };
