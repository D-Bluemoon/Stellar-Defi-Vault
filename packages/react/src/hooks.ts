import { useCallback, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useVaultClient } from "./context";
import type { TxResult, TxStatus } from "./types";

/** Sensible refetch intervals (ms). Config changes rarely; balances more often. */
export const REFETCH = { position: 15_000, poolConfig: 60_000, pendingReward: 10_000 } as const;

export function usePosition(user: string | undefined) {
  const client = useVaultClient();
  return useQuery({
    queryKey: ["vault", "position", user],
    queryFn: () => client.getPosition(user as string),
    enabled: !!user,
    refetchInterval: REFETCH.position,
  });
}

export function usePoolConfig() {
  const client = useVaultClient();
  return useQuery({
    queryKey: ["vault", "poolConfig"],
    queryFn: () => client.getPoolConfig(),
    refetchInterval: REFETCH.poolConfig,
  });
}

export function usePendingReward(user: string | undefined) {
  const client = useVaultClient();
  return useQuery({
    queryKey: ["vault", "pendingReward", user],
    queryFn: () => client.getPendingReward(user as string),
    enabled: !!user,
    refetchInterval: REFETCH.pendingReward,
  });
}

function useVaultTx(method: "deposit" | "claim" | "withdraw") {
  const client = useVaultClient();
  const qc = useQueryClient();
  const [status, setStatus] = useState<TxStatus>("idle");

  const mutation = useMutation<TxResult, Error, bigint[]>({
    mutationFn: async (args) => {
      try {
        setStatus("simulating");
        await client.simulate(method, args);
        setStatus("awaiting-signature");
        const res = await client.signAndSubmit(method, args);
        setStatus("submitted");
        await client.waitForConfirmation(res.hash);
        setStatus("confirmed");
        return res;
      } catch (e) {
        setStatus("failed");
        throw e;
      }
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: ["vault"] }),
  });

  const reset = useCallback(() => {
    setStatus("idle");
    mutation.reset();
  }, [mutation]);

  return { status, error: mutation.error, data: mutation.data, execute: mutation.mutateAsync, reset };
}

export const useDeposit = () => useVaultTx("deposit");
export const useClaim = () => useVaultTx("claim");
export const useWithdraw = () => useVaultTx("withdraw");
