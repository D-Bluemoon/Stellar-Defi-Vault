import { describe, expect, it, vi } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import { createElement, type ReactNode } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { VaultProvider, useDeposit, usePendingReward, usePoolConfig, usePosition, useClaim, useWithdraw } from "./index";
import type { VaultClient } from "./types";

function mockClient(over: Partial<VaultClient> = {}): VaultClient {
  return {
    getPosition: vi.fn(async () => ({ shares: 10n, assets: 12n })),
    getPoolConfig: vi.fn(async () => ({ rewardRate: 5n, feeBps: 100, minStake: 1n })),
    getPendingReward: vi.fn(async () => 7n),
    simulate: vi.fn(async () => {}),
    signAndSubmit: vi.fn(async () => ({ hash: "abc" })),
    waitForConfirmation: vi.fn(async () => {}),
    ...over,
  };
}

function wrapper(client: VaultClient) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return ({ children }: { children: ReactNode }) =>
    createElement(QueryClientProvider, { client: qc }, createElement(VaultProvider, { client, children }));
}

describe("read hooks", () => {
  it("usePosition", async () => {
    const { result } = renderHook(() => usePosition("GUSER"), { wrapper: wrapper(mockClient()) });
    await waitFor(() => expect(result.current.data).toEqual({ shares: 10n, assets: 12n }));
  });
  it("usePoolConfig", async () => {
    const { result } = renderHook(() => usePoolConfig(), { wrapper: wrapper(mockClient()) });
    await waitFor(() => expect(result.current.data?.feeBps).toBe(100));
  });
  it("usePendingReward", async () => {
    const { result } = renderHook(() => usePendingReward("GUSER"), { wrapper: wrapper(mockClient()) });
    await waitFor(() => expect(result.current.data).toBe(7n));
  });
  it("does not fetch without a user", () => {
    const c = mockClient();
    renderHook(() => usePosition(undefined), { wrapper: wrapper(c) });
    expect(c.getPosition).not.toHaveBeenCalled();
  });
});

describe("transaction hooks", () => {
  it("deposit reaches confirmed", async () => {
    const c = mockClient();
    const { result } = renderHook(() => useDeposit(), { wrapper: wrapper(c) });
    expect(result.current.status).toBe("idle");
    await act(async () => { await result.current.execute([100n]); });
    expect(result.current.status).toBe("confirmed");
    expect(c.simulate).toHaveBeenCalledWith("deposit", [100n]);
  });
  it("claim and withdraw use their methods", async () => {
    const c = mockClient();
    const a = renderHook(() => useClaim(), { wrapper: wrapper(c) });
    const b = renderHook(() => useWithdraw(), { wrapper: wrapper(c) });
    await act(async () => { await a.result.current.execute([]); await b.result.current.execute([5n]); });
    expect(c.signAndSubmit).toHaveBeenCalledWith("claim", []);
    expect(c.signAndSubmit).toHaveBeenCalledWith("withdraw", [5n]);
  });
  it("simulation failure sets failed and skips signing", async () => {
    const c = mockClient({ simulate: vi.fn(async () => { throw new Error("sim"); }) });
    const { result } = renderHook(() => useDeposit(), { wrapper: wrapper(c) });
    await act(async () => { await result.current.execute([1n]).catch(() => {}); });
    expect(result.current.status).toBe("failed");
    expect(c.signAndSubmit).not.toHaveBeenCalled();
  });
  it("confirmation failure sets failed", async () => {
    const c = mockClient({ waitForConfirmation: vi.fn(async () => { throw new Error("tx failed"); }) });
    const { result } = renderHook(() => useDeposit(), { wrapper: wrapper(c) });
    await act(async () => { await result.current.execute([1n]).catch(() => {}); });
    expect(result.current.status).toBe("failed");
  });
});
