# Operational Continuity Plan

This plan removes single-person dependencies for operation and maintenance.
It does not contain secrets. Account names and private contact details belong in
the approved password manager/operations record named below.

## Control requirements

The project must always maintain:

- **At least two GitHub organization owners.** No more than one owner may use
  the same email account, password manager, or recovery phone.
- **At least two independent guardian signers.** The contract guardian set
  must contain at least two signers controlled by different people and custody
  locations.
- **No single person** may hold enough signer weights to reach an admin or
  guardian threshold alone.
- **One active maintainer plus one named backup** for every owner, registry,
  domain, RPC, monitoring, and release account.

If any minimum is lost, it is a continuity incident. Restore the minimum before
making unrelated staffing or routine-access changes.

## Account and role inventory

Actual names, handles, account IDs, public signer addresses, and secure contact
routes must be recorded in the private operations roster. Give every row a
review date, backup holder, recovery route, and last drill date.

| System or role | Primary holder | Backup holder | Required controls |
|---|---|---|---|
| GitHub organization owners | Owner A | Owner B | 2+ owners; 2FA required; recovery devices separate |
| GitHub repository maintainers | Maintainer A | Maintainer B | Protected `main`, required reviews, no shared accounts |
| npm trusted publisher/SDK account | Release owner A | Release owner B | MFA; least-privilege package access; trusted publishing |
| crates.io Rust client publisher | Release owner A | Release owner B | MFA; least-privilege owner/team access |
| Domain and DNS registrar | Operations owner A | Operations owner B | MFA, separate recovery routes, lock/transfer protection |
| Stellar RPC/provider account | RPC operator A | RPC operator B | Separate credentials; usage and spend limits |
| Monitoring and alert account | Monitoring owner A | Monitoring owner B | Independent email/phone/pager routes |
| Status or public communication account | Communications lead | Communications backup | MFA; pre-approved publication access |
| Contract admin account | Admin signer group | Backup signer group | Hardware-backed multisig; no sole signer control |
| Guardian signer(s) | Guardian signer A | Guardian signer B | 2+ independent signers; separate custody |
| Upgrader signer(s) | Upgrader signer A | Upgrader backup signer | Separate from routine admin key; hardware-backed |
| Private key/seed custodian(s) | Custodian A | Custodian B | Offline backups; no secrets in repositories or chat |
| Incident commander | Incident commander | Incident backup | Can initiate escalation and coordinate responders |

The public repository may contain role labels and public account IDs. It must
never contain passwords, seed phrases, private keys, MFA recovery codes,
registry tokens, RPC secrets, webhook URLs, or private recovery contacts.

## Annual and change review

At least once every 12 months and after a maintainer departure, account
compromise, signer loss, registry transfer, domain move, or provider switch:

- [ ] Confirm at least two GitHub organization owners and verify both 2FA
  recovery methods.
- [ ] Confirm at least two guardian signers remain independently accessible.
- [ ] Review admin, guardian, upgrader, and reserve signer weights and
  thresholds.
- [ ] Verify no single holder controls enough signers to reach a threshold.
- [ ] Review npm and crates.io team members and remove inactive owners.
- [ ] Verify domain/DNS ownership, registrar MFA, renewal dates, and transfer
  lock.
- [ ] Review RPC credentials, provider support contacts, limits, and monitoring
  failover.
- [ ] Review monitoring accounts, alert destinations, status-page access, and
  emergency call routes.
- [ ] Verify CI secrets and release tokens are scoped, rotated, and owned by
  named backups.
- [ ] Confirm the private operations roster contains no stale holders or secrets.
- [ ] Confirm the private roster location and recovery steps were successful
  during a recent exercise.
- [ ] Complete and record a testnet recovery drill described below.

## Recovery paths

### Lost maintainer

1. Transfer or close the maintainer's GitHub access through an existing
   organization owner.
