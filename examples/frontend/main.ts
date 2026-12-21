import { AlbedoModule } from "@creit.tech/stellar-wallets-kit/modules/albedo";
import { LobstrModule } from "@creit.tech/stellar-wallets-kit/modules/lobstr";
import { VarialModule } from "@creit.tech/stellar-wallets-kit/modules/varial";
import { xBullModule } from "@creit.tech/stellar-wallets-kit/modules/xbull";
import { StellarWalletsKit } from "@creit.tech/stellar-wallets-kit/sdk";
import { Keypair, Networks, StrKey, Transaction, TransactionBuilder } from "@stellar/stellar-sdk";
import { t, translatePage } from "./i18n";
import { buildAndSubmitDeposit } from "./sponsor-mode";

const passphrase = import.meta.env.VITE_STELLAR_NETWORK_PASSPHRASE?.trim() || Networks.TESTNET;
const rpcUrl = import.meta.env.VITE_STELLAR_RPC_URL?.trim() ||
  (passphrase === Networks.TESTNET ? "https://soroban-testnet.stellar.org" : "");
const wallet = document.querySelector<HTMLButtonElement>("#wallet")!;
const walletAddress = document.querySelector("#wallet-address")!;
const deposit = document.querySelector<HTMLButtonElement>("#deposit")!;
const form = document.querySelector<HTMLFormElement>("#deposit-form")!;
const contract = document.querySelector<HTMLInputElement>("#contract-id")!;
const input = document.querySelector<HTMLInputElement>("#amount")!;
const sponsor = document.querySelector<HTMLInputElement>("#sponsor-mode-toggle")!;
const sponsorRow = document.querySelector<HTMLElement>("#sponsor-url-row")!;
const sponsorUrl = document.querySelector<HTMLInputElement>("#sponsor-url")!;
const status = document.querySelector("#status")!;
let address: string | undefined;

translatePage();

StellarWalletsKit.init({ modules: [new VarialModule(), new LobstrModule(), new xBullModule(), new AlbedoModule()] });
const moduleNetwork = Object.values(Networks).find((network) => network === passphrase);
if (moduleNetwork) StellarWalletsKit.setNetwork(moduleNetwork);

async function assertWalletNetwork() {
  // Some wallets accept the requested network at signing time but have no network getter.
  if (!StellarWalletsKit.selectedModule.getNetwork) return;
  const current = await StellarWalletsKit.getNetwork().catch((error: unknown) => {
    if (error && typeof error === "object" && "code" in error && error.code === -3 &&
        "message" in error && typeof error.message === "string" && error.message.includes("getNetwork")) {
      return undefined;
    }
    throw error;
  });
  if (current && current.networkPassphrase !== passphrase) {
    throw new Error(t("error.walletNetwork"));
  }
}

wallet.addEventListener("click", async () => {
  wallet.disabled = deposit.disabled = true;
  address = undefined;
  walletAddress.textContent = "";
  status.textContent = "";
  try {
    const connected = await StellarWalletsKit.authModal();
    await assertWalletNetwork();
    address = connected.address;
    walletAddress.textContent = address;
  } catch (error) {
    status.textContent = error instanceof Error ? error.message : t("error.walletConnect");
  } finally {
    wallet.textContent = address ? t("wallet.change") : t("wallet.connect");
    wallet.disabled = false;
    deposit.disabled = !address;
  }
});

sponsor.addEventListener("change", () => {
  sponsorRow.hidden = !sponsor.checked;
  sponsorUrl.required = sponsor.checked;
});

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (!address) return;
  const user = address;
  const contractId = contract.value.trim();
  const amount = BigInt(input.value);
  if (!rpcUrl || !moduleNetwork) {
    status.textContent = t("error.network");
    return;
  }
  if (!StrKey.isValidContract(contractId) || amount <= 0n || amount >= 2n ** 127n) {
    status.textContent = t("error.input");
    return;
  }
  wallet.disabled = deposit.disabled = true;
  status.textContent = t("status.preparing");
  try {
    await assertWalletNetwork();
    const result = await buildAndSubmitDeposit({
      contractId, userPublicKey: user, amount, rpcUrl, networkPassphrase: passphrase,
      sponsorshipMode: sponsor.checked ? "fee-bump" : "none",
      sponsorEndpoint: sponsor.checked ? sponsorUrl.value.trim() : undefined,
      async signTransaction(unsignedXdr) {
        status.textContent = t("status.approve");
        const { signedTxXdr } = await StellarWalletsKit.signTransaction(unsignedXdr, {
          address: user, networkPassphrase: passphrase,
        }).catch(() => { throw new Error(t("error.declined")); });
        const unsigned = TransactionBuilder.fromXdr(unsignedXdr, passphrase);
        const signed = TransactionBuilder.fromXdr(signedTxXdr, passphrase);
        const expectedHash = unsigned.hash();
        const signer = Keypair.fromPublicKey(user);
        if (!(signed instanceof Transaction) ||
            !signed.hash().every((byte, index) => byte === expectedHash[index]) ||
            !signed.signatures.some((signature) => signer.verify(expectedHash, signature.signature))) {
          throw new Error(t("error.mismatch"));
        }
        status.textContent = t("status.submitting");
        return signedTxXdr;
      },
    });
    status.textContent = t("status.submitted", { hash: result.hash });
  } catch (error) {
    status.textContent = error instanceof Error ? error.message : t("error.deposit");
  } finally {
    wallet.disabled = deposit.disabled = false;
  }
});
