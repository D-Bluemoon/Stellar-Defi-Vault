import { expect, test } from "@playwright/test";

test("shows English by default", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Stellar DeFi Vault: Deposit");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});

test("shows Spanish with ?lang=es", async ({ page }) => {
  await page.goto("/?lang=es");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Stellar DeFi Vault: Depósito");
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
});

test("falls back to English for an unknown language", async ({ page }) => {
  await page.goto("/?lang=xx");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});
