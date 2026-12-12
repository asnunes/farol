import { useQuery } from "@tanstack/react-query";
import { api } from "@/api";
import type { Login } from "@/wire/Login";

export function useProviderLogins(enabled: boolean) {
  return useQuery({
    queryKey: ["provider-logins"],
    queryFn: api.providerLogins,
    enabled,
    staleTime: 0,
    refetchOnWindowFocus: true,
  });
}

export function loginLabel(login?: Login) {
  if (login === "signed-in") return "Signed in";
  if (login === "signed-out") return "Sign in required";

  return "Sign-in unverified";
}
