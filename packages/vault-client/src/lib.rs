#![no_std]

use soroban_sdk::{contracterror, contracttype, Address, Env, Vec};

pub const INTERFACE_VERSION: &str = "1.0.0";

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StakePosition {
    pub amount: i128,
    pub staked_at_ledger: u32,
    pub last_claim_ledger: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolConfig {
    pub admin: Address,
    pub stake_token: Address,
    pub reward_token: Address,
    pub reward_rate_bps: u32,
    pub paused: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolStats {
    pub total_staked: i128,
    pub total_stakers: u32,
    pub reward_rate_bps: i128,
    pub reward_token_balance: i128,
    pub paused: bool,
    pub total_rewards_paid: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharePriceSnapshot {
    pub price_numerator: i128,
    pub price_denominator: i128,
    pub ledger: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateChange {
    pub old_rate_bps: u32,
    pub new_rate_bps: u32,
    pub changed_at: u32,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum StakeAction {
    Stake = 0,
    Unstake = 1,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StakeHistoryEntry {
    pub action: StakeAction,
    pub amount: i128,
    pub ledger: u32,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum VaultError {
    NotInitialized = 1,
    AlreadyInitialized = 2,
    Unauthorized = 3,
    ZeroAmount = 4,
    InsufficientShares = 5,
    VaultPaused = 6,
    InvalidTokenInterface = 7,
    ArithmeticError = 8,
    WithdrawalLimitExceeded = 9,
    InvalidPenaltyBps = 10,
    BelowMinimumStake = 11,
    TooManyBoostTiers = 12,
    InvalidBoostSchedule = 13,
    InsufficientRewardPool = 14,
    NotADelegate = 15,
    CannotRescueStakeToken = 16,
    CannotRescueRewardToken = 17,
    PositionNotFound = 18,
    NotWhitelisted = 19,
    UseCooldownFlow = 20,
    UnstakeFeeTooHigh = 21,
    BatchTooLarge = 22,
    TooManyStakers = 23,
    RecipientAlreadyStaking = 24,
    CampaignAlreadyActive = 25,
    NoCampaignActive = 26,
    DepositorCapReached = 27,
    PageSizeTooLarge = 28,
    KycNotApproved = 29,
    ContractStopped = 30,
    PoolCapReached = 31,
    DescriptionTooLong = 32,
    NonMonotonicWaveId = 33,
    TooManyActiveUsers = 34,
    InvalidAddress = 35,
    RateTooHigh = 36,
    MaxPositionsReached = 37,
    MaxPositionsTooHigh = 38,
    BatchKycTooLarge = 39,
    InvalidRate = 40,
    MessageTooLong = 41,
    EpochModeConflict = 42,
    VestingQueueFull = 43,
    NothingToWithdraw = 44,
    EpochNotFinalized = 45,
    RelayerNotApproved = 46,
    NotYieldSource = 47,
    InvalidHashLength = 48,
    PoolShuttingDown = 49,
    NoAdmin = 50,
}

impl VaultError {
    pub const ClaimDeadlineExpired: VaultError = VaultError::EpochNotFinalized;
    pub const NonceMismatch: VaultError = VaultError::InvalidHashLength;
    pub const WrongClaimDestination: VaultError = VaultError::InvalidAddress;
    pub const ClaimAmountExceeded: VaultError = VaultError::InsufficientRewardPool;
    pub const InvalidRewardAmount: VaultError = VaultError::InvalidHashLength;
    pub const InvalidToken: VaultError = VaultError::InvalidTokenInterface;
    pub const ClaimBelowMinimum: VaultError = VaultError::BelowMinimumStake;
    pub const FeatureDisabled: VaultError = VaultError::VaultPaused;
    pub const AddressBlocked: VaultError = VaultError::NotWhitelisted;
    pub const DestinationNotAllowed: VaultError = VaultError::NotWhitelisted;
    pub const AllowlistTooLong: VaultError = VaultError::BatchTooLarge;
    pub const DuplicateEntry: VaultError = VaultError::InvalidAddress;
}

/// Small cross-contract interface for the vault.
#[soroban_sdk::contractclient(name = "VaultClient")]
pub trait VaultInterface {
    fn shares_of(env: Env, user: Address) -> i128;
    fn calc_pending_reward(env: Env, user: Address) -> Result<i128, VaultError>;
    fn pending_reward(env: Env, user: Address) -> i128;
    fn position_of(env: Env, user: Address) -> Result<Option<StakePosition>, VaultError>;
    fn pool_stats(env: Env) -> Result<PoolStats, VaultError>;
    fn get_pool_config(env: Env) -> PoolConfig;
    fn total_staked(env: Env) -> Result<i128, VaultError>;
    fn staked_amount(env: Env, user: Address) -> i128;
    fn is_paused(env: Env) -> bool;
    fn paused(env: Env) -> bool;
    fn preview_deposit(env: Env, amount: i128) -> i128;
    fn preview_redeem(env: Env, shares: i128) -> Result<i128, VaultError>;
    fn convert_to_shares(env: Env, assets: i128) -> Result<i128, VaultError>;
    fn convert_to_assets(env: Env, shares: i128) -> Result<i128, VaultError>;
    fn stake(env: Env, user: Address, amount: i128) -> Result<i128, VaultError>;
    fn stake_history(env: Env, user: Address) -> Vec<StakeHistoryEntry>;
    fn get_share_price_history(env: Env) -> Vec<SharePriceSnapshot>;
    fn get_rate_history(env: Env) -> Vec<RateChange>;
}
