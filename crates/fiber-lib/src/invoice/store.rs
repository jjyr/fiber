use thiserror::Error;

use super::{CkbInvoiceStatus, InvoiceError};
use crate::invoice::CkbInvoice;
use fiber_types::Hash256;

/// One durably recorded fulfilled MPP shard: `((channel_id, tlc_id), amount, total_amount)`.
pub type FulfilledInvoiceShard = ((Hash256, u64), u128, Option<u128>);

pub trait InvoiceStore {
    fn get_invoice(&self, id: &Hash256) -> Option<CkbInvoice>;
    /// Read at most `limit` invoices and their stored statuses in ascending
    /// payment hash order, excluding `after`. Does not apply time-based expiry.
    fn get_invoices_with_limit(
        &self,
        limit: usize,
        after: Option<Hash256>,
    ) -> Result<Vec<(CkbInvoice, CkbInvoiceStatus)>, InvoiceError>;
    fn insert_invoice(
        &self,
        invoice: CkbInvoice,
        preimage: Option<Hash256>,
    ) -> Result<(), InvoiceError>;
    fn update_invoice_status(
        &self,
        id: &Hash256,
        status: CkbInvoiceStatus,
    ) -> Result<(), InvoiceError>;
    fn get_invoice_status(&self, id: &Hash256) -> Option<CkbInvoiceStatus>;

    /// Whether the preimage was supplied when this invoice was created.
    fn has_invoice_preimage(&self, id: &Hash256) -> bool {
        let _ = id;
        false
    }

    /// Durably record one fulfilled received TLC shard `(amount, total_amount)` for an invoice
    /// so MPP settlement can verify the actual cumulative received amount across mixed
    /// off-chain/on-chain completions and never mark a partially-failed MPP invoice as `Paid`.
    fn record_invoice_fulfilled_shard(
        &self,
        _payment_hash: &Hash256,
        _channel_id: &Hash256,
        _tlc_id: u64,
        _amount: u128,
        _total_amount: Option<u128>,
    ) {
    }

    /// Return all durably recorded fulfilled shards for `payment_hash` when supported by the
    /// store (`None` for lightweight mock stores that do not persist shard ledgers).
    fn get_invoice_fulfilled_shards(
        &self,
        _payment_hash: &Hash256,
    ) -> Option<Vec<FulfilledInvoiceShard>> {
        None
    }
}

pub trait PreimageStore {
    /// Insert a preimage into the store, the payment hash should be a 32 bytes hash result of the preimage after `HashAlgorithm` is applied.
    fn insert_preimage(&self, payment_hash: Hash256, preimage: Hash256);

    /// Remove a preimage from the store.
    fn remove_preimage(&self, payment_hash: &Hash256);

    /// Get a preimage from the store.
    fn get_preimage(&self, payment_hash: &Hash256) -> Option<Hash256>;
}

#[derive(Error, Debug)]
pub enum SettleInvoiceError {
    #[error("Invoice not found")]
    InvoiceNotFound,
    #[error("Hash mismatch")]
    HashMismatch,
    #[error("Invoice is still open")]
    InvoiceStillOpen,
    #[error("Invoice is already cancelled")]
    InvoiceAlreadyCancelled,
    #[error("Invoice is already expired")]
    InvoiceAlreadyExpired,
    #[error("Invoice is already paid")]
    InvoiceAlreadyPaid,
    #[error("Internal error: {0}")]
    InternalError(String),
}

#[derive(Error, Debug, PartialEq, Eq)]
pub enum CancelInvoiceError {
    #[error("invoice not found")]
    InvoiceNotFound,
    #[error("invoice can not be canceled, current status: Cancelled")]
    InvoiceAlreadyCancelled,
    #[error("invoice can not be canceled, current status: Paid")]
    InvoiceAlreadyPaid,
    #[error("invoice can not be canceled because payment preimage already exists")]
    PaymentPreimageAlreadyExists,
    #[error("{0}")]
    InternalError(String),
}
