# Playground

Minimal usage example (a Storybook-style playground without extra tooling):

```tsx
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { VaultProvider, usePosition, useDeposit } from "@stellar-defi-vault/react";

const qc = new QueryClient();

function Panel({ user }: { user: string }) {
  const { data } = usePosition(user);
  const deposit = useDeposit();
  return (
    <div>
      <p>Shares: {data?.shares.toString()}</p>
      <button onClick={() => deposit.execute([100_0000000n])}>Deposit ({deposit.status})</button>
    </div>
  );
}

export const App = ({ client }) => (
  <QueryClientProvider client={qc}>
    <VaultProvider client={client}><Panel user="G..." /></VaultProvider>
  </QueryClientProvider>
);
```
