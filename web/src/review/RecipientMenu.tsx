import { useContext, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { DropdownMenu } from "@/components/ui/dropdown-menu";
import { OpenAgentSettings, type Destination } from "@/hooks/useRecipients";
import { useSessionConnection } from "@/hooks/useSessionConnection";
import { ConnectSession } from "./ConnectSession";
import { RecipientMenuContent } from "./RecipientMenuContent";
import { RecipientMenuTrigger } from "./RecipientMenuTrigger";

export function RecipientMenu({
  choice,
  disabled,
  children,
}: RecipientMenuProps) {
  const open = useContext(OpenAgentSettings);
  const configure = open ? () => open("providers") : undefined;
  const { connecting, connect, close } = useSessionConnection(choice);

  if (!choice.selected && !configure && !children) return null;
  if (!choice.selected && !connect && !children)
    return (
      <Button size="xs" variant="outline" onClick={configure}>
        Configure providers
      </Button>
    );

  return (
    <>
      <DropdownMenu>
        <RecipientMenuTrigger selected={choice.selected} disabled={disabled} />
        <RecipientMenuContent
          choice={choice}
          onConnect={connect}
          onConfigure={configure}
        >
          {children}
        </RecipientMenuContent>
      </DropdownMenu>
      {connecting && <ConnectSession onClose={close} />}
    </>
  );
}

type RecipientMenuProps = {
  choice: Destination;
  disabled?: boolean;
  children?: ReactNode;
};
