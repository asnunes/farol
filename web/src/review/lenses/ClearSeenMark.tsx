import type { LensView } from "@/api";

export function ClearSeenMark({ lens, onSeen, className }: ClearSeenMarkProps) {
  if (!lens.canRemoveSeenMark || lens.seen) return null;

  return (
    <button className={className} onClick={() => onSeen(lens, false)}>
      Clear previous seen mark
    </button>
  );
}

type ClearSeenMarkProps = {
  lens: LensView;
  onSeen: (lens: LensView, seen: boolean) => void;
  className: string;
};