2. Revoke repository write access, personal access tokens, SSH deploy keys,
   trusted-publisher identities, password-manager sessions, and signing
   workstation access owned or used by that person.
3. Assign the maintainer's open issues, PRs, incident duties, and release
   responsibilities to the named backup.
4. Remove stale secrets or rotate shared credentials; never rotate a secret
   merely by placing it in chat or source control.
5. If the lost maintainer was an organization owner or sole package owner,
   appoint a replacement and re-establish both required holders before closing
   the continuity incident.
6. Document the time, affected systems, approvals, and completed revocations.

### Lost admin signer

Use this when a holder or signing device for the admin role is unavailable or
suspected compromised:

1. Classify the event using
   [INCIDENT_RESPONSE.md](./INCIDENT_RESPONSE.md). Treat suspected key
   compromise as SEV-1.
2. If a separate, uncompromised guardian is available, pause the vault using
   the guardian procedure. Do not wait for a lost signer to return.
3. Do not improvise a seed recovery on a general-purpose or networked machine.
   Use the approved offline hardware-wallet process and verify the public
   address on the device.
4. If the remaining admin signer set still meets threshold, prepare a new
   hardware-backed multisig account and transfer contract admin authority using
   the two-step proposal/acceptance process in
   [KEY_MANAGEMENT.md](./KEY_MANAGEMENT.md).
5. Verify `get_admin()` and the relevant admin event before declaring recovery.
6. Remove or replace the lost signer from every Stellar account and rotate the
   affected off-chain credentials.
7. If the admin threshold can no longer be reached, do not claim an on-chain
   recovery is available. Escalate to the pre-approved governance process and
   publish a factual status update.

### Lost registry access

For lost npm or crates.io access, start through the provider's documented account
recovery:

1. Stop release work. Confirm a code owner, not the lost individual, has
   legitimate authority to recover or rotate release access.
2. Use existing organization-owner or account-owner backup access to inspect
   team/package ownership and active publish credentials.
3. Revoke the lost or uncertain credential. If a trusted publisher is affected,
   replace it with a verified repository/workflow identity and rotate release
   secrets after account recovery.
4. Establish at least two authorized release holders again.
5. Remove inactive users and stale automation credentials.
6. Publish only after the backup package owner confirms the tag, package version,
   source commit, checksum/build provenance, and release workflow.
7. Record provider support tickets and the recovery approval. Never include
   registry tokens or recovery codes in the incident record.

Also follow this path for loss of the GitHub release workflow owner: restore a
second organization owner, update protected branches/release environments, and
revalidate trusted publisher identities before publishing.

## Testnet recovery drill

Run the drill at least once each year and after major signer or maintenance
changes. Use Testnet addresses and assets only.

1. Create or select a testnet vault and a three-signer admin multisig with the
   same threshold policy planned for production.
2. Confirm at least two independent guardian signers can query state and
   exercise the guardian pause path.
3. Simulate lost maintainer access:
   - Add a second GitHub owner.
   - Transfer a test repository or issue assignment to the backup maintainer.
   - Revoke a throwaway maintainer token and confirm CI/repository access works
     through the backup owner.
4. Simulate lost admin signer access:
   - Lose or disable one test signer.
   - Use the remaining threshold to propose and accept transfer to a newly
     created testnet admin account.
   - Verify `get_admin()` or the applicable admin query and the rotation event.
5. Simulate registry access loss:
   - Use a throwaway package or package-owner workflow to verify backup registry
     access.
   - Revoke the throwaway credential and confirm a backup holder can recover or
     initiate provider support.
6. Record the elapsed time for each recovery, missed steps, missed ownership,
   signer threshold issue, and corrective action.
7. Store the drill evidence and approvals in the private operations record.
   Keep public evidence limited to pass/fail, date, network, and transaction IDs.

The drill is failed if only one person can complete GitHub, release, or signer
recovery; if the guardian minimum drops below two; or if a testnet recovery
requires secrets to be reconstructed from chat, source, or a single person.
