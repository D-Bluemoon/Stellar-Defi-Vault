"""Unit tests for the static entrypoint authorization check (#1101)."""

import tempfile
import textwrap
import unittest
from pathlib import Path

import check_auth

SRC = textwrap.dedent(
    """
    #[contractimpl]
    impl Vault {
        pub fn deposit(env: Env, user: Address, amount: i128) {
            user.require_auth();
            env.storage().persistent().set(&user, &amount);
        }
        pub fn set_fee(env: Env, admin: Address, fee: u32) {
            Self::require_admin(&env, &admin);
            env.storage().instance().set(&FEE, &fee);
        }
        pub fn balance(env: Env, user: Address) -> i128 {
            // .set( in a comment is ignored
            env.storage().persistent().get(&user).unwrap_or(0)
        }
        pub fn poke(env: Env) {
            env.storage().instance().set(&POKED, &true);
        }
        pub fn sneaky(env: Env, user: Address) {
            env.storage().persistent().remove(&user);
        }
    }

    #[cfg(test)]
    mod mock {
        #[contractimpl]
        impl Mock {
            pub fn set_price(env: Env, p: i128) { env.storage().instance().set(&P, &p); }
        }
    }
    """
)


class CheckAuthTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "src").mkdir()
        (self.root / "docs").mkdir()
        (self.root / "src" / "vault.rs").write_text(SRC)

    def tearDown(self):
        self.tmp.cleanup()

    def allow(self, *entries):
        lines = [f"- `{e}`: reason" for e in entries]
        (self.root / "docs" / "PERMISSIONLESS.md").write_text("\n".join(lines) + "\n")

    def test_flags_only_unauthorized_mutating_functions(self):
        names = [n for _, n, _ in check_auth.scan(self.root)]
        self.assertEqual(names, ["poke", "sneaky"])

    def test_reports_file_and_line(self):
        found = {n: (r, l) for r, n, l in check_auth.scan(self.root)}
        self.assertEqual(found["poke"][0], "src/vault.rs")
        self.assertEqual(found["poke"][1], 16)

    def test_fails_on_unlisted_function(self):
        self.allow("src/vault.rs::poke")
        self.assertEqual(check_auth.main(["--root", str(self.root)]), 1)

    def test_passes_when_all_listed(self):
        self.allow("src/vault.rs::poke", "src/vault.rs::sneaky")
        self.assertEqual(check_auth.main(["--root", str(self.root)]), 0)

    def test_fails_on_stale_allowlist_entry(self):
        self.allow("src/vault.rs::poke", "src/vault.rs::sneaky", "src/vault.rs::deposit")
        self.assertEqual(check_auth.main(["--root", str(self.root)]), 1)


if __name__ == "__main__":
    unittest.main()
