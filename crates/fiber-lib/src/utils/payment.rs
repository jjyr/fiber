use crate::invoice::{CkbInvoice, FulfilledInvoiceShard};
use fiber_types::TlcInfo;
use tracing::debug;

/// Check if the invoice is fulfilled by the tlc set
///
/// # Arguments
///
/// * `invoice` - The invoice to check
/// * `tlc_set` - The tlc set to check
///
/// # Returns
///
/// * `true` if the invoice is fulfilled, `false` otherwise
pub fn is_invoice_fulfilled<'a, I>(invoice: &CkbInvoice, tlcs: I) -> bool
where
    I: IntoIterator<Item = &'a TlcInfo>,
{
    let mut it = tlcs.into_iter();
    let Some(first_tlc) = it.next() else {
        return false;
    };

    // check if total_amount is enough
    let declared_total_amount = first_tlc.total_amount.unwrap_or(first_tlc.amount);

    if declared_total_amount < invoice.amount.unwrap_or_default() {
        return false;
    }

    // The invoice amount is authoritative when present; an inflated payer-declared
    // total must not block invoice fulfillment.
    let total_amount = invoice.amount.unwrap_or(declared_total_amount);

    let mut total_tlc_amount = first_tlc.amount;
    for tlc in it {
        let Some(amount) = total_tlc_amount.checked_add(tlc.amount) else {
            debug!("total TLC amount overflows while checking invoice fulfillment");
            return false;
        };
        total_tlc_amount = amount;
    }

    debug!(
        "checking total_tlc_amount: {}, total_amount: {}",
        total_tlc_amount, total_amount
    );
    total_tlc_amount >= total_amount
}

/// Check if an invoice is fulfilled by a deduplicated set of durably recorded fulfilled shards
/// `((channel_id, tlc_id), amount, total_amount)` spanning off-chain and on-chain completions.
pub fn is_invoice_fulfilled_by_shards(
    invoice: &CkbInvoice,
    shards: &[FulfilledInvoiceShard],
) -> bool {
    let Some((_, first_amount, first_total)) = shards.first().copied() else {
        return false;
    };
    if invoice.allow_mpp() && shards.len() > 1 && !shards.windows(2).all(|w| w[0].2 == w[1].2) {
        return false;
    }
    let declared_total_amount = first_total.unwrap_or(first_amount);
    if declared_total_amount < invoice.amount.unwrap_or_default() {
        return false;
    }
    let required_amount = invoice.amount.unwrap_or(declared_total_amount);
    let mut total_received: u128 = 0;
    for &(_, amount, _) in shards {
        let Some(sum) = total_received.checked_add(amount) else {
            return false;
        };
        total_received = sum;
    }
    total_received >= required_amount
}
