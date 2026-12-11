import { LoaderCircle } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import { Button } from "./button";

export function LoadingButton({
  loading,
  loadingLabel,
  disabled,
  children,
  ...props
}: LoadingButtonProps) {
  return (
    <Button {...props} disabled={disabled || loading} aria-busy={loading}>
      {loading ? (
        <>
          <LoaderCircle
            aria-hidden="true"
            className="size-3.5 motion-safe:animate-spin"
          />
          {loadingLabel}
        </>
      ) : (
        children
      )}
    </Button>
  );
}

type LoadingButtonProps = Omit<ComponentProps<typeof Button>, "asChild"> & {
  loading: boolean;
  loadingLabel?: ReactNode;
};
