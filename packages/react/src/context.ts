import { createContext, createElement, useContext, type ReactNode } from "react";
import type { VaultClient } from "./types";

const VaultContext = createContext<VaultClient | null>(null);

export function VaultProvider({ client, children }: { client: VaultClient; children: ReactNode }) {
  return createElement(VaultContext.Provider, { value: client }, children);
}

export function useVaultClient(): VaultClient {
  const c = useContext(VaultContext);
  if (!c) throw new Error("useVaultClient must be used inside <VaultProvider>");
  return c;
}
