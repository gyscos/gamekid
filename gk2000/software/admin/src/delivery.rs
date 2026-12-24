//! Delivery of the weekly report's notification. MQTT today (a Home Assistant automation forwards
//! it to the parents' phones); another channel (email) is another [`Delivery`].

use std::sync::Arc;

use serde::Serialize;

use crate::ha::{Message, Publish, PublishError};

pub const REPORT_TOPIC: &str = "gamekid-admin/report";

/// A short message with a link to the full report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notification {
    pub title: String,
    pub message: String,
    pub url: String,
}

pub trait Delivery: Send + Sync {
    fn deliver(&self, notification: &Notification) -> Result<(), PublishError>;
}

/// Publishes the notification as JSON (`title`, `message`, `url`) on [`REPORT_TOPIC`], not retained.
pub struct MqttDelivery {
    publisher: Arc<dyn Publish>,
}

impl MqttDelivery {
    pub fn new(publisher: Arc<dyn Publish>) -> Self {
        Self { publisher }
    }
}

impl Delivery for MqttDelivery {
    fn deliver(&self, notification: &Notification) -> Result<(), PublishError> {
        self.publisher.publish(Message {
            topic: REPORT_TOPIC.to_owned(),
            payload: serde_json::to_string(notification).expect("a notification serializes"),
            retain: false,
        })
    }
}
