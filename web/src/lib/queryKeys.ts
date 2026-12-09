export const queryKeys = {
  review: ["review"],
  comments: byGeneration("comments"),
  github: byGeneration("github"),
  file: (generation: number, path: string) =>
    ["file", generation, path] as const,
  lines: (generation: number, path: string, from: number, to: number) =>
    ["lines", generation, path, from, to] as const,
  config: ["config"],
  lenses: ["lenses"],
} as const;

function byGeneration<T extends string>(resource: T) {
  return {
    all: [resource] as const,
    at: (generation: number) => [resource, generation] as const,
  };
}
