use crate::infrai_client::{InfraiClient, InfraiError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryDecision {
    Deliver,
    PageCreator { reason: &'static str },
}

pub fn delivery_decision(processing_age_seconds: u64, dead_letter_count: usize) -> DeliveryDecision {
    if dead_letter_count > 0 {
        DeliveryDecision::PageCreator { reason: "processing message reached the dead-letter queue" }
    } else if processing_age_seconds > 300 {
        DeliveryDecision::PageCreator { reason: "asset processing exceeded five minutes" }
    } else {
        DeliveryDecision::Deliver
    }
}

pub async fn inspect_creator_delivery(
    client: &InfraiClient,
    queue: &str,
    processing_age_seconds: u64,
) -> Result<DeliveryDecision, InfraiError> {
    let dead_letters = client.dead_letters(queue).await?;
    let count = dead_letters.matches("message_id").count();
    let decision = delivery_decision(processing_age_seconds, count);
    if let DeliveryDecision::PageCreator { reason } = &decision {
        let exception = format!("{{\"message\":\"{reason}\"}}");
        client.capture_processing_error(&exception, "media-delivery-observation").await?;
    }
    Ok(decision)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stalled_or_dead_letter_processing_pages_the_creator() {
        assert_eq!(
            delivery_decision(61, 1),
            DeliveryDecision::PageCreator { reason: "processing message reached the dead-letter queue" }
        );
        assert_eq!(delivery_decision(60, 0), DeliveryDecision::Deliver);
    }
}
