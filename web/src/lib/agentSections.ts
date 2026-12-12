import type { AgentDomain } from "@/wire/AgentDomain";
export const agentSections: Record<AgentDomain | "providers", string> = {
  providers: "Providers",
  ask: "Ask",
  "pull-request": "Generate PR",
  "review-comment": "Generate review comment",
};
