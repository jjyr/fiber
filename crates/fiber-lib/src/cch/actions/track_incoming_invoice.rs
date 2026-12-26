use ractor::ActorRef;

use crate::cch::{
    actions::{
        backend_dispatchers::{dispatch_invoice_handler, InvoiceHandlerType},
        ActionExecutor,
    },
    actor::CchState,
    cch_fiber_agent::CchFiberAgentRef,
    trackers::{CchTrackingEvent, InvoiceSource, LndTrackerMessage},
    CchMessage, CchOrderStore,
};
use crate::invoice::CkbInvoiceStatus;
use anyhow::Result;
use fiber_types::{CchOrder, Hash256};

pub struct TrackIncomingInvoiceDispatcher;

pub struct TrackLightningIncomingInvoiceExecutor {
    payment_hash: Hash256,
    lnd_tracker_ref: ActorRef<LndTrackerMessage>,
}

pub struct TrackFiberIncomingInvoiceExecutor {
    payment_hash: Hash256,
    cch_actor_ref: ActorRef<CchMessage>,
    fiber_agent_ref: CchFiberAgentRef,
}

#[async_trait::async_trait]
impl ActionExecutor for TrackLightningIncomingInvoiceExecutor {
    async fn execute(self: Box<Self>) -> Result<()> {
        self.lnd_tracker_ref
            .send_message(LndTrackerMessage::TrackInvoice(self.payment_hash))?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl ActionExecutor for TrackFiberIncomingInvoiceExecutor {
    async fn execute(self: Box<Self>) -> Result<()> {
        if let Some(info) = self
            .fiber_agent_ref
            .call_get_invoice(self.payment_hash)
            .await?
        {
            if info.status != CkbInvoiceStatus::Open {
                self.cch_actor_ref.send_message(CchMessage::TrackingEvent(
                    CchTrackingEvent::InvoiceChanged {
                        payment_hash: self.payment_hash,
                        source: InvoiceSource::Fiber,
                        status: info.status,
                        failure_reason: None,
                    },
                ))?;
            }
        }
        Ok(())
    }
}

impl TrackIncomingInvoiceDispatcher {
    pub fn should_dispatch(order: &CchOrder) -> bool {
        // Invoice must be tracked in the whole life cycle.
        !order.is_final()
    }

    pub fn dispatch<S: CchOrderStore>(
        state: &CchState<S>,
        cch_actor_ref: &ActorRef<CchMessage>,
        order: &CchOrder,
        _retry_count: u32,
    ) -> Option<Box<dyn ActionExecutor>> {
        if !Self::should_dispatch(order) {
            return None;
        }

        match dispatch_invoice_handler(order) {
            InvoiceHandlerType::Fiber => Some(Box::new(TrackFiberIncomingInvoiceExecutor {
                payment_hash: order.payment_hash,
                cch_actor_ref: cch_actor_ref.clone(),
                fiber_agent_ref: state.fiber_agent_ref.clone(),
            })),
            InvoiceHandlerType::Lightning => {
                Some(Box::new(TrackLightningIncomingInvoiceExecutor {
                    payment_hash: order.payment_hash,
                    lnd_tracker_ref: state.lnd_tracker.clone(),
                }))
            }
        }
    }
}
