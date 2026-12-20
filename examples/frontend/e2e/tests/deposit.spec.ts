import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
});

test("deposit stays disabled until a wallet is connected", async ({ page }) => {
  await expect(page.getByRole("button", { name: "Connect wallet" })).toBeEnabled();
  await expect(page.getByRole("button", { name: "Deposit", exact: true })).toBeDisabled();
});

test("the relayer field only shows for sponsored deposits", async ({ page }) => {
  const sponsor = page.getByLabel(/Sponsor fees via Fee-Bump Relayer/);
  const relayerUrl = page.getByLabel("Sponsor Relayer URL");
  await expect(relayerUrl).toBeHidden();
  await sponsor.check();
  await expect(relayerUrl).toBeVisible();
  await sponsor.uncheck();
  await expect(relayerUrl).toBeHidden();
});

test("the amount defaults to a whole number of base units", async ({ page }) => {
  await expect(page.getByLabel(/Amount/)).toHaveValue("10000000");
});
