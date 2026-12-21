CREATE TABLE IF NOT EXISTS positions (
  user TEXT PRIMARY KEY,
  shares TEXT NOT NULL,
  amount TEXT NOT NULL,
  updated_ledger INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS events (
  id INTEGER PRIMARY KEY,
  user TEXT NOT NULL,
  type TEXT NOT NULL,
  ledger INTEGER NOT NULL,
  data TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS events_user_id ON events(user, id);

CREATE TABLE IF NOT EXISTS claims (
  id INTEGER PRIMARY KEY,
  user TEXT NOT NULL,
  amount TEXT NOT NULL,
  ledger INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS claims_user_id ON claims(user, id);

CREATE TABLE IF NOT EXISTS pool_stats (
  ledger INTEGER PRIMARY KEY,
  total_staked TEXT NOT NULL,
  total_shares TEXT NOT NULL,
  reward_balance TEXT NOT NULL
);
